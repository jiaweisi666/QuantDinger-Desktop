#[cfg(windows)]
pub fn hide_docker_dashboard_windows(logger: &crate::service::AppLogger) {
    use std::ffi::c_void;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible, ShowWindow, SW_HIDE,
        },
    };

    struct SearchContext {
        hidden: u32,
    }

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> i32 {
        let context = &mut *(lparam as *mut SearchContext);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }

        let mut pid = 0_u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return 1;
        }

        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return 1;
        }
        let mut path_buffer = [0_u16; 1024];
        let mut path_len = path_buffer.len() as u32;
        let path_ok =
            QueryFullProcessImageNameW(process, 0, path_buffer.as_mut_ptr(), &mut path_len);
        CloseHandle(process);
        if path_ok == 0 {
            return 1;
        }
        let process_path = String::from_utf16_lossy(&path_buffer[..path_len as usize]);
        let lower_path = process_path.to_ascii_lowercase();
        if !lower_path.contains(r"\dockerdesktop\") && !lower_path.contains(r"\docker\docker\") {
            return 1;
        }

        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return 1;
        }
        let mut title_buffer = vec![0_u16; title_len as usize + 1];
        let copied = GetWindowTextW(hwnd, title_buffer.as_mut_ptr(), title_buffer.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&title_buffer[..copied as usize]);
        if title.to_ascii_lowercase().contains("docker desktop") {
            ShowWindow(hwnd, SW_HIDE);
            context.hidden += 1;
        }
        1
    }

    let mut context = SearchContext { hidden: 0 };
    unsafe {
        EnumWindows(
            Some(callback),
            (&mut context as *mut SearchContext) as LPARAM,
        );
    }
    if context.hidden > 0 {
        logger.write(
            "INFO",
            &format!(
                "已隐藏 {} 个由 Docker Desktop 启动流程显示的 Dashboard 窗口（未终止进程）",
                context.hidden
            ),
        );
    }

    let _ = std::mem::size_of::<c_void>();
}

#[cfg(windows)]
pub fn start_dashboard_suppression(
    logger: crate::service::AppLogger,
    duration: std::time::Duration,
) {
    std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + duration;
        while std::time::Instant::now() < deadline {
            hide_docker_dashboard_windows(&logger);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
}

#[cfg(windows)]
pub fn show_information_dialog(title: &str, message: &str) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_TOPMOST,
    };

    fn wide(value: &str) -> Vec<u16> {
        std::ffi::OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let title = wide(title);
    let message = wide(message);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
}

#[cfg(not(windows))]
pub fn hide_docker_dashboard_windows(_logger: &crate::service::AppLogger) {}

#[cfg(not(windows))]
pub fn start_dashboard_suppression(
    _logger: crate::service::AppLogger,
    _duration: std::time::Duration,
) {
}

#[cfg(not(windows))]
pub fn show_information_dialog(_title: &str, _message: &str) {}
