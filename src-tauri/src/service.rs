use chrono::{SecondsFormat, Utc};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, OnceLock, RwLock as StdRwLock},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    process::Command,
    sync::Mutex,
    time::{sleep, timeout},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DEFAULT_PROJECT_DIR: &str = r"D:\Project\QuantDinger";
const COMPOSE_FILE: &str = "docker-compose.yml";
const WEB_URL: &str = "http://127.0.0.1:8888";

const PERSISTENT_SERVICES: &[&str] = &[
    "backend",
    "celery-backtest-worker",
    "celery-beat",
    "celery-worker",
    "frontend",
    "kafka",
    "kafka-audit-worker",
    "mobile",
    "postgres",
    "redis",
    "redis-jobs",
    "scheduler-worker",
    "strategy-dispatcher-worker",
    "strategy-evaluator-worker",
    "trading-worker",
];

const ONESHOT_SERVICES: &[&str] = &["env-sync", "kafka-init", "migration"];

#[derive(Clone)]
pub struct AppLogger {
    path: PathBuf,
}

impl AppLogger {
    pub fn new(logs_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&logs_dir)
            .map_err(|error| format!("无法创建桌面应用日志目录 {}: {error}", logs_dir.display()))?;
        let path = logs_dir.join("quantdinger-desktop.log");
        if fs::metadata(&path)
            .map(|metadata| metadata.len() > 1_048_576)
            .unwrap_or(false)
        {
            let rotated = logs_dir.join(format!(
                "quantdinger-desktop-{}.log",
                Utc::now().format("%Y%m%d-%H%M%S")
            ));
            let _ = fs::rename(&path, rotated);
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|error| format!("无法创建桌面应用日志 {}: {error}", path.display()))?;
        Ok(Self { path })
    }

    pub fn write(&self, level: &str, message: &str) {
        let timestamp = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let clean = sanitize_text(message);
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "[{timestamp}] [{level}] {clean}");
            let _ = file.flush();
        }
    }

    pub fn logs_dir(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new("."))
    }
}

#[derive(Clone, Debug)]
pub struct CommandResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub duration_ms: u128,
}

#[derive(Clone)]
pub struct ServiceManager {
    pub project_dir: PathBuf,
    pub compose_file: String,
    pub docker_exe: Option<PathBuf>,
    pub docker_desktop_exe: Option<PathBuf>,
    pub logger: AppLogger,
}

