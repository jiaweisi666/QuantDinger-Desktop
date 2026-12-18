# QuantDinger 桌面封装测试报告

测试日期：2026-12-17（Asia/Shanghai）

## 1. 实际架构

- Tauri 2.13.1、`tauri-runtime-wry` 2.14.0、WebView2。
- Rust `1.100.1`，`x86_64-pc-windows-msvc`。
- 本地静态启动页 + 受控 Rust Commands。
- Docker CLI / Docker Compose 现有 `D:\Project\QuantDinger\docker-compose.yml`。
- 单实例插件 `tauri-plugin-single-instance` 2.5.5。
- 一体化自绘标题栏、系统托盘、后台状态轮询和 HTTP 健康探测。
- 受限 WebView2 消息桥：远程页面只能提交标题栏、主题和退出动作，不能调用 Docker
  Tauri Commands。

桌面应用与原 QuantDinger 保持独立。没有修改 QuantDinger Compose、后端或 Vue 前端。

## 2. 实际交付物

| 交付物 | 路径 | 大小 |
|---|---|---:|
| 独立 EXE 交付副本 | `D:\Project\QuantDingerDesktop\dist\QuantDinger.exe` | 11,389,440 字节 |
| x64 NSIS 安装包 | `D:\Project\QuantDingerDesktop\dist\QuantDinger_0.1.0_x64-setup.exe` | 2,506,520 字节 |
| 安装后的程序 | `%LOCALAPPDATA%\QuantDinger\quantdinger-desktop.exe` | 11,389,440 字节 |
| 桌面快捷方式 | `%USERPROFILE%\Desktop\QuantDinger.lnk` | 指向安装后的程序 |
| 开始菜单快捷方式 | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\QuantDinger.lnk` | 指向安装后的程序 |

源构建输出：

- `D:\Project\QuantDingerDesktop\src-tauri\target\release\quantdinger-desktop.exe`
- `D:\Project\QuantDingerDesktop\src-tauri\target\release\bundle\nsis\QuantDinger_0.1.0_x64-setup.exe`

`dist` 副本与对应构建输出 SHA-256 一致。安装器会在安装时修改二进制中的打包类型元数据，
因此安装后的文件哈希与独立 EXE 哈希不同是预期行为。

## 3. 自动化测试

Rust 单元测试：3 passed，0 failed。

真实 Docker 集成测试：

| 测试 | 结果 |
|---|---|
| `stop_preserves_another_project_then_start_recovers` | 通过 |
| `stop_without_other_containers_stops_docker_gracefully` | 通过 |

第二个测试存在时，独立 `qd-desktop-sentinel` 容器保持运行，Docker Desktop 未被关闭；
QuantDinger 停止后可重新启动并恢复 15/15 healthy。Sentinel 随后已正常停止并自动移除。
无其他容器时，应用正常停止 Compose 与 Docker Desktop，不使用强制结束参数。

## 4. 实机功能测试

| 用户场景 | 结果 |
|---|---|
| Docker Desktop 完全停止时打开桌面应用 | 启动页正确显示停止状态 |
| 点击“启动服务”自动启动 Docker Engine | 通过 |
| 自动执行现有 Compose 启动，不拉取/重建镜像 | 通过 |
| 等待全部常驻服务、Web、API 就绪 | 通过 |
| WebView2 自动进入 `http://127.0.0.1:8888` | 通过 |
| Docker Desktop 已运行时直接打开应用 | 通过 |
| QuantDinger 已运行时直接进入原系统 | 通过 |
| 重复启动应用或再次点击桌面快捷方式 | 单实例，只保留一个窗口/进程 |
| 通过原 QuantDinger 登录页登录 | 通过 |
| 原 Portfolio、Backtest、侧栏和 Hash 路由 | 通过 |
| 市场行情组件加载 | 通过 |
| 关闭窗口 X / Alt+F4 后隐藏到托盘 | 通过，服务继续运行 |
| 从桌面快捷方式重新打开 | 恢复已有窗口 |
| 应用进程数 | 单实例 1 个 |
| 终端或 Docker Dashboard 可见窗口 | 未发现 |
| “开关 / 应用”位于标题栏 QuantDinger 标题右侧 | 通过 |
| 启动器浅色整体风格 | 通过 |
| QuantDinger 浅色/深色主题整窗同步 | 通过 |
| 服务未启动时点击“应用”弹出“请先启动服务” | 通过 |
| 服务已运行时远程点击“开关”停留启动器 | 通过 |
| 启动器点击“应用”返回 QuantDinger | 通过 |
| 远程“开关”右键三项菜单 | 通过 |
| “查看运行状态” | 通过 |
| 多页签模式关闭后重新开启 | 通过，页签栏和开关状态一致 |
| 标题栏三个窗口控制按钮的统一矢量对齐 | 通过 |
| 去掉选中导航项左侧强调线 | 通过 |
| 启动器到 QuantDinger 的同主题过渡与加载遮罩 | 通过 |

登录状态由 WebView2 持久化保存；重新打开已安装应用后直接进入原系统。

## 5. Docker 与数据保护

- QuantDinger 15 个常驻服务全部 healthy。
- PostgreSQL 正常，应用正常启动后 schema 自动迁移至 121 张 public 表。
- 原有 5 个命名卷全部存在：
  `quantdinger_postgres_data`、`quantdinger_backend_data`、
  `quantdinger_backend_logs`、`quantdinger_celery_redis_data`、
  `quantdinger_kafka_data`。
- 初始备份仍存在：`D:\Project\QuantDinger\backups\quantdinger-initial-20261119-010558.dump`。
- Docker 镜像、容器与卷仍位于 D 盘的 Docker Desktop WSL 数据磁盘。

## 6. 兼容性处理

- Docker Desktop CLI 支持 `start --detach`、`stop --timeout`、`status`。
- 为消除 Dashboard 闪现，本机 Docker Desktop 官方设置已设为
  `openUiOnStartupDisabled=true`，原设置备份位于
  `D:\Project\QuantDingerDesktop\.cache\docker-settings-before-dashboard-suppression.json`。
- 应用额外启动 30 秒窗口监视线程，每 50 ms 隐藏属于 Docker Desktop 的 Dashboard
  窗口，不结束 Docker 进程。
- 应用日志位于 `%LOCALAPPDATA%\com.quantdinger.desktop\logs`。只读状态探测已静音，
  大于 1 MiB 时自动轮转。

## 7. 尚未解决或需注意

- 安装包和 EXE 未使用商业 Authenticode 证书签名，SmartScreen 可能显示未知发布者提示。
- 原 QuantDinger 的外部行情源仍受本机网络地域限制；Binance 公共接口此前返回 451、
  Bybit 返回 403。WebView2 支持前端标准 WebSocket，但本次没有绕过这些外部限制。
- 未执行真实交易、下单或回测任务，避免改动业务数据；已验证登录、主界面、行情组件、
  路由与回测页可以正常交互。
- Pyodide Web Worker 和系统剪贴板的源码兼容性已审计，未进行大规模代码执行或图片复制
  压力测试。
- C 盘仅保留当前用户安装的小型桌面程序及标准应用日志/WebView2 用户数据；源码、下载、
  构建缓存、Docker 数据和 QuantDinger 数据均优先位于 D 盘。
