# QuantDinger Desktop v0.3.0 测试报告

测试日期：2026-12-24

测试平台：Windows 11 x64、WSL 2、Docker Desktop、QuantDinger 7.0.4

## 1. 架构与范围

- Tauri 2.13.1、`tauri-runtime-wry` 2.14.0、WebView2。
- Rust stable MSVC，`x86_64-pc-windows-msvc`。
- 静态本地启动器 + 5 个固定 Rust Commands。
- 服务管理器通过隐藏的 Docker CLI 与 Compose v2 子进程管理现有 QuantDinger 部署。
- WebView2 直接显示 QuantDinger 原 Web 界面，不复制或重写交易前端。
- 远程页面只通过受限消息桥提交固定动作，不能调用本地 Rust Commands。
- 桌面封装没有修改 QuantDinger 后端、交易逻辑、Compose 文件或数据库结构。

## 2. 发布资产

| 交付物 | 位置 |
|---|---|
| 独立 EXE | `dist/QuantDinger.exe` |
| 当前用户 NSIS 安装包 | `dist/QuantDinger_0.3.0_x64-setup.exe` |
| 校验文件 | `dist/SHA256SUMS.txt` |
| 安装后的程序 | `%LOCALAPPDATA%\QuantDinger\quantdinger-desktop.exe` |
| 桌面快捷方式 | `%USERPROFILE%\Desktop\QuantDinger.lnk` |
| 开始菜单快捷方式 | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\QuantDinger.lnk` |

安装器使用当前用户模式，不需要管理员权限。安装器会在打包后的程序内写入安装类型元数据，
因此安装目录中的可执行文件哈希与便携 EXE 不完全相同属于预期行为。

## 3. 自动化回归

### Rust 单元与回归测试

执行：

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --lib
```

结果：**10 passed，0 failed**。覆盖：

- Compose JSON 多种输出格式解析。
- PostgreSQL 连接串与密码类日志脱敏。
- `QUANTDINGER_INSTALL_DIR` 项目目录覆盖与默认值解析。
- 远程外壳不会重建已关闭的加载遮罩，防止定时闪屏回归。
- 浅色与深色主题均隐藏外层滚动条槽位。
- 多页签修复匹配 QuantDinger 实际中文标签“多页签模式”。
- 外层滚动锁定、Ant Design 抽屉/错误提示避让与策略编辑器右侧边线修复。
- 回测删除 SQL 只匹配当前管理员和指定 `run_id`，四张关联表处于同一事务。
- 回测删除拒绝无效记录编号、以选项前缀开头的配置值及含 SQL 注入片段的用户名。
- WebView2 固定动作白名单包含单条回测删除，并由远程 QuantDinger 来源校验限制。

### 真实 Docker 集成测试

以下行为已在原有封装测试中通过，v0.3.0 未改变服务管理核心逻辑：

| 场景 | 结果 |
|---|---|
| 有其他项目容器运行时，只停止 QuantDinger，Docker Desktop 保留 | 通过 |
| 没有其他容器时，正常停止 Compose 与 Docker Desktop | 通过 |
| 停止后不删除命名卷，重新启动恢复 15/15 常驻服务健康 | 通过 |

## 4. v0.3.0 实机验证

### 启动、退出与数据保护

| 场景 | 结果 |
|---|---|
| Docker Desktop 完全停止时打开桌面应用 | 启动器正确呈现 Docker 与 Engine 未运行 |
| 点击“启动服务” | 后台启动 Docker Desktop，未出现终端窗口 |
| 等待 Engine 并运行现有 Compose | 使用 `up -d --pull never`，未拉取、未重建镜像 |
| 核心服务健康 | 15/15 个常驻服务 healthy，3 个一次性任务退出码为 0 |
| Web 与 API | `http://127.0.0.1:8888` 与 `http://127.0.0.1:5000/api/health` 正常 |
| QuantDinger 已运行时重新打开应用 | 直接进入原系统，不重复启动 Compose |
| 关闭窗口 X | 隐藏到托盘，服务继续运行 |
| 单实例 | 重复启动只恢复已有窗口 |
| 命名卷 | 原有 5 个命名卷保持不变，未执行任何删除卷命令 |

### v0.2.0 既有界面与交互修复

| 检查项 | 结果 |
|---|---|
| 应用页面长时间停留 | 不再周期性出现“正在加载 QuantDinger”遮罩，无反复闪烁 |
| 浅色主题右侧边缘 | 外层滚动条槽位消失，页面铺满窗口宽度 |
| 深色主题右侧边缘 | 外层滚动条槽位消失，不再出现浅色竖向残留区 |
| 启动器返回 QuantDinger | 不再出现“自制进入页 → 原加载页 → 自制加载遮罩”多段画面 |
| 已就绪状态点击“应用” | 使用最近一次真实健康状态立即导航，无额外命令往返延迟 |
| 多页签模式关闭 | 页签栏消失，开关为关闭外观 |
| 多页签模式重新开启 | 页签栏恢复，开关立即并持续保持开启外观 |
| 标题栏主题同步 | 深色页面标题栏为深色，浅色页面标题栏为浅色 |
| 托盘单击恢复窗口 | 一次点击即可显示，不需要点击两次 |
| 托盘右键菜单 | 仅“关闭”与“退出”，行为与菜单语义一致 |