impl ServiceManager {
    pub fn new(logs_dir: PathBuf) -> Result<Self, String> {
        let logger = AppLogger::new(logs_dir)?;
        let project_dir =
            select_project_dir(std::env::var_os("QUANTDINGER_INSTALL_DIR").map(PathBuf::from));
        if !project_dir.is_dir() {
            return Err(format!(
                "未找到 QuantDinger 项目目录：{}",
                project_dir.display()
            ));
        }
        if !project_dir.join(COMPOSE_FILE).is_file() {
            return Err(format!(
                "未找到 Compose 文件：{}",
                project_dir.join(COMPOSE_FILE).display()
            ));
        }

        let docker_exe = find_docker_cli();
        let docker_desktop_exe = find_docker_desktop();
        logger.write(
            "INFO",
            &format!(
                "桌面服务管理器已初始化：project={}, compose={}, docker={}, docker_desktop={}",
                project_dir.display(),
                COMPOSE_FILE,
                docker_exe
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "<not found>".into()),
                docker_desktop_exe
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "<not found>".into())
            ),
        );

        Ok(Self {
            project_dir,
            compose_file: COMPOSE_FILE.to_string(),
            docker_exe,
            docker_desktop_exe,
            logger,
        })
    }

    fn docker(&self) -> Result<&Path, String> {
        self.docker_exe.as_deref().ok_or_else(|| {
            "未找到 Docker CLI。请确认 Docker Desktop 个人用户安装完整。".to_string()
        })
    }

    async fn docker_command(
        &self,
        args: &[&str],
        timeout_secs: u64,
    ) -> Result<CommandResult, String> {
        let docker = self.docker()?;
        run_program(
            docker,
            args,
            Some(&self.project_dir),
            Duration::from_secs(timeout_secs),
            &self.logger,
        )
        .await
    }

    async fn compose_command(
        &self,
        extra_args: &[&str],
        timeout_secs: u64,
    ) -> Result<CommandResult, String> {
        let mut args = vec!["compose", "-f", self.compose_file.as_str()];
        args.extend_from_slice(extra_args);
        self.docker_command(&args, timeout_secs).await
    }

    async fn desktop_status(&self) -> Option<String> {
        let result = self
            .docker_command(&["desktop", "status", "--format", "json"], 6)
            .await
            .ok()?;
        if !result.success {
            return None;
        }
        let raw = result.stdout.trim().to_ascii_lowercase();
        if raw.contains("running") {
            Some("running".to_string())
        } else if raw.contains("starting") {
            Some("starting".to_string())
        } else if raw.is_empty() {
            Some("unknown".to_string())
        } else {
            Some("not-running".to_string())
        }
    }

    async fn engine_version(&self) -> Option<String> {
        let result = self
            .docker_command(&["info", "--format", "{{.ServerVersion}}"], 8)
            .await
            .ok()?;
        if !result.success {
            return None;
        }
        let version = result.stdout.trim();
        if version.is_empty() || version.contains("{{") {
            None
        } else {
            Some(version.to_string())
        }
    }

    async fn container_snapshot(&self) -> Result<Vec<ContainerInfo>, String> {
        let result = self
            .compose_command(&["ps", "--all", "--format", "json"], 15)
            .await?;
        if !result.success {
            return Err(command_failure("读取 Compose 容器状态", &result));
        }
        Ok(parse_compose_ps(&result.stdout))
    }

    pub async fn query_status(&self) -> AppStatus {
        let updated_at = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let docker_installed = self.docker_exe.is_some();
        if !docker_installed {
            return AppStatus::base(
                updated_at,
                self.project_dir.display().to_string(),
                "未找到 Docker CLI，请检查 Docker Desktop 安装。".to_string(),
            );
        }

        let engine_version = self.engine_version().await;
        let engine_running = engine_version.is_some();
        let desktop_status = if engine_running {
            self.desktop_status().await
        } else {
            None
        };
        let docker_running = engine_running || desktop_status.as_deref() == Some("running");
        let mut status = AppStatus::base(
            updated_at,
            self.project_dir.display().to_string(),
            if engine_running {
                "Docker Engine 正常运行".to_string()
            } else if docker_running {
                "Docker Desktop 正在等待 Engine 就绪".to_string()
            } else {
                "Docker Desktop 当前未运行".to_string()
            },
        );
        status.docker_installed = docker_installed;
        status.docker_running = docker_running;
        status.engine_running = engine_running;
        status.engine_version = engine_version;
        status.desktop_status = desktop_status.unwrap_or_else(|| "stopped".to_string());

        if !engine_running {
            return status;
        }

        match self.container_snapshot().await {
            Ok(containers) => {
                let (running, healthy, compose_ready) = summarize_containers(&containers);
                status.containers = containers.len();
                status.running_services = running;
                status.healthy_services = healthy;
                status.expected_services = PERSISTENT_SERVICES.len();
                status.compose_ready = compose_ready;
            }
            Err(error) => {
                status.last_error = Some(error);
            }
        }

        let (api_healthy, web_healthy) = tokio::join!(
            probe_http(5000, "/api/health", Some("\"status\":\"healthy\"")),
            probe_http(8888, "/", None)
        );
        status.api_healthy = api_healthy;
        status.web_healthy = web_healthy;
        status.ready = status.engine_running
            && status.compose_ready
            && status.api_healthy
            && status.web_healthy;
        if status.ready {
            status.message = "QuantDinger 的容器、Web 和 API 均已就绪".to_string();
        } else if status.compose_ready {
            status.message = "容器已健康，正在等待 Web 与 API 完成响应".to_string();
        } else if status.running_services > 0 {
            status.message = format!(
                "QuantDinger 正在启动：{}/{} 个常驻服务健康",
                status.healthy_services, status.expected_services
            );
        } else {
            status.message = "Docker 已运行，QuantDinger 尚未启动".to_string();
        }
        status
    }

    async fn start_docker_desktop(&self) -> Result<(), String> {
        self.logger
            .write("INFO", "尝试通过 Docker Desktop CLI 后台启动 Docker");
        if let Some(docker) = self.docker_exe.as_deref() {
            let args = ["desktop", "start", "--detach", "--timeout", "180"];
            let pid = spawn_hidden_process(docker, &args, Some(&self.project_dir))?;
            self.logger.write(
                "COMMAND",
                &format!(
                    "已异步启动 {} {}（PID {}）；立即开始监控 Dashboard 并等待 Engine",
                    docker.display(),
                    args.join(" "),
                    pid
                ),
            );
            return Ok(());
        }

        let desktop = self.docker_desktop_exe.as_deref().ok_or_else(|| {
            "既没有 Docker CLI，也没有找到 Docker Desktop 可执行文件。".to_string()
        })?;
        launch_gui_hidden(desktop)?;
        self.logger.write(
            "INFO",
            "Docker CLI 不可用，已使用已验证的 Docker Desktop 可执行文件兼容启动方式",
        );
        Ok(())
    }

    async fn compose_up(&self) -> Result<(), String> {
        self.logger.write(
            "INFO",
            "执行 docker compose up -d --pull never（不重复下载镜像）",
        );
        let result = self
            .compose_command(&["up", "-d", "--pull", "never"], 600)
            .await?;
        log_command_result(&self.logger, "docker compose up", &result);
        if !result.success {
            return Err(command_failure("启动 QuantDinger Compose 服务", &result));
        }
        Ok(())
    }

    async fn compose_stop(&self) -> Result<(), String> {
        self.logger
            .write("INFO", "执行 docker compose stop -t 45（保留容器与数据卷）");
        let result = self.compose_command(&["stop", "-t", "45"], 120).await?;
        log_command_result(&self.logger, "docker compose stop", &result);
        if !result.success {
            return Err(command_failure("停止 QuantDinger Compose 服务", &result));
        }
        Ok(())
    }

    async fn compose_restart(&self) -> Result<(), String> {
        self.logger
            .write("INFO", "执行 docker compose restart -t 45");
        let result = self.compose_command(&["restart", "-t", "45"], 240).await?;
        log_command_result(&self.logger, "docker compose restart", &result);
        if !result.success {
            return Err(command_failure("重启 QuantDinger Compose 服务", &result));
        }
        Ok(())
    }

    async fn running_container_names(&self) -> Result<Vec<String>, String> {
        let result = self
            .docker_command(&["ps", "--format", "{{.Names}}"], 15)
            .await?;
        if !result.success {
            return Err(command_failure("检查其他 Docker 容器", &result));
        }
        Ok(result
            .stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToOwned::to_owned)
            .collect())
    }

    async fn stop_docker_desktop(&self) -> Result<(), String> {
        self.logger
            .write("INFO", "没有其他运行中的容器，正常停止 Docker Desktop");
        let result = self
            .docker_command(&["desktop", "stop", "--timeout", "90"], 125)
            .await?;
        log_command_result(&self.logger, "docker desktop stop", &result);
        if !result.success {
            return Err(command_failure("正常停止 Docker Desktop", &result));
        }
        Ok(())
    }

    /// Deletes exactly one backtest history record owned by the configured
    /// local administrator. The child rows and AI reviews are removed in the
    /// same fixed PostgreSQL transaction; no strategy source or other run is
    /// touched.
    pub async fn delete_backtest_run(&self, run_id: i64) -> Result<bool, String> {
        let run_id = validate_backtest_run_id(run_id)?;
        let admin_user = validate_env_identifier(
            &project_env_value(&self.project_dir, "ADMIN_USER")
                .unwrap_or_else(|| "quantdinger".to_string()),
            "ADMIN_USER",
        )?;
        let db_user = validate_env_identifier(
            &project_env_value(&self.project_dir, "POSTGRES_USER")
                .unwrap_or_else(|| "quantdinger".to_string()),
            "POSTGRES_USER",
        )?;
        let db_name = validate_env_identifier(
            &project_env_value(&self.project_dir, "POSTGRES_DB")
                .unwrap_or_else(|| "quantdinger".to_string()),
            "POSTGRES_DB",
        )?;
        let sql = build_delete_backtest_sql(run_id, &admin_user)?;
        let args = [
            "exec",
            "quantdinger-db",
            "psql",
            "-U",
            db_user.as_str(),
            "-d",
            db_name.as_str(),
            "-X",
            "-v",
            "ON_ERROR_STOP=1",
            "-qAt",
            "-c",
            sql.as_str(),
        ];
        let result = self.docker_command(&args, 30).await?;
        if !result.success {
            return Err(command_failure("删除回测记录", &result));
        }
        let deleted = result
            .stdout
            .lines()
            .rev()
            .find_map(|line| line.trim().parse::<i64>().ok())
            .unwrap_or(0);
        if deleted > 1 {
            return Err(format!(
                "删除回测记录返回异常计数 {deleted}，为避免扩大影响已停止后续处理"
            ));
        }
        let deleted = deleted == 1;
        self.logger.write(
            "INFO",
            &format!("回测记录删除事务完成：run_id={run_id}, deleted={deleted}"),
        );
        Ok(deleted)
    }
}

