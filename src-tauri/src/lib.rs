pub mod service;
mod webview_bridge;
mod windows_support;

use service::{AppState, AppStatus, ServiceManager};
use std::{
    path::PathBuf,
    process::Command as ProcessCommand,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, Theme, WindowEvent,
};

#[derive(Clone)]
struct RuntimeState {
    exit_requested: Arc<AtomicBool>,
    status_url: Arc<StdMutex<Option<tauri::Url>>>,
}

impl RuntimeState {
    fn new() -> Self {
        Self {
            exit_requested: Arc::new(AtomicBool::new(false)),
            status_url: Arc::new(StdMutex::new(Some(
                tauri::Url::parse("http://tauri.localhost/")
                    .expect("the built-in Tauri local URL is valid"),
            ))),
        }
    }
}

#[tauri::command]
async fn get_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    Ok(state.get_status().await)
}

#[tauri::command]
async fn start_services(state: State<'_, AppState>) -> Result<AppStatus, String> {
    state.start_services().await
}

#[tauri::command]
async fn stop_services(state: State<'_, AppState>) -> Result<AppStatus, String> {
    state.stop_services().await
}

#[tauri::command]
async fn restart_services(state: State<'_, AppState>) -> Result<AppStatus, String> {
    state.restart_services().await
}

#[tauri::command]
fn open_logs_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.logger().logs_dir();
    ProcessCommand::new("explorer.exe")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("无法打开日志目录 {}: {error}", dir.display()))
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn navigate_to_launcher(app: &AppHandle) {
    let Some(runtime) = app.try_state::<RuntimeState>() else {
        return;
    };
    let Some(mut url) = runtime.status_url.lock().ok().and_then(|url| url.clone()) else {
        return;
    };
    url.set_query(Some("qd=launcher"));
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_theme(Some(Theme::Light));
        let _ = window.navigate(url);
        show_main_window(app);
    }
}

fn dispatch_stop_and_exit(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>().inner().clone();
        match state.stop_services().await {
            Ok(_) => {
                if let Some(runtime) = app.try_state::<RuntimeState>() {
                    runtime.exit_requested.store(true, Ordering::SeqCst);
                }
                app.exit(0);
            }
            Err(error) => {
                show_main_window(&app);
                let _ = app.emit("service-operation-failed", error);
            }
        }
    });
}

fn dispatch_status_dialog(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>().inner().clone();
        let status = state.get_status().await;
        let message = format!(
            "Docker Desktop：{}\nDocker Engine：{}\nQuantDinger：{}/{} 个常驻服务健康\nWeb：{}\nAPI：{}\n\n{}",
            if status.docker_running { "运行中" } else { "未运行" },
            status
                .engine_version
                .as_deref()
                .map(|version| format!("运行中（{version}）"))
                .unwrap_or_else(|| "未运行".to_string()),
            status.healthy_services,
            status.expected_services,
            if status.web_healthy { "正常" } else { "未就绪" },
            if status.api_healthy { "正常" } else { "未就绪" },
            status.message
        );
        let _ = tauri::async_runtime::spawn_blocking(move || {
            windows_support::show_information_dialog("QuantDinger 运行状态", &message);
        })
        .await;
    });
}

fn dispatch_tray_action(app: &AppHandle, id: &str) {
    match id {
        "tray_close" => {
            if let Some(runtime) = app.try_state::<RuntimeState>() {
                runtime.exit_requested.store(true, Ordering::SeqCst);
            }
            app.exit(0);
        }
        "tray_exit" => dispatch_stop_and_exit(app),
        _ => {}
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let close = MenuItem::with_id(app, "tray_close", "关闭", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "tray_exit", "退出", true, None::<&str>)?;
    let tray_menu = Menu::with_items(app, &[&close, &exit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("default window icon".into()))?;

    TrayIconBuilder::with_id("quantdinger-tray")
        .icon(icon)
        .tooltip("QuantDinger · 正在检测本地服务")
        .menu(&tray_menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| dispatch_tray_action(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .invoke_handler(tauri::generate_handler![
            get_status,
            start_services,
            stop_services,
            restart_services,
            open_logs_folder
        ])
        .setup(|app| {
            let logs_dir = app.path().app_log_dir().unwrap_or_else(|_| {
                PathBuf::from(r"D:\Project\QuantDingerDesktop\.cache\app-logs")
            });
            let manager = ServiceManager::new(logs_dir)?;
            let state = AppState::new(manager);
            let runtime = RuntimeState::new();
            app.manage(state.clone());
            app.manage(runtime.clone());

            build_tray(app)?;

            let main_window = app
                .get_webview_window("main")
                .ok_or_else(|| tauri::Error::WindowNotFound)?;
            let _ = main_window.set_theme(Some(Theme::Light));
            webview_bridge::install(app.handle(), &main_window, state.logger())?;

            let exit_requested = runtime.exit_requested.clone();
            let window_for_close = main_window.clone();
            main_window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if !exit_requested.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window_for_close.hide();
                    }
                }
            });

            let monitor_app = app.handle().clone();
            let monitor_state = state.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let status = monitor_state.monitor_status().await;
                    if let Some(tray) = monitor_app.tray_by_id("quantdinger-tray") {
                        let state_text = if status.ready {
                            "服务已就绪"
                        } else if status.busy {
                            "正在管理服务"
                        } else if status.engine_running {
                            "Docker 已运行，服务未启动"
                        } else {
                            "服务已停止"
                        };
                        let _ = tray.set_tooltip(Some(format!("QuantDinger · {state_text}")));
                    }
                    let _ = monitor_app.emit("service-status", &status);
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run QuantDinger desktop application");
}
