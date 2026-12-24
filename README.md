![QuantDinger Desktop](docs/banner.svg)

[![Windows x64](https://img.shields.io/badge/Windows-x64-1678F2?logo=windows11&logoColor=white)](#)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-stable-B65B35?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![WebView2](https://img.shields.io/badge/WebView2-Evergreen-4A9E58?logo=microsoftedge&logoColor=white)](#)
[![License](https://img.shields.io/badge/License-MIT-2EA44F)](LICENSE)
[![Version](https://img.shields.io/badge/Release-v0.3.0-6F42C1)](../../releases/latest)

# QuantDinger Desktop

**把已经部署在本机的 QuantDinger 量化工作台，封装成一个真正可直接双击的 Windows 桌面应用。**

QuantDinger Desktop 是面向开发者和本地量化研究者的非官方社区桌面外壳。它不复制、不重写、也不修改 QuantDinger 的交易系统，而是用 Tauri 2、Rust 与 WebView2 为现有的 Docker Compose 部署增加一个轻量、安全、可维护的桌面入口。

> QuantDinger 的名称、商标与核心项目权利归其各自权利人所有。本仓库仅提供独立的 Windows 桌面封装。

## 这个项目解决什么问题

QuantDinger 本身是一套完整的多服务量化系统，通常需要先启动 Docker Desktop，再进入项目目录、运行 Compose、等待健康检查，最后手动打开浏览器。它功能强大，但日常使用入口不够轻巧。

QuantDinger Desktop 把这些步骤收进一个窗口：

| 没有桌面封装 | 使用 QuantDinger Desktop |
|---|---|
| 先找 Docker Desktop，再等 Engine 就绪 | 双击桌面图标，应用自动判断并后台启动 |
| 打开终端并进入 Compose 项目目录 | 固定 Rust 服务管理器后台执行，不弹出终端窗口 |
| 手动等待 15 个常驻服务与 Web/API 就绪 | 实时探测容器、Web 与 API，就绪后自动进入 |
| 在浏览器里单独维护 QuantDinger 页面 | 在同一桌面窗口内直接使用原有 Web 界面 |
| 退出时不确定该不该关闭 Docker | 区分“关闭窗口”“关闭应用”“停止服务并退出” |
| 容易误删数据或影响其他项目 | 只操作 QuantDinger 自己的 Compose 项目，保留所有命名卷 |

它带来的不是另一套量化前端，而是一个更顺手的**启动器、生命周期管理器与桌面容器**。QuantDinger 原有的路由、交易界面、图表、策略、回测、设置和主题都保持原样。

## 界面预览

| 桌面启动器 | QuantDinger 原有工作台 |
|---|---|
| ![浅色桌面启动器](docs/screenshots/launcher.png) | ![浅色 QuantDinger 工作台](docs/screenshots/workspace-light.png) |

应用会跟随 QuantDinger 的浅色或深色主题同步自绘标题栏；启动器本身始终保持统一的浅色体验。切换到 QuantDinger 时不再叠加多段自制闪屏，只保留原页面自身的单一加载过程。

![深色 QuantDinger 工作台](docs/screenshots/workspace-dark.png)

## 核心能力

- **一键启动**：桌面应用自动检测 Docker Desktop、Docker Engine、Compose 服务、Web 与 API。
- **原界面原体验**：WebView2 直接承载 `http://127.0.0.1:8888`，不重新实现交易 UI。
- **后台且安静**：所有 Docker CLI 与 Compose 命令通过隐藏子进程执行，输出被捕获，不弹出 CMD、PowerShell 或 Windows Terminal。
- **安全的生命周期控制**：启动、停止、重启均带超时与互斥；重复点击不会并发执行危险操作。
- **不误伤其他项目**：关闭 QuantDinger 后检查是否还有别的容器运行；只有确认没有其他工作负载时才正常停止 Docker Desktop。
- **窗口关闭不等于停服**：点击右上角关闭按钮默认隐藏到托盘，量化服务继续运行。
- **单实例**：重复双击图标只恢复已有窗口，不会产生多个桌面进程。
- **主题同步**：标题栏跟随 QuantDinger 的浅色/深色主题，启动器保持浅色。
- **桌面布局兼容**：锁定外层错误滚动，避免粘贴长策略后顶部被半遮挡；抽屉与错误提示统一避开 32px 标题栏。
- **回测历史清理**：最近回测记录支持单条删除，带二次确认；固定事务同步清理成交、权益曲线与 AI 复盘。
- **数据零搬迁**：继续使用原来的 Docker Compose、容器、网络、镜像与命名卷。
- **受限桥接**：远程 QuantDinger 网页不能调用本机 Tauri Commands，只能提交严格枚举的标题栏、退出与单条回测清理动作。

## 系统架构

![QuantDinger Desktop 架构图](docs/architecture.svg)

整个项目只有三层职责，边界清晰：

### 1. 桌面应用层

- **Tauri 2 / Wry** 创建单实例原生窗口、系统托盘和自绘标题栏。
- **本地启动器** 是随应用打包的静态页面，负责人性化状态展示与启动、关闭、重启、日志入口。
- **WebView2** 直接加载本机 QuantDinger Web 页面，保留浏览器路由、LocalStorage、Canvas、WebSocket、Pyodide Worker 等能力。
- **受限消息桥** 只接受来源校验通过的主题、标题栏、启动器、状态、退出与单条回测清理动作，不接受任意命令、SQL 或脚本。

### 2. Rust 服务管理层

- `service.rs` 负责真实状态探测、Compose 项目定位、Docker Desktop 启停、HTTP 健康检查、超时、互斥与日志脱敏。
- 桌面启动器只允许调用 5 个固定 Rust Commands：查询状态、启动服务、关闭服务、重启服务、打开日志目录。
- 回测历史清理只接受 QuantDinger 本机页面提交的正整数记录编号，不接收表名或 SQL；事务只删除当前管理员的一条 `qd_backtest_runs` 及其子表数据。
- Docker 与 Compose 全部作为隐藏子进程运行，标准输出和错误输出被捕获，不通过强杀 Docker 进程来隐藏窗口。
- 应用日志写入独立的桌面应用数据目录，超过阈值自动轮转，并遮盖常见密码、Token 与数据库连接串。

### 3. 本机 Docker 运行层

- 继续使用开发者已经部署的 QuantDinger `docker-compose.yml` 与 `.env`。
- 启动时执行 `docker compose up -d --pull never`，不更新、不重建、不重复拉取镜像。
- 停止时执行 `docker compose stop -t 45`，不执行 `down`，更不会执行 `down -v` 或删除命名卷。
- 当前实现针对 QuantDinger 7.x Compose 拓扑：15 个常驻服务、3 个一次性初始化任务，以及原有持久化命名卷。

## 安全与数据保护

桌面封装不进入 QuantDinger 业务链路，也不读取其管理员密码或交易 API Key。

```text
┌──────────────────────────┐
│  QuantDinger 原有系统     │
│  后端 / 前端 / 数据库     │
│  完全保持原样             │
└─────────────┬────────────┘
              │ 仅通过本机 HTTP 与透明页面样式增强交互
┌─────────────▼────────────┐
│  QuantDinger Desktop     │
│  标题栏 / 托盘 / 服务管理 │
└──────────────────────────┘
```

- 不接入真实交易所或券商账户。
- 默认只适合模拟交易、策略研究与回测场景。
- 不把 Docker 管理权限暴露给远程网页。
- 不向网页开放任意本机命令执行能力。
- 回测记录删除必须在界面二次确认；若失败或超时不会显示成功，也不会扩大到其他记录。
- 不打包或上传数据库、账号、密码、API Key、日志、`.env` 或命名卷。
- 不修改 QuantDinger 后端、交易逻辑或数据库结构。
- 发布仓库不包含本机路径、用户名、凭据或运行数据。

## 快速开始

### 环境要求

| 组件 | 要求 |
|---|---|
| Windows | Windows 10 / 11 x64 |
| WebView2 | Microsoft Edge WebView2 Evergreen Runtime |
| Docker | Docker Desktop，建议使用 WSL 2 后端 |
| QuantDinger | 已按官方文档完成一次本机 Compose 部署，服务可正常启动 |
| 权限 | 当前用户安装即可，不需要管理员权限 |

### 安装步骤

1. 按照 [QuantDinger 官方仓库](https://github.com/OpenByteInc/QuantDinger) 与官方 Windows 文档部署一次原项目，确认 Compose 服务已能正常运行。
2. 打开本仓库的 [Releases](../../releases/latest) 页面。
3. 下载并运行 `QuantDinger_0.3.0_x64-setup.exe`。安装器是当前用户模式，并会创建桌面与开始菜单快捷方式。
4. 如果 QuantDinger Compose 项目不在默认位置，在启动应用前把环境变量 `QUANTDINGER_INSTALL_DIR` 指向包含 `docker-compose.yml` 的目录：

```powershell
$env:QUANTDINGER_INSTALL_DIR = "C:\path\to\QuantDinger"
```

5. 双击桌面上的 **QuantDinger** 图标。若服务尚未运行，点击启动器里的 **启动服务**。
6. 等待 Docker Engine、QuantDinger 容器、Web 与 API 全部就绪，应用会自动进入原 QuantDinger 界面。

也可以直接下载 Release 中的 `QuantDinger.exe` 作为独立便携版运行。便携版适合测试；日常使用建议安装版，以获得快捷方式与稳定的升级体验。

> 当前发布包尚未使用商业 Authenticode 证书签名，因此 Windows SmartScreen 可能显示“未知发布者”。请只从本仓库 Releases 页面下载资产，并用随附的 `SHA256SUMS.txt` 校验。

## 日常使用

标题栏中 **QuantDinger** 标识右侧固定提供两个入口：

| 入口 | 左键 | 右键 |
|---|---|---|
| **开关** | 在 QuantDinger 页面返回桌面启动器；已在启动器时无动作 | 打开运行状态、退出应用但保留服务、关闭服务并退出应用 |
| **应用** | 服务已就绪时进入 QuantDinger；未启动时提示先启动；已在应用内时无动作 | 无 |

窗口右上角提供最小化、最大化/还原、关闭。标题栏可拖动，双击可最大化。

### 托盘行为

- **左键单击托盘图标**：立即显示并恢复 QuantDinger 窗口。
- **右键菜单**：仅有“关闭”和“退出”两项。
- **关闭**：退出桌面应用，QuantDinger 与 Docker Desktop 继续在后台运行；之后可通过桌面快捷方式或托盘重新打开。
- **退出**：先安全停止 QuantDinger Compose 项目；若没有其他运行中的容器，再正常停止 Docker Desktop，最后退出桌面进程。

### 服务按钮

| 按钮 | 行为 |
|---|---|
| 启动服务 | 按需启动 Docker Desktop，等待 Engine，执行现有 Compose 的 `up -d --pull never`，等待全部服务与 HTTP 健康 |
| 关闭服务 | 仅停止 QuantDinger 的 Compose 项目；保留容器与命名卷；根据其他容器占用决定是否正常停止 Docker Desktop |
| 重启服务 | 对现有 Compose 项目执行带超时的 `restart`，不重建容器或删除数据 |
| 打开日志目录 | 打开桌面应用自己的日志目录，不导出 QuantDinger 账号或密钥 |

## 本地开发

### 工具链

- Node.js 20 或更新版本
- Rust stable，MSVC 工具链
- Tauri CLI 2.13 或兼容版本
- Windows 10/11 SDK 与 WebView2 Runtime
- Docker Desktop 与一份已部署的 QuantDinger Compose 项目

### 安装依赖

```powershell
npm ci
```

### 开发模式

先为当前终端指定 QuantDinger Compose 项目目录，再启动 Tauri：

```powershell
$env:QUANTDINGER_INSTALL_DIR = "C:\path\to\QuantDinger"
npm run dev
```

### 运行测试

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --lib
```

真实 Docker 集成测试会启动、停止本机服务，默认标记为 `ignored`，只在明确需要时执行：

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test service_integration -- --ignored --nocapture
```

### 构建发布包

```powershell
npm run build:nsis
```

构建产物位于：

- `src-tauri/target/release/quantdinger-desktop.exe`
- `src-tauri/target/release/bundle/nsis/QuantDinger_<version>_x64-setup.exe`

Tauri 首次打包会下载并校验官方 NSIS 与 NSIS plugin 工具；具体缓存目录由 Tauri 与 Windows 用户缓存策略决定。

## 项目结构

```text
QuantDinger-Desktop/
├─ src/                              # 浅色桌面启动器静态页面
│  ├─ index.html
│  ├─ main.js
│  └─ styles.css
├─ src-tauri/
│  ├─ capabilities/                  # 仅本地启动器可用的 Tauri 权限
│  ├─ icons/                         # 应用图标
│  ├─ src/
│  │  ├─ service.rs                  # Docker / Compose 生命周期与健康检查
│  │  ├─ webview_bridge.rs           # WebView2 注入与消息白名单
│  │  ├─ shell_bridge.js             # 标题栏、抽屉/提示避让、回测历史清理等兼容增强
│  │  ├─ windows_support.rs          # 原生状态对话框与 Dashboard 隐藏
│  │  └─ lib.rs                      # Tauri Commands、窗口、托盘、单实例
│  ├─ tests/service_integration.rs   # 显式运行的真实 Docker 集成测试
│  └─ tauri.conf.json
├─ docs/
│  ├─ architecture.svg               # 架构图
│  ├─ banner.svg                     # README 横幅
│  └─ screenshots/                   # 脱敏后的真实界面截图
├─ scripts/generate-icons.ps1
├─ package.json
└─ README.md
```

## 已验证内容

以下结果来自 Windows 11 x64、WSL 2 Docker Desktop 与 QuantDinger 7.0.4 的真实本机测试：

| 检查项 | 结果 |
|---|---|
| Docker Desktop 停止时从启动器启动 | 通过，自动启动 Docker、现有 Compose、等待 15/15 常驻服务健康 |
| Web 与 API 健康 | 通过，Web 根路径与 `/api/health` 均正常 |
| WebView2 加载原 QuantDinger 界面 | 通过，原有路由、图表、设置与多页签页面正常交互 |
| 应用页持续稳定性 | 通过，复测期间不再周期性出现加载遮罩或闪屏 |
| 浅色与深色主题同步 | 通过，标题栏与页面主题一致，文字可读 |
| 右侧外层滚动条槽位 | 通过，浅色与深色主题下均不再出现残留边栏 |
| 策略页粘贴长代码后强制滚出外层 | 通过，外层 `scrollY` 始终为 0，顶部不再半遮挡 |
| 策略编辑器右侧竖线 | 通过，1px 灰色边框已移除，编辑区与页面右侧颜色连续 |
| 版本历史与最近回测抽屉 | 通过，抽屉从标题栏下方开始，标题与关闭按钮完整可见 |
| 错误提示层 | 通过，从 `top: 16px` 下移到 `48px`，不再被标题栏遮挡 |
| 启动器到 QuantDinger 的切换 | 通过，不再依次出现自制过渡页、原加载页、自制遮罩三帧 |
| 多页签模式关闭后重新开启 | 通过，页签栏与实际开关外观保持同步 |
| 最近回测记录单条删除 | 通过，每条记录显示独立叉号与风险确认弹窗 |
| 回测删除事务范围 | 通过，仅删除确认的记录及成交、权益曲线、AI 复盘，其他记录和策略源码不受影响 |
| 托盘左键单击 | 通过，一次点击恢复窗口 |
| 窗口关闭与托盘退出语义 | 通过，关闭窗口不停止服务 |
| Docker 管理命令隐藏执行 | 通过，不出现 CMD、PowerShell 或 Windows Terminal 窗口 |
| 其他 Compose 项目保护 | 通过，存在其他运行容器时保留 Docker Desktop |
| 命名卷与数据保护 | 通过，只使用 `stop`，不删除容器数据与命名卷 |
| Rust 单元与回归测试 | 通过，包含 Compose 解析、日志脱敏、主题样式、多页签、布局避让与回测删除事务回归 |

测试报告见 [DESKTOP_APP_TEST_REPORT.md](DESKTOP_APP_TEST_REPORT.md)。

## 常见问题

### 启动器提示“未找到 QuantDinger 项目目录”

确认 `QUANTDINGER_INSTALL_DIR` 指向的目录真实存在，并且目录里同时有 `docker-compose.yml` 与部署所需的 `.env`。修改用户环境变量后，请重新启动桌面应用或重新登录 Windows。

### Docker 长时间没有就绪

先确认 Docker Desktop 能独立启动并切换为 WSL 2 后端，再执行 `docker info`。桌面应用对启动、停止、重启都有超时，不会通过强杀后台进程来伪装成功。

### 8888 或 5000 端口被占用

Stop 占用端口的程序，或确认是否已有另一套 QuantDinger 正在运行。桌面应用不会修改原项目端口，也不会覆盖 `docker-compose.yml`。

### 页面是空白或加载失败

在启动器查看 Web 与 API 卡片，并打开日志目录检查桌面端错误；同时用 `docker compose ps -a` 检查后端、前端与数据库健康状态。不要用删除命名卷或重建数据库的方式处理连接问题。

### 安装或启动时出现 SmartScreen

当前构建没有商业代码签名证书。核对你下载文件的 SHA-256 与 Release 中的 `SHA256SUMS.txt` 是否一致，并只从本仓库 Releases 获取二进制文件。

### 其他项目也会被停止吗

不会。关闭 QuantDinger 后，应用会先查询是否还有别的运行中容器；存在其他项目时保留 Docker Desktop。

### 为什么外部行情有时不可用

QuantDinger 的行情连接仍由原系统直接发往外部数据源，可用性取决于本机网络、地区限制与数据源策略。桌面封装不会绕过第三方访问限制。

## 已知边界

- 桌面封装不是 QuantDinger 官方发行版，也不替代原项目的安装与升级流程。
- 应用只封装桌面入口和服务生命周期，不提供云端行情代理、实盘托管或交易风控。
- 当前发布包未签名，可能触发 SmartScreen“未知发布者”提示。
- QuantDinger 升级后若 Compose 服务拓扑发生变化，应同步更新健康检查与测试。
- 本项目不主张对 QuantDinger 名称、商标或原项目代码拥有权利。

## 许可证

本仓库中独立编写的桌面封装源码采用 [MIT License](LICENSE)。Tauri、Rust、WebView2、Docker、QuantDinger 及其他第三方组件分别遵循各自许可证。

## 致谢

- [OpenByteInc/QuantDinger](https://github.com/OpenByteInc/QuantDinger)
- [Tauri](https://tauri.app/)
- [Rust](https://www.rust-lang.org/)
- [Microsoft Edge WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)
- [Docker Desktop](https://www.docker.com/products/docker-desktop/)