fn project_env_value(project_dir: &Path, key: &str) -> Option<String> {
    let contents = fs::read_to_string(project_dir.join(".env")).ok()?;
    contents
        .lines()
        .rev()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| {
                value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string()
            })
        })
        .next()
}

fn validate_env_identifier(value: &str, name: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 64
        || value.starts_with('-')
        || !value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '@'))
    {
        return Err(format!("{name} 配置不适合用于桌面外壳的固定数据库事务"));
    }
    Ok(value.to_string())
}

fn validate_backtest_run_id(run_id: i64) -> Result<i64, String> {
    if (1..=i32::MAX as i64).contains(&run_id) {
        Ok(run_id)
    } else {
        Err("回测记录编号无效".to_string())
    }
}

fn build_delete_backtest_sql(run_id: i64, admin_user: &str) -> Result<String, String> {
    let run_id = validate_backtest_run_id(run_id)?;
    let admin_user = validate_env_identifier(admin_user, "ADMIN_USER")?;
    let owner = format!(
        "SELECT id, username FROM qd_users WHERE username = '{}' ORDER BY id LIMIT 1",
        admin_user
    );
    let owned = format!(
        "SELECT r.id, r.user_id FROM qd_backtest_runs r JOIN owner o ON o.id = r.user_id WHERE r.id = {run_id}"
    );
    Ok(format!(
        "BEGIN;\n\
         WITH owner AS ({owner}), owned AS ({owned}) \
         DELETE FROM qd_backtest_ai_reviews a USING owned o \
         WHERE a.user_id = o.user_id AND (a.run_id = o.id OR a.comparison_run_id = o.id);\n\
         WITH owner AS ({owner}), owned AS ({owned}) \
         DELETE FROM qd_backtest_trades t USING owned o WHERE t.run_id = o.id;\n\
         WITH owner AS ({owner}), owned AS ({owned}) \
         DELETE FROM qd_backtest_equity_points e USING owned o WHERE e.run_id = o.id;\n\
         WITH owner AS ({owner}), owned AS ({owned}), deleted AS (\
           DELETE FROM qd_backtest_runs r USING owned o \
           WHERE r.id = o.id AND r.user_id = o.user_id RETURNING r.id\
         ) SELECT COUNT(*)::int FROM deleted;\n\
         COMMIT;"
    ))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub ready: bool,
    pub busy: bool,
    pub operation: String,
    pub message: String,
    pub last_error: Option<String>,
    pub docker_installed: bool,
    pub docker_running: bool,
    pub engine_running: bool,
    pub engine_version: Option<String>,
    pub desktop_status: String,
    pub compose_ready: bool,
    pub containers: usize,
    pub expected_services: usize,
    pub running_services: usize,
    pub healthy_services: usize,
    pub api_healthy: bool,
    pub web_healthy: bool,
    pub project_dir: String,
    pub web_url: String,
    pub updated_at: String,
}

