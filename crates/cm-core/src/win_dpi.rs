//! Windows DPI awareness and single-instance mutex with automatic window focusing.

#[cfg(windows)]
pub fn enable_per_monitor_dpi_v2() {
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[cfg(not(windows))]
pub fn enable_per_monitor_dpi_v2() {}

#[cfg(windows)]
pub struct SingleInstanceGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

/// Acquire a named Win32 mutex to prevent duplicate app instances.
/// If another instance is already running, optionally locates & focuses its window by title.
pub fn acquire_single_instance(
    mutex_name: &str,
    window_title_to_focus: Option<&str>,
) -> Option<SingleInstanceGuard> {
    if std::env::var("CLASSROOM_ALLOW_MULTI").ok().as_deref() == Some("1") {
        #[cfg(windows)]
        return Some(SingleInstanceGuard {
            handle: std::ptr::null_mut(),
        });
        #[cfg(not(windows))]
        return Some(SingleInstanceGuard);
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
        };

        let wide_name: Vec<u16> = mutex_name.encode_utf16().chain(Some(0)).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide_name.as_ptr()) };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            if let Some(title) = window_title_to_focus {
                let wide_title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
                unsafe {
                    let hwnd = FindWindowW(std::ptr::null(), wide_title.as_ptr());
                    if !hwnd.is_null() {
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                    }
                }
            }
            if !handle.is_null() {
                unsafe {
                    windows_sys::Win32::Foundation::CloseHandle(handle);
                }
            }
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }

    #[cfg(not(windows))]
    {
        let _ = (mutex_name, window_title_to_focus);
        Some(SingleInstanceGuard)
    }
}
