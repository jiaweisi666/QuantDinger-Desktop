use tauri::Manager;

#[cfg(windows)]
pub fn install(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    logger: &crate::service::AppLogger,
) -> Result<(), String> {
    use webview2_com::{
        AddScriptToExecuteOnDocumentCreatedCompletedHandler, WebMessageReceivedEventHandler,
    };
    use windows_core::{HSTRING, PWSTR};

    let app_for_messages = app.clone();
    let logger_for_messages = logger.clone();
    let logger_for_install = logger.clone();

    window
        .with_webview(move |platform| {
            let controller = platform.controller();
            let webview = match unsafe { controller.CoreWebView2() } {
                Ok(webview) => webview,
                Err(error) => {
                    logger_for_install.write(
                        "ERROR",
                        &format!("无法获取 WebView2 核心接口，桌面外壳桥接未安装：{error}"),
                    );
                    return;
                }
            };

            let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };

                let mut source_ptr = PWSTR::null();
                if unsafe { args.Source(&mut source_ptr) }.is_err() {
                    return Ok(());
                }
                let source = webview2_com::take_pwstr(source_ptr);
                if !trusted_source(&source) {
                    return Ok(());
                }

                let mut message_ptr = PWSTR::null();
                if unsafe { args.TryGetWebMessageAsString(&mut message_ptr) }.is_err() {
                    return Ok(());
                }
                let message = webview2_com::take_pwstr(message_ptr);
                handle_message(&app_for_messages, &message, &source, &logger_for_messages);
                Ok(())
            }));
            let mut token = 0_i64;
            if let Err(error) = unsafe { webview.add_WebMessageReceived(&handler, &mut token) } {
                logger_for_install.write(
                    "ERROR",
                    &format!("注册 WebView2 桌面外壳消息处理器失败：{error}"),
                );
                return;
            }

            let script = HSTRING::from(include_str!("shell_bridge.js"));
            let webview_for_script = webview.clone();
            let result =
                AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
                    Box::new(move |completed| unsafe {
                        webview_for_script
                            .AddScriptToExecuteOnDocumentCreated(&script, &completed)
                            .map_err(Into::into)
                    }),
                    Box::new(|result, _| result),
                );
            match result {
                Ok(()) => logger_for_install.write(
                    "INFO",
                    "WebView2 桌面外壳桥接已安装：只接受主题、标题栏、退出与单条回测记录删除的固定动作白名单",
                ),
                Err(error) => logger_for_install.write(
                    "ERROR",
                    &format!("安装 WebView2 桌面外壳初始化脚本失败：{error:?}"),
                ),
            }
        })
        .map_err(|error| format!("调用 WebView2 平台接口失败：{error}"))?;

    // Keep the import used on all supported Tauri feature combinations.
    let _ = app.state::<crate::AppState>();
    Ok(())
}

#[cfg(windows)]
fn trusted_source(source: &str) -> bool {
    source.starts_with("http://127.0.0.1:8888/")
        || source.starts_with("http://localhost:8888/")
        || source.starts_with("http://tauri.localhost/")
        || source.starts_with("https://tauri.localhost/")
        || source.starts_with("tauri://localhost/")
}

#[cfg(windows)]
fn is_remote_quantdinger_source(source: &str) -> bool {
    source.starts_with("http://127.0.0.1:8888/") || source.starts_with("http://localhost:8888/")
}

