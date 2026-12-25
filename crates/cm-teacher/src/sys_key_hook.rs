//! Foreground-strict Win32 system-key forwarder for Teacher remote control.
//! ONLY intercepts OS-reserved keys (Win, Alt+Tab, Alt+F4, Ctrl+Esc, PrintScreen) while
//! `GetForegroundWindow() == target_hwnd`. Stops immediately on blur/close.

use serde_json::Value;

#[cfg(windows)]
mod imp {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, IsChild, PeekMessageW,
        PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYUP, WM_QUIT, WM_SYSKEYUP,
    };

    static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
    static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
    static WIN_HELD: AtomicBool = AtomicBool::new(false);
    static CALLBACK: OnceLock<Mutex<Option<Box<dyn Fn(Value) + Send + Sync>>>> = OnceLock::new();

    unsafe extern "system" fn kbd_cb(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 && HOOK_ACTIVE.load(Ordering::Relaxed) {
            let target = TARGET_HWND.load(Ordering::Relaxed);
            let fg = GetForegroundWindow();
            let is_our_window = !fg.is_null() && ((fg as isize) == target || IsChild(target as _, fg) != 0);
            if target == 0 || !is_our_window {
                WIN_HELD.store(false, Ordering::Relaxed);
                return CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam);
            }
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let vk = info.vkCode;
            let scan = info.scanCode & 0xFF;
            let extended = (info.flags & 0x01) != 0;
            let is_up = wparam as u32 == WM_KEYUP || wparam as u32 == WM_SYSKEYUP;
            let alt_down = (info.flags & 0x20) != 0 || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
            let ctrl_down = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;

            if vk == VK_LWIN as u32 || vk == VK_RWIN as u32 {
                WIN_HELD.store(!is_up, Ordering::Relaxed);
                emit(json!({ "event": if is_up { "key_up" } else { "key_down" }, "vk": vk, "scan": scan, "extended": extended }));
                return 1;
            }
            let intercept = matches!(vk, 0x5D | 0x2C) // Apps, PrintScreen
                || (alt_down && matches!(vk, 0x09 | 0x1B | 0x20 | 0x73)) // Alt+Tab/Esc/Space/F4
                || (ctrl_down && vk == 0x1B) // Ctrl+Esc / Ctrl+Shift+Esc
                || WIN_HELD.load(Ordering::Relaxed);
            if intercept {
                emit(json!({ "event": if is_up { "key_up" } else { "key_down" }, "vk": vk, "scan": scan, "extended": extended }));
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam)
    }

    fn emit(v: Value) {
        if let Some(lock) = CALLBACK.get() {
            if let Ok(g) = lock.lock() {
                if let Some(cb) = g.as_ref() {
                    cb(v);
                }
            }
        }
    }

    pub struct TeacherSystemKeyHook {
        tid: u32,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl TeacherSystemKeyHook {
        pub fn new(cb: impl Fn(Value) + Send + Sync + 'static) -> Self {
            *CALLBACK.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(Box::new(cb));
            Self { tid: 0, thread: None }
        }

        pub fn set_active(&mut self, enabled: bool, target_hwnd: isize) {
            if enabled && target_hwnd != 0 {
                TARGET_HWND.store(target_hwnd, Ordering::SeqCst);
                if self.thread.is_some() {
                    HOOK_ACTIVE.store(true, Ordering::SeqCst);
                    return;
                }
                HOOK_ACTIVE.store(true, Ordering::SeqCst);
                WIN_HELD.store(false, Ordering::SeqCst);
                let (tx, rx) = mpsc::channel();
                if let Ok(h) = thread::Builder::new()
                    .name("TeacherSystemKeyHook".to_string())
                    .spawn(move || unsafe {
                        let tid = GetCurrentThreadId();
                        let mut msg: MSG = std::mem::zeroed();
                        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
                        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_cb), std::ptr::null_mut(), 0);
                        let _ = tx.send(tid);
                        while HOOK_ACTIVE.load(Ordering::SeqCst)
                            && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
                        {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        WIN_HELD.store(false, Ordering::SeqCst);
                        if !hook.is_null() {
                            UnhookWindowsHookEx(hook);
                        }
                    })
                {
                    self.tid = rx.recv_timeout(std::time::Duration::from_millis(1000)).unwrap_or(0);
                    self.thread = Some(h);
                }
            } else {
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                TARGET_HWND.store(0, Ordering::SeqCst);
                WIN_HELD.store(false, Ordering::SeqCst);
                if self.tid != 0 {
                    unsafe {
                        let _ = PostThreadMessageW(self.tid, WM_QUIT, 0, 0);
                    }
                    self.tid = 0;
                }
                if let Some(h) = self.thread.take() {
                    let _ = h.join();
                }
            }
        }
    }

    impl Drop for TeacherSystemKeyHook {
        fn drop(&mut self) {
            self.set_active(false, 0);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub struct TeacherSystemKeyHook;
    impl TeacherSystemKeyHook {
        pub fn new(_cb: impl Fn(Value) + Send + Sync + 'static) -> Self { Self }
        pub fn set_active(&mut self, _e: bool, _h: isize) {}
    }
}

pub use imp::TeacherSystemKeyHook;
