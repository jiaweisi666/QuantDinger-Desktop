# QuantDinger Windows 桌面封装

[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078D4)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB)](https://tauri.app/)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

> 非官方社区封装。QuantDinger 的名称、商标和原项目权利归其各自权利人所有；本项目
> 不修改 QuantDinger 后端、交易逻辑或数据库模型。

本项目是已部署 QuantDinger 的 Windows 桌面入口，不复制、不重构、也不修改
QuantDinger 的业务逻辑。桌面应用使用 Tauri 2、Rust、WebView2 和本机 Docker
CLI，把 `D:\Project\QuantDinger` 中现有的 Compose 服务封装成一个桌面应用。

## 下载与安装

公开下载页面：
[GitHub Releases](https://github.com/jiaweisi666/QuantDinger-Desktop/releases)

- `QuantDinger_0.1.0_x64-setup.exe`：当前用户安装包，不需要管理员权限。
- `QuantDinger.exe`：独立启动文件，解压后可直接运行。
- `SHA256SUMS.txt`：对应发布资产的 SHA-256。

运行条件：

- Windows 10/11 x64。
- Microsoft Edge WebView2 Runtime；当前安装器在缺少运行时使用 Tauri 官方下载引导。
- Docker Desktop 与已经部署在 `D:\Project\QuantDinger` 的 QuantDinger Compose 项目。

首次运行前请先按
[QuantDinger 官方文档](https://github.com/OpenByteInc/QuantDinger)
完成项目部署。本仓库只提供桌面封装，不分发 QuantDinger 数据库、账号、API Key
或容器数据。

## 使用方式

1. 双击桌面上的 **QuantDinger** 图标。
2. 服务未运行时，启动页会显示 Docker Desktop、Docker Engine、Compose 和
   Web/API 的实际状态，点击 **启动服务**。
3. 应用会在后台启动 Docker Desktop（需要时）和现有 Compose 项目；不会拉取或
   重建镜像，也不会创建另一套数据库。
4. Web 与 API 就绪后，同一窗口自动进入 `http://127.0.0.1:8888`，显示原有
   QuantDinger 界面。
5. 右上角 X 默认只隐藏到系统托盘，服务继续运行。

窗口使用一体化自绘标题栏。标题栏中 QuantDinger 标题右侧固定显示：

- **开关**：在 QuantDinger 页面左键点击返回桌面启动器；在启动器内点击无动作。右键点击打开“查看运行状态”“退出应用（服务继续运行）”“关闭服务并退出应用”。
- **应用**：在启动器点击时，服务未启动则提示“请先启动服务”，服务已启动则进入 QuantDinger；已在 QuantDinger 页面时点击无动作。

标题栏右侧提供最小化、最大化/还原、关闭。标题栏可拖动、双击最大化。启动器始终采用浅色界面；进入 QuantDinger 后，标题栏和页面共同采用 QuantDinger 当前的深色或浅色主题。

系统托盘图标：

- 左键单击一次：显示或恢复 QuantDinger 窗口。
- 右键单击：只显示“关闭”和“退出”。“关闭”退出桌面应用但保留服务；“退出”先关闭服务再退出应用。

## 安全边界

- 本地启动页只能调用 5 个固定 Rust Command：状态查询、启动、关闭、重启、打开
  日志目录；不接受任意程序名或命令字符串。
- 远程 QuantDinger 页面不能调用上述 Tauri Commands。标题栏按钮只通过 WebView2
  消息桥提交固定枚举动作（主题、标题栏窗口控制、返回启动器、退出），Rust 端同时
  校验来源地址和动作白名单。
- 进入远程 `http://127.0.0.1:8888` 页面后，WebView2 页面不具备 Tauri IPC
  capability，不能调用这些 Rust Command。
- Docker CLI、Compose 和历史命令输出通过 `CREATE_NO_WINDOW` 子进程运行，标准
  输出和错误输出被捕获，不使用强制结束 Docker 后台进程的方式隐藏窗口。
- 关闭服务只执行 `docker compose stop -t 45`。只有确认没有其他运行中容器时，
  才执行 `docker desktop stop --timeout 90`。
- 不调用 `docker compose down`、`docker compose down -v`、`docker system prune`
  或删除命名卷的命令。
- 应用本身不读取或输出 QuantDinger 的 `.env` 密码，密码仍只由原 Web 登录页使用。

## 架构

- `src/`：本地启动页。显示状态并调用固定的 Tauri Commands。
- `src-tauri/src/service.rs`：服务状态、Docker Desktop、Compose、HTTP 健康探测、
  超时、进程互斥和日志脱敏。
- `src-tauri/src/windows_support.rs`：在不结束进程的前提下隐藏 Docker Desktop
  Dashboard，以及显示原生状态对话框。
- `src-tauri/src/lib.rs`：Tauri 窗口、系统托盘、单实例和后台轮询。
- `src-tauri/src/webview_bridge.rs`：Windows WebView2 初始化脚本和受限消息白名单。
- `src-tauri/src/shell_bridge.js`：原 QuantDinger 页面中的标题栏、主题同步和
  “多页签模式”开关兼容修复；不修改 QuantDinger 原有文件。
- `src-tauri/tests/service_integration.rs`：默认忽略、显式运行的真实 Docker
  集成测试。

服务管理器固定使用 `D:\Project\QuantDinger\docker-compose.yml` 和该目录的
`.env`。应用采用 15 个常驻服务健康、3 个一次性任务退出码为 0、Web 根路径
HTTP 200、`/api/health` 返回 healthy 的联合判定。

## 开发与构建

本机构建缓存和构建目标尽量位于 D 盘：

```powershell
cd D:\Project\QuantDingerDesktop
$env:CARGO_HOME = 'D:\APP\Rust\cargo'
$env:RUSTUP_HOME = 'D:\APP\Rust\rustup'
$env:npm_config_cache = 'D:\Project\QuantDingerDesktop\.cache\npm'
$env:LOCALAPPDATA = 'D:\Project\QuantDingerDesktop\.cache\localappdata'

npm install --no-audit --no-fund
.\node_modules\.bin\tauri.cmd build --bundles nsis
```

当前网络需要通过本机代理访问 GitHub Release 时，可先设置
`HTTP_PROXY`/`HTTPS_PROXY`。NSIS 官方工具可解压到 D 盘并设置：

```powershell
$env:NSIS_PATH = 'D:\Project\QuantDingerDesktop\.cache\tauri-tools\nsis-3.13\nsis-3.13'
```

构建产物：

- 独立 EXE：`src-tauri\target\release\quantdinger-desktop.exe`
- NSIS 安装包：`src-tauri\target\release\bundle\nsis\QuantDinger_0.1.0_x64-setup.exe`
- 交付副本：`dist\`

## 测试

普通 Rust 单元测试：

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml
```

真实 Docker 集成测试会操作当前部署，默认标记为 ignored，必须显式确认后运行：

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test service_integration -- --ignored --nocapture
```

## 已知运行条件

- 目标路径目前固定为 `D:\Project\QuantDinger`。
- WebView2 Runtime 必须可用；当前电脑已安装 Evergreen Runtime。安装包在缺少
  Runtime 时会使用 Tauri 的官方下载引导器。
- 当前未使用商业代码签名证书，Windows SmartScreen 可能对未签名安装包显示提示。
- QuantDinger 前端的 Pyodide Web Worker、LocalStorage、剪贴板、Hash 路由和交易所
  直连 WebSocket 由 WebView2 原生承载；外部行情是否可达仍取决于本机网络。
- 应用日志位于 `%LOCALAPPDATA%\com.quantdinger.desktop\logs`，单文件超过 1 MiB
  时会带时间戳轮转；只读状态探测不写入高频命令日志。

## 许可证

本仓库的桌面封装源代码采用 [MIT License](LICENSE)。Tauri、Rust、Docker、QuantDinger
及其余第三方组件遵循各自许可证。