impl AppStatus {
    fn base(updated_at: String, project_dir: String, message: String) -> Self {
        Self {
            ready: false,
            busy: false,
            operation: "idle".to_string(),
            message,
            last_error: None,
            docker_installed: false,
            docker_running: false,
            engine_running: false,
            engine_version: None,
            desktop_status: "stopped".to_string(),
            compose_ready: false,
            containers: 0,
            expected_services: PERSISTENT_SERVICES.len(),
            running_services: 0,
            healthy_services: 0,
            api_healthy: false,
            web_healthy: false,
            project_dir,
            web_url: WEB_URL.to_string(),
            updated_at,
        }
    }

    fn apply_operation(&mut self, operation: &OperationState) {
        if operation.busy() {
            self.busy = true;
            self.operation = operation.phase.clone();
            self.message = operation.message.clone();
            self.last_error = operation.last_error.clone();
        } else if operation.phase == "error" {
            self.busy = false;
            self.operation = "error".to_string();
            self.last_error = operation.last_error.clone();
            if let Some(error) = &self.last_error {
                self.message = "操作未完成，请查看错误信息或桌面应用日志。".to_string();
                self.ready = false;
                let _ = error;
            }
        } else {
            self.busy = false;
            self.operation = "idle".to_string();
            self.last_error = None;
            if !operation.message.is_empty() {
                self.message = operation.message.clone();
            } else if self.ready {
                self.message = "QuantDinger 已就绪，正在打开原有 Web 界面。".to_string();
            } else if !self.engine_running {
                self.message = "点击“启动服务”，桌面应用将自动准备 Docker Desktop 与 QuantDinger。"
                    .to_string();
            }
        }
    }
}

#[derive(Clone, Debug)]
struct OperationState {
    phase: String,
    message: String,
    last_error: Option<String>,
}

impl OperationState {
    fn idle() -> Self {
        Self {
            phase: "idle".to_string(),
            message: String::new(),
            last_error: None,
        }
    }

    fn busy(&self) -> bool {
        self.phase != "idle" && self.phase != "error"
    }
}

#[derive(Clone)]
pub struct AppState {
    manager: ServiceManager,
    operation_lock: Arc<Mutex<()>>,
    operation: Arc<StdRwLock<OperationState>>,
    cached_status: Arc<StdRwLock<Option<AppStatus>>>,
}

impl AppState {
    pub fn new(manager: ServiceManager) -> Self {
        Self {
            manager,
            operation_lock: Arc::new(Mutex::new(())),
            operation: Arc::new(StdRwLock::new(OperationState::idle())),
            cached_status: Arc::new(StdRwLock::new(None)),
        }
    }

    pub fn logger(&self) -> &AppLogger {
        &self.manager.logger
    }

    fn set_phase(&self, phase: &str, message: &str) {
        if let Ok(mut operation) = self.operation.write() {
            operation.phase = phase.to_string();
            operation.message = message.to_string();
            operation.last_error = None;
        }
    }