多页签模式的修复通过真实 WebView2 页面验证：

- 关闭后 DOM 状态为 `class="ant-switch ant-switch-small"`、`aria-checked="false"`，页签栏不存在。
- 重新开启后立即为 `ant-switch-checked`、`aria-checked="true"`。
- 等待 Vue 页面完成后续重绘后仍保持开启，背景色与页签栏状态一致。

### v0.3.0 布局修复与回测历史清理

| 检查项 | 结果 |
|---|---|
| 策略页外层文档尺寸 | 修复后 `html/body` 均为 `1440 × 900`，`overflow: hidden` |
| 长策略粘贴后的外层滚动 | 强制调用 `window.scrollTo(0, 500)` 后 `scrollY` 仍为 `0`，顶部不移动、不半遮挡 |
| 策略页编辑器右边框 | `.code-section` 计算样式为 `border-right: 0px none` |
| 右侧像素连续性 | 原 `#E8E8E8` 竖线消失，编辑区最右列与相邻区域同为 `#FFFFFF` |
| 版本历史抽屉 | 根节点位于 `y=32`、高 `868px`，标题位于 `y=48`，完整可见 |
| 最近回测记录抽屉 | 根节点位于 `y=32`、高 `868px`，标题与关闭按钮不再被裁切 |
| Ant Design 错误提示层 | 计算定位从 `top: 16px` 调整为 `top: 48px`，处于标题栏下方 |
| 回测记录删除入口 | 每条记录右上角显示独立 24px 叉号，不嵌套在原记录按钮内 |
| 删除确认弹窗 | 显示记录编号、删除范围与不可恢复提示，提供“取消”和“删除记录” |
| 取消删除 | 弹窗关闭，记录、成交明细与权益点数量保持不变 |
| 不存在编号的桥接删除 | 返回 `ok=true, deleted=false`，数据库数量保持不变 |
| 单条删除事务 | 实机日志确认按记录的 `run_id` 分别执行并 `deleted=true` |
| 子表同步清理 | 删除后对应成交明细、权益曲线与 AI 复盘同步移除 |
| 空历史列表 | 无记录时删除覆盖层为 `display: none`，不残留叉号 |

回测历史清理采用桌面封装层的固定事务：Rust 只接受正整数 `run_id`，从项目 `.env`
读取管理员与数据库标识并做字符白名单校验，然后通过隐藏的 `docker exec psql`
执行固定的 `BEGIN … COMMIT`。它不接收任意 SQL，不修改表结构，也不触碰策略源码。

## 5. 兼容性与安全边界

- Docker Desktop CLI 支持 `start --detach`、`stop --timeout`、`status`。
- Docker Dashboard 启动闪现由无强杀窗口隐藏线程和 Docker 官方启动设置共同处理。
- 远程 QuantDinger 页面不具备 Tauri Command 权限。
- WebView2 消息桥校验来源地址与动作枚举；回测删除只允许 `127.0.0.1:8888` 或
  `localhost:8888` 页面提交的正整数编号；未知动作只记录警告并忽略。
- 删除事务先锁定当前管理员拥有的目标记录，再同步清理
  `qd_backtest_ai_reviews`、`qd_backtest_trades`、`qd_backtest_equity_points`
  与 `qd_backtest_runs`；任一 SQL 错误会由事务回滚。
- 应用日志位于 `%LOCALAPPDATA%\com.quantdinger.desktop\logs`，超过 1 MiB 自动轮转。
- 只读状态探测不产生高频命令日志。
- 仓库与发布资产不包含 `.env`、数据库、账号、密码、API Key、命名卷、用户日志或本机截图中的个人信息。

## 6. 注意事项

- 安装包与 EXE 未使用商业 Authenticode 证书签名，SmartScreen 可能显示未知发布者提示。
- QuantDinger 外部行情源的可达性取决于本机网络与数据源地区策略，桌面封装不会绕过限制。
- 未执行真实交易、下单或实盘操作；测试只使用模拟环境与原系统的研究界面。
- QuantDinger 升级后若 Compose 服务列表或前端标签发生变化，应重新运行本报告的回归项。
- 当前用户安装目录、WebView2 用户数据与标准应用日志可能位于系统用户目录；源码、构建缓存、Docker 镜像、容器与持久化卷可继续放在开发者指定的数据盘。