#[cfg(windows)]
fn handle_message(
    app: &tauri::AppHandle,
    message: &str,
    source: &str,
    logger: &crate::service::AppLogger,
) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(message) else {
        return;
    };
    if value.get("__qdDesktop").and_then(|item| item.as_u64()) != Some(1) {
        // Tauri IPC and ordinary page messages share this transport. Ignore them here.
        return;
    }
    let Some(action) = value.get("action").and_then(|item| item.as_str()) else {
        return;
    };

    match action {
        "switch" => crate::navigate_to_launcher(app),
        "theme" => {
            let theme = match value.get("theme").and_then(|item| item.as_str()) {
                Some("dark") => tauri::Theme::Dark,
                Some("light") => tauri::Theme::Light,
                _ => return,
            };
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_theme(Some(theme));
            }
        }
        "status" => crate::dispatch_status_dialog(app),
        "exit_keep" => {
            if let Some(runtime) = app.try_state::<crate::RuntimeState>() {
                runtime
                    .exit_requested
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
            app.exit(0);
        }
        "exit_stop" => crate::dispatch_stop_and_exit(app),
        "backtest_delete" => {
            if !is_remote_quantdinger_source(source) {
                logger.write("WARN", "拒绝来自非 QuantDinger 页面的回测记录删除动作");
                return;
            }
            let Some(run_id) = value.get("runId").and_then(|item| item.as_i64()) else {
                logger.write("WARN", "忽略缺少有效记录编号的回测删除动作");
                return;
            };
            if !(1..=i32::MAX as i64).contains(&run_id) {
                logger.write("WARN", "忽略超出范围的回测记录编号");
                return;
            }
            let app_for_delete = app.clone();
            let logger_for_delete = logger.clone();
            tauri::async_runtime::spawn(async move {
                let result = app_for_delete
                    .state::<crate::AppState>()
                    .delete_backtest_run(run_id)
                    .await;
                let payload = match result {
                    Ok(deleted) => serde_json::json!({
                        "runId": run_id,
                        "ok": true,
                        "deleted": deleted,
                        "message": if deleted {
                            format!("回测记录 #{run_id} 已删除")
                        } else {
                            format!("回测记录 #{run_id} 已不存在")
                        }
                    }),
                    Err(error) => {
                        logger_for_delete
                            .write("ERROR", &format!("删除回测记录 #{run_id} 失败：{error}"));
                        serde_json::json!({
                            "runId": run_id,
                            "ok": false,
                            "deleted": false,
                            "message": error
                        })
                    }
                };
                if let Ok(detail) = serde_json::to_string(&payload) {
                    let script = format!(
                        "window.dispatchEvent(new CustomEvent('__qd-backtest-delete-result',{{detail:{detail}}}));"
                    );
                    if let Some(window) = app_for_delete.get_webview_window("main") {
                        let _ = window.eval(script);
                    }
                }
            });
        }
        "drag" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.start_dragging();
            }
        }
        "minimize" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.minimize();
            }
        }
        "maximize" => {
            if let Some(window) = app.get_webview_window("main") {
                if window.is_maximized().unwrap_or(false) {
                    let _ = window.unmaximize();
                } else {
                    let _ = window.maximize();
                }
            }
        }
        "window_close" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.close();
            }
        }
        _ => logger.write("WARN", "忽略未授权的 WebView2 桌面外壳动作"),
    }
}

#[cfg(not(windows))]
pub fn install(
    _app: &tauri::AppHandle,
    _window: &tauri::WebviewWindow,
    _logger: &crate::service::AppLogger,
) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    const REMOTE_SHELL: &str = include_str!("shell_bridge.js");

    #[test]
    fn remote_shell_never_recreates_a_dismissed_boot_cover() {
        // Regression guard for the periodic flash caused by a timer recreating
        // the overlay after it had been dismissed.
        assert!(!REMOTE_SHELL.contains("qd-desktop-boot-cover"));
        assert!(!REMOTE_SHELL.contains("ensureBootCover"));
        assert!(!REMOTE_SHELL.contains("revealBootCover"));
    }

    #[test]
    fn remote_shell_hides_outer_scrollbar_in_both_themes() {
        assert!(REMOTE_SHELL.contains(".basic-route-view-shell::-webkit-scrollbar"));
        assert!(REMOTE_SHELL.contains("scrollbar-width: none !important"));
    }

    #[test]
    fn multi_tab_fix_matches_the_shipped_chinese_label() {
        assert!(REMOTE_SHELL.contains("多页签模式"));
        assert!(REMOTE_SHELL.contains("keepMultiTabSwitchSynced"));
    }

    #[test]
    fn remote_shell_contains_confirmable_backtest_cleanup_and_layout_fixes() {
        assert!(REMOTE_SHELL.contains("backtest_delete"));
        assert!(REMOTE_SHELL.contains("__qd-backtest-delete-result"));
        assert!(REMOTE_SHELL.contains("height: calc(100vh - 32px) !important"));
        assert!(REMOTE_SHELL.contains("top: 48px !important"));
        assert!(REMOTE_SHELL.contains("border-right: none !important"));
    }
}