    fn set_idle(&self, message: &str) {
        if let Ok(mut operation) = self.operation.write() {
            operation.phase = "idle".to_string();
            operation.message = message.to_string();
            operation.last_error = None;
        }
    }

    fn fail(&self, message: String) -> String {
        self.manager.logger.write("ERROR", &message);
        if let Ok(mut operation) = self.operation.write() {
            operation.phase = "error".to_string();
            operation.message = "操作未完成，请查看错误信息。".to_string();
            operation.last_error = Some(message.clone());
        }
        message
    }

    async fn live_status(&self) -> AppStatus {
        let mut status = self.manager.query_status().await;
        if let Ok(operation) = self.operation.read() {
            status.apply_operation(&operation);
        }
        if let Ok(mut cached) = self.cached_status.write() {
            *cached = Some(status.clone());
        }
        status
    }

    pub async fn get_status(&self) -> AppStatus {
        self.live_status().await
    }

    pub async fn monitor_status(&self) -> AppStatus {
        if let Ok(_guard) = self.operation_lock.try_lock() {
            self.live_status().await
        } else {
            self.cached_status
                .read()
                .ok()
                .and_then(|status| status.clone())
                .unwrap_or_else(|| {
                    let mut status = AppStatus::base(
                        Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
                        self.manager.project_dir.display().to_string(),
                        "服务操作正在进行".to_string(),
                    );
                    if let Ok(operation) = self.operation.read() {
                        status.apply_operation(&operation);
                    }
                    status
                })
        }
    }

    pub async fn start_services(&self) -> Result<AppStatus, String> {
        let _guard = self.operation_lock.lock().await;
        let mut current = self.manager.query_status().await;
        if current.ready {
            self.set_idle("QuantDinger 已在运行，无需重复启动。");
            return Ok(self.with_idle_message(current, "QuantDinger 已在运行，无需重复启动。"));
        }

        if current.docker_installed && !current.docker_running {
            self.set_phase("starting_docker", "正在后台启动 Docker Desktop…");
            #[cfg(windows)]
            crate::windows_support::start_dashboard_suppression(
                self.manager.logger.clone(),
                Duration::from_secs(30),
            );
            if let Err(error) = self.manager.start_docker_desktop().await {
                return Err(self.fail(error));
            }
        } else if !current.docker_installed {
            return Err(self.fail("未找到 Docker CLI，请先确认 Docker Desktop 安装完整。".into()));
        }

        if !current.engine_running {
            let deadline = Instant::now() + Duration::from_secs(240);
            let mut attempt = 0_u32;
            loop {
                sleep(Duration::from_secs(2)).await;
                attempt += 1;
                current = self.manager.query_status().await;
                #[cfg(windows)]
                if attempt <= 12 {
                    crate::windows_support::hide_docker_dashboard_windows(&self.manager.logger);
                }
                if current.engine_running {
                    break;
                }
                self.set_phase(
                    "starting_docker",
                    &format!("正在等待 Docker Engine 就绪（已等待 {} 秒）…", attempt * 2),
                );
                if Instant::now() >= deadline {
                    return Err(self.fail(
                        "Docker Engine 在 240 秒内未就绪。请确认 WSL 2 与 Docker Desktop 状态后重试。"
                            .into(),
                    ));
                }
            }
            current = self.manager.query_status().await;
        }

        if !current.compose_ready {
            self.set_phase(
                "starting_services",
                "正在启动 QuantDinger 容器，不会下载或重建镜像…",
            );
            if let Err(error) = self.manager.compose_up().await {
                return Err(self.fail(error));
            }
        }

        self.set_phase(
            "waiting_ready",
            "容器已启动，正在等待数据库迁移、Web 与 API 健康…",
        );
        let result = self.wait_until_ready(300).await;
        match result {
            Ok(status) => {
                let message = "QuantDinger 已就绪，正在打开原有 Web 界面。";
                self.manager.logger.write("INFO", message);
                self.set_idle(message);
                Ok(self.with_idle_message(status, message))
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    pub async fn stop_services(&self) -> Result<AppStatus, String> {
        let _guard = self.operation_lock.lock().await;
        let current = self.manager.query_status().await;
        if !current.engine_running {
            self.set_idle("Docker 与 QuantDinger 均已停止，数据卷保持不变。");
            return Ok(
                self.with_idle_message(current, "Docker 与 QuantDinger 均已停止，数据卷保持不变。")
            );
        }

        self.set_phase(
            "stopping",
            "正在正常停止 QuantDinger，不会删除容器与数据卷…",
        );
        if let Err(error) = self.manager.compose_stop().await {
            return Err(self.fail(error));
        }

        let other_running = match self.manager.running_container_names().await {
            Ok(names) => names,
            Err(error) => return Err(self.fail(error)),
        };

        let message = if other_running.is_empty() {
            self.set_phase(
                "stopping",
                "QuantDinger 已停止，未发现其他运行中的容器，正在关闭 Docker Desktop…",
            );
            if let Err(error) = self.manager.stop_docker_desktop().await {
                return Err(self.fail(error));
            }
            "QuantDinger 与 Docker Desktop 已正常停止，数据卷完整保留。".to_string()
        } else {
            let names = other_running
                .into_iter()
                .take(3)
                .collect::<Vec<_>>()
                .join("、");
            "QuantDinger 已停止；为保护其他项目，Docker Desktop 保持运行。".to_string()
                + &format!("其他运行中容器：{names}")
        };

        self.set_idle(&message);
        let mut status = self.manager.query_status().await;
        status.apply_operation(&OperationState {
            phase: "idle".to_string(),
            message: message.to_string(),
            last_error: None,
        });
        Ok(status)
    }

    pub async fn restart_services(&self) -> Result<AppStatus, String> {
        let preliminary = self.manager.query_status().await;
        if !preliminary.engine_running || preliminary.running_services == 0 {
            return self.start_services().await;
        }

        let _guard = self.operation_lock.lock().await;
        self.set_phase("restarting", "正在重启 QuantDinger 服务，数据卷不会被删除…");
        if let Err(error) = self.manager.compose_restart().await {
            return Err(self.fail(error));
        }
        self.set_phase(
            "waiting_ready",
            "服务已重启，正在等待容器、Web 与 API 恢复健康…",
        );
        match self.wait_until_ready(180).await {
            Ok(status) => {
                let message = "QuantDinger 重启完成，正在刷新原 Web 界面。";
                self.set_idle(message);
                Ok(self.with_idle_message(status, message))
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    pub async fn delete_backtest_run(&self, run_id: i64) -> Result<bool, String> {
        self.manager.delete_backtest_run(run_id).await
    }

    async fn wait_until_ready(&self, timeout_secs: u64) -> Result<AppStatus, String> {
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        let mut last = self.manager.query_status().await;
        loop {
            if last.ready {
                return Ok(last);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "服务在 {} 秒内未全部就绪：当前 {}/{} 个常驻服务健康，Web={}，API={}。请查看桌面应用日志或执行 docker compose ps -a。",
                    timeout_secs,
                    last.healthy_services,
                    last.expected_services,
                    last.web_healthy,
                    last.api_healthy
                ));
            }
            sleep(Duration::from_secs(2)).await;
            last = self.manager.query_status().await;
            if last.running_services > 0 {
                self.set_phase(
                    "waiting_ready",
                    &format!(
                        "正在等待 QuantDinger 完成初始化：{}/{} 个常驻服务健康，Web={}，API={}…",
                        last.healthy_services,
                        last.expected_services,
                        if last.web_healthy { "正常" } else { "等待" },
                        if last.api_healthy { "正常" } else { "等待" }
                    ),
                );
            }
        }
    }

    fn with_idle_message(&self, mut status: AppStatus, message: &str) -> AppStatus {
        status.apply_operation(&OperationState {
            phase: "idle".to_string(),
            message: message.to_string(),
            last_error: None,
        });
        status
    }
}

#[derive(Clone, Debug)]
struct ContainerInfo {
    service: String,
    state: String,
    health: String,
    status: String,
    exit_code: i32,
}

fn parse_compose_ps(output: &str) -> Vec<ContainerInfo> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let values = match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Array(items)) => items,
        Ok(value @ Value::Object(_)) => vec![value],
        _ => trimmed
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .collect(),
    };

    values
        .into_iter()
        .map(|value| ContainerInfo {
            service: value_string(&value, &["Service"]),
            state: value_string(&value, &["State"]).to_ascii_lowercase(),
            health: value_string(&value, &["Health"]).to_ascii_lowercase(),
            status: value_string(&value, &["Status"]).to_ascii_lowercase(),
            exit_code: value_i32(&value, &["ExitCode"]),
        })
        .collect()
}

fn summarize_containers(containers: &[ContainerInfo]) -> (usize, usize, bool) {
    let by_service: std::collections::HashMap<&str, &ContainerInfo> = containers
        .iter()
        .map(|container| (container.service.as_str(), container))
        .collect();

    let mut running = 0;
    let mut healthy = 0;
    let mut persistent_ready = true;
    for service in PERSISTENT_SERVICES {
        let Some(container) = by_service.get(service) else {
            persistent_ready = false;
            continue;
        };
        let is_running = container.state == "running";
        if is_running {
            running += 1;
        }
        let is_healthy = is_running
            && (container.health == "healthy"
                || (container.health.is_empty() && container.status.contains("(healthy)")));
        if is_healthy {
            healthy += 1;
        } else {
            persistent_ready = false;
        }
    }

    let oneshots_ready = ONESHOT_SERVICES.iter().all(|service| {
        by_service
            .get(service)
            .map(|container| container.state == "exited" && container.exit_code == 0)
            .unwrap_or(false)
    });

    (running, healthy, persistent_ready && oneshots_ready)
}

fn value_for<'a>(value: &'a Value, names: &[&str]) -> Option<&'a Value> {
    let object = value.as_object()?;
    names.iter().find_map(|name| {
        object
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    })
}

fn value_string(value: &Value, names: &[&str]) -> String {
    value_for(value, names)
        .map(|value| match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            Value::Bool(flag) => flag.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn value_i32(value: &Value, names: &[&str]) -> i32 {
    value_for(value, names)
        .and_then(|value| {
            value
                .as_i64()
                .map(|number| number as i32)
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .unwrap_or(0)
}

fn find_docker_cli() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("DockerDesktop")
                .join("resources")
                .join("bin")
                .join("docker.exe"),
        );
        candidates.push(
            PathBuf::from(local)
                .join("Docker")
                .join("cli-plugins")
                .join("docker-desktop.exe"),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(
            PathBuf::from(program_files)
                .join("Docker")
                .join("Docker")
                .join("resources")
                .join("bin")
                .join("docker.exe"),
        );
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|dir| dir.join("docker.exe")));
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn select_project_dir(override_dir: Option<PathBuf>) -> PathBuf {
    override_dir
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from(DEFAULT_PROJECT_DIR))
}

fn find_docker_desktop() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(&local)
                .join("Programs")
                .join("DockerDesktop")
                .join("Docker Desktop.exe"),
        );
        candidates.push(
            PathBuf::from(local)
                .join("Docker")
                .join("Docker Desktop.exe"),
        );
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(
            PathBuf::from(program_files)
                .join("Docker")
                .join("Docker")
                .join("Docker Desktop.exe"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn launch_gui_hidden(program: &Path) -> Result<(), String> {
    spawn_hidden_process(program, &[], None).map(|_| ())
}

fn spawn_hidden_process(program: &Path, args: &[&str], cwd: Option<&Path>) -> Result<u32, String> {
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map(|child| child.id())
        .map_err(|error| format!("启动 {} 失败：{error}", program.display()))
}

async fn run_program(
    program: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    limit: Duration,
    logger: &AppLogger,
) -> Result<CommandResult, String> {
    let started = Instant::now();
    let status_probe = args.first() == Some(&"info")
        || (args.first() == Some(&"desktop") && args.get(1) == Some(&"status"))
        || args.contains(&"ps");
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .env("NO_COLOR", "1")
        .env("COMPOSE_INTERACTIVE_NO_CLI", "1")
        .env("DOCKER_CLI_HINTS", "false");
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    if !status_probe {
        logger.write(
            "COMMAND",
            &format!("{} {}", program.display(), args.join(" ")),
        );
    }
    let child = command
        .spawn()
        .map_err(|error| format!("无法启动 {}: {error}", program.display()))?;

    match timeout(limit, child.wait_with_output()).await {
        Ok(Ok(output)) => {
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            let result = CommandResult {
                success: output.status.success(),
                exit_code: output.status.code(),
                stdout,
                stderr,
                timed_out: false,
                duration_ms: started.elapsed().as_millis(),
            };
            if !status_probe {
                logger.write(
                    if result.success { "RESULT" } else { "ERROR" },
                    &format!(
                        "{} 完成：exit={:?}, duration={}ms, stdout={}, stderr={}",
                        program.display(),
                        result.exit_code,
                        result.duration_ms,
                        truncate_for_log(&result.stdout),
                        truncate_for_log(&result.stderr)
                    ),
                );
            }
            Ok(result)
        }
        Ok(Err(error)) => Err(format!("等待 {} 完成时出错：{error}", program.display())),
        Err(_) => {
            if !status_probe {
                logger.write(
                    "ERROR",
                    &format!(
                        "{} 超过 {} 秒未完成，已终止本次 CLI 子进程",
                        program.display(),
                        limit.as_secs()
                    ),
                );
            }
            Ok(CommandResult {
                success: false,
                exit_code: None,
                stdout: String::new(),
                stderr: format!("命令超过 {} 秒未完成", limit.as_secs()),
                timed_out: true,
                duration_ms: started.elapsed().as_millis(),
            })
        }
    }
}

async fn probe_http(port: u16, path: &str, required_body: Option<&str>) -> bool {
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: */*\r\n\r\n"
    );
    let operation = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
        stream.write_all(request.as_bytes()).await?;
        let mut response = Vec::with_capacity(4096);
        let mut buffer = [0_u8; 2048];
        loop {
            let count = stream.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            response.extend_from_slice(&buffer[..count]);
            if response.len() >= 8192 {
                break;
            }
        }
        let text = String::from_utf8_lossy(&response);
        let first_line = text.lines().next().unwrap_or_default();
        let status_ok = first_line.starts_with("HTTP/1.1 200")
            || first_line.starts_with("HTTP/1.0 200")
            || first_line.contains(" 200 ");
        let body_ok = required_body
            .map(|marker| text.contains(marker))
            .unwrap_or(true);
        std::io::Result::Ok(status_ok && body_ok)
    };

    matches!(
        timeout(Duration::from_millis(1600), operation).await,
        Ok(Ok(true))
    )
}

fn command_failure(action: &str, result: &CommandResult) -> String {
    let source = if result.stderr.trim().is_empty() {
        result.stdout.trim()
    } else {
        result.stderr.trim()
    };
    let detail = sanitize_text(source)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Docker 命令返回失败，但没有错误输出")
        .trim()
        .to_string();
    if result.timed_out {
        format!("{action}超时：{detail}")
    } else {
        format!("{action}失败（退出码 {:?}）：{detail}", result.exit_code)
    }
}

fn log_command_result(logger: &AppLogger, action: &str, result: &CommandResult) {
    logger.write(
        if result.success { "INFO" } else { "ERROR" },
        &format!(
            "{action}: success={}, exit={:?}, duration={}ms",
            result.success, result.exit_code, result.duration_ms
        ),
    );
}

fn truncate_for_log(text: &str) -> String {
    let normalized = sanitize_text(text).replace(['\r', '\n'], " | ");
    let output: String = normalized.chars().take(12_000).collect();
    if normalized.chars().count() > 12_000 {
        format!("{output} …<truncated>")
    } else {
        output
    }
}

fn sanitize_text(text: &str) -> String {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            Regex::new(r"(?i)(postgres(?:ql)?://[^:\s/]+:)[^@\s]+@").expect("valid regex"),
            Regex::new(r"(?i)((?:password|passwd|secret|token|api[_-]?key)\s*[=:]\s*)[^\s,;]+")
                .expect("valid regex"),
        ]
    });
    let mut clean = patterns[0]
        .replace_all(text, "${1}<redacted>@")
        .into_owned();
    clean = patterns[1]
        .replace_all(&clean, "${1}<redacted>")
        .into_owned();
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compose_json_array() {
        let json = r#"[
          {"Service":"backend","State":"running","Health":"healthy","Status":"Up","ExitCode":0},
          {"Service":"migration","State":"exited","Health":"","Status":"Exited","ExitCode":0}
        ]"#;
        let parsed = parse_compose_ps(json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].service, "backend");
        assert_eq!(parsed[1].exit_code, 0);
    }

    #[test]
    fn parses_newline_delimited_compose_json() {
        let json = "{\"Service\":\"redis\",\"State\":\"running\",\"Health\":\"healthy\"}\n\
                    {\"Service\":\"redis-jobs\",\"State\":\"running\",\"Health\":\"healthy\"}";
        let parsed = parse_compose_ps(json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].service, "redis-jobs");
    }

    #[test]
    fn redacts_database_url_password() {
        let clean = sanitize_text(
            "postgresql://quantdinger:super-secret@postgres:5432/quantdinger password=abc123",
        );
        assert!(!clean.contains("super-secret"));
        assert!(!clean.contains("abc123"));
        assert!(clean.contains("<redacted>"));
    }

    #[test]
    fn project_directory_can_be_overridden_for_other_deployments() {
        let custom = PathBuf::from(r"C:\work\my-quantdinger");
        assert_eq!(select_project_dir(Some(custom.clone())), custom);
        assert_eq!(select_project_dir(None), PathBuf::from(DEFAULT_PROJECT_DIR));
        assert_eq!(
            select_project_dir(Some(PathBuf::new())),
            PathBuf::from(DEFAULT_PROJECT_DIR)
        );
    }

    #[test]
    fn backtest_delete_sql_is_single_owner_and_transactional() {
        let sql = build_delete_backtest_sql(27, "quantdinger").expect("valid deletion sql");
        assert!(sql.starts_with("BEGIN;\n"));
        assert!(sql.ends_with("COMMIT;"));
        assert!(sql.contains("WHERE username = 'quantdinger'"));
        assert!(sql.contains("WHERE r.id = 27"));
        assert!(sql.contains("DELETE FROM qd_backtest_ai_reviews"));
        assert!(sql.contains("DELETE FROM qd_backtest_trades"));
        assert!(sql.contains("DELETE FROM qd_backtest_equity_points"));
        assert!(sql.contains("DELETE FROM qd_backtest_runs"));
        assert!(sql.contains("r.user_id = o.user_id RETURNING r.id"));
    }

    #[test]
    fn backtest_delete_rejects_invalid_identifiers_and_run_ids() {
        assert!(build_delete_backtest_sql(0, "quantdinger").is_err());
        assert!(build_delete_backtest_sql(i32::MAX as i64 + 1, "quantdinger").is_err());
        assert!(build_delete_backtest_sql(7, "quantdinger' OR 1=1 --").is_err());
        assert!(validate_env_identifier("-U", "POSTGRES_USER").is_err());
    }
}
