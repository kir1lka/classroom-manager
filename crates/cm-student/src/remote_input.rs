//! Native Win32 remote input injection (`SendInput`), cursor restoration for Pointer mode,
//! stuck-key release guard, and physical input blocker (`WH_MOUSE_LL` + `WH_KEYBOARD_LL`).

use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const TEACHER_INPUT_MAGIC: usize = 0x434C_524D; // 'CLRM'

static INPUT_BLOCKED: AtomicBool = AtomicBool::new(false);
static PRESSED_VKS: OnceLock<Mutex<HashSet<u16>>> = OnceLock::new();
static SAVED_CURSOR: OnceLock<Mutex<Option<(i32, i32)>>> = OnceLock::new();

fn pressed_set() -> &'static Mutex<HashSet<u16>> {
    PRESSED_VKS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn saved_cursor() -> &'static Mutex<Option<(i32, i32)>> {
    SAVED_CURSOR.get_or_init(|| Mutex::new(None))
}

pub fn is_local_input_blocked() -> bool {
    INPUT_BLOCKED.load(Ordering::SeqCst)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use cm_core::capture::get_monitor_rect;
    use std::mem::size_of;
    use std::sync::mpsc;
    use std::thread;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE,
        KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC,
        MOUSEINPUT, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetCursorPos, GetMessageW,
        GetSystemMetrics, PeekMessageW, PostThreadMessageW, SetCursorPos, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED,
        MSG, MSLLHOOKSTRUCT, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYUP, WM_QUIT, WM_SYSKEYUP,
    };

    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;
    const VK_M: u32 = 0x4D;

    fn is_extended_vk(vk: u16) -> bool {
        matches!(
            vk,
            0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5
        )
    }

    fn vk_to_scan(vk: u16, provided: u16) -> u16 {
        if provided > 0 {
            return provided & 0xFF;
        }
        unsafe { (MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) & 0xFF) as u16 }
    }

    fn send_inputs(inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        unsafe {
            SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        }
    }

    fn norm_to_virtual_desktop(nx: f64, ny: f64, monitor_index: i32) -> (i32, i32) {
        let cx = nx.clamp(0.0, 1.0);
        let cy = ny.clamp(0.0, 1.0);
        let (ml, mt, mw, mh) = get_monitor_rect(monitor_index);
        let abs_x = (ml as f64) + cx * ((mw - 1).max(1) as f64);
        let abs_y = (mt as f64) + cy * ((mh - 1).max(1) as f64);

        unsafe {
            let vl = GetSystemMetrics(SM_XVIRTUALSCREEN) as f64;
            let vt = GetSystemMetrics(SM_YVIRTUALSCREEN) as f64;
            let vw = (GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) - 1).max(1) as f64;
            let vh = (GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) - 1).max(1) as f64;
            let vx = (((abs_x - vl) * 65535.0) / vw).round().clamp(0.0, 65535.0) as i32;
            let vy = (((abs_y - vt) * 65535.0) / vh).round().clamp(0.0, 65535.0) as i32;
            (vx, vy)
        }
    }

    fn get_cursor_pos() -> Option<(i32, i32)> {
        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }

    fn set_cursor_pos(x: i32, y: i32) {
        unsafe {
            let _ = SetCursorPos(x, y);
        }
    }

    struct BlockerState {
        tid: u32,
        handle: Option<thread::JoinHandle<()>>,
    }

    static BLOCKER: OnceLock<Mutex<Option<BlockerState>>> = OnceLock::new();

    unsafe extern "system" fn mouse_hook_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 && INPUT_BLOCKED.load(Ordering::Relaxed) {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            if (info.flags & LLMHF_INJECTED) != 0 || info.dwExtraInfo == TEACHER_INPUT_MAGIC {
                return CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam);
            }
            return 1; // Block physical student mouse
        }
        CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam)
    }

    unsafe extern "system" fn kbd_hook_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 && INPUT_BLOCKED.load(Ordering::Relaxed) {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            if (info.flags & LLKHF_INJECTED) != 0 || info.dwExtraInfo == TEACHER_INPUT_MAGIC {
                return CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam);
            }
            // Never trap key releases so modifiers never stick
            if wparam as u32 == WM_KEYUP || wparam as u32 == WM_SYSKEYUP {
                return CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam);
            }
            // Always pass emergency admin hotkey Ctrl+Alt+Shift+M
            let vk = info.vkCode;
            if vk == VK_CONTROL as u32 || vk == VK_MENU as u32 || vk == VK_SHIFT as u32 || vk == VK_M {
                let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                let alt = (GetAsyncKeyState(VK_MENU) as u16 & 0x8000) != 0;
                let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
                if vk != VK_M || (ctrl && alt && shift) {
                    return CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam);
                }
            }
            return 1; // Block Win, Alt+Tab, Alt+F4, Ctrl+Esc, and regular typing
        }
        CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam)
    }

    pub fn set_local_input_blocked(enabled: bool) -> bool {
        let slot_lock = BLOCKER.get_or_init(|| Mutex::new(None));
        let mut slot = slot_lock.lock().unwrap_or_else(|e| e.into_inner());
        if enabled {
            if slot.is_some() {
                INPUT_BLOCKED.store(true, Ordering::SeqCst);
                return true;
            }
            INPUT_BLOCKED.store(true, Ordering::SeqCst);
            let (tx, rx) = mpsc::channel();
            let handle = thread::Builder::new()
                .name("LocalInputBlocker".to_string())
                .spawn(move || unsafe {
                    let tid = GetCurrentThreadId();
                    let mut msg: MSG = std::mem::zeroed();
                    PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
                    let hm = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), std::ptr::null_mut(), 0);
                    let hk = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_hook_proc), std::ptr::null_mut(), 0);
                    let _ = tx.send(tid);
                    while INPUT_BLOCKED.load(Ordering::SeqCst)
                        && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
                    {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    if !hm.is_null() {
                        UnhookWindowsHookEx(hm);
                    }
                    if !hk.is_null() {
                        UnhookWindowsHookEx(hk);
                    }
                })
                .ok();
            if let Some(h) = handle {
                let tid = rx.recv_timeout(std::time::Duration::from_millis(1200)).unwrap_or(0);
                *slot = Some(BlockerState {
                    tid,
                    handle: Some(h),
                });
            }
            true
        } else {
            INPUT_BLOCKED.store(false, Ordering::SeqCst);
            if let Some(mut st) = slot.take() {
                if st.tid != 0 {
                    unsafe {
                        let _ = PostThreadMessageW(st.tid, WM_QUIT, 0, 0);
                    }
                }
                if let Some(h) = st.handle.take() {
                    let _ = h.join();
                }
            }
            false
        }
    }

    pub fn release_all_pressed_keys() {
        let vks: Vec<u16> = {
            let mut g = pressed_set().lock().unwrap_or_else(|e| e.into_inner());
            let v: Vec<u16> = g.iter().copied().collect();
            g.clear();
            v
        };
        if vks.is_empty() {
            return;
        }
        let inputs: Vec<INPUT> = vks
            .into_iter()
            .map(|vk| {
                let mut flags = KEYEVENTF_KEYUP;
                if is_extended_vk(vk) {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: vk_to_scan(vk, 0),
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: TEACHER_INPUT_MAGIC,
                        },
                    },
                }
            })
            .collect();
        send_inputs(&inputs);
    }

    pub fn handle_remote_input(payload: &Value) {
        let ev = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
        let mon = payload.get("monitor").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
        let abs_flags = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;

        match ev {
            "input_block" => {
                let en = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                set_local_input_blocked(en);
            }
            "release_keys" => {
                release_all_pressed_keys();
            }
            "mouse_move" => {
                let x = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let (dx, dy) = norm_to_virtual_desktop(x, y, mon);
                send_inputs(&[INPUT {
                    r#type: INPUT_MOUSE,
                    Anonymous: INPUT_0 {
                        mi: MOUSEINPUT {
                            dx,
                            dy,
                            mouseData: 0,
                            dwFlags: MOUSEEVENTF_MOVE | abs_flags,
                            time: 0,
                            dwExtraInfo: TEACHER_INPUT_MAGIC,
                        },
                    },
                }]);
            }
            "mouse_down" | "mouse_up" => {
                let x = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let y = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let btn = payload.get("button").and_then(|v| v.as_str()).unwrap_or("left");
                let down = ev == "mouse_down";
                let restore = payload
                    .get("restore_cursor")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let btn_flag = match (btn, down) {
                    ("left", true) => MOUSEEVENTF_LEFTDOWN,
                    ("left", false) => MOUSEEVENTF_LEFTUP,
                    ("right", true) => MOUSEEVENTF_RIGHTDOWN,
                    ("right", false) => MOUSEEVENTF_RIGHTUP,
                    ("middle", true) => MOUSEEVENTF_MIDDLEDOWN,
                    ("middle", false) => MOUSEEVENTF_MIDDLEUP,
                    _ => return,
                };
                if down && restore {
                    let mut g = saved_cursor().lock().unwrap_or_else(|e| e.into_inner());
                    if g.is_none() {
                        *g = get_cursor_pos();
                    }
                }
                let (dx, dy) = norm_to_virtual_desktop(x, y, mon);
                send_inputs(&[
                    INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx,
                                dy,
                                mouseData: 0,
                                dwFlags: MOUSEEVENTF_MOVE | abs_flags,
                                time: 0,
                                dwExtraInfo: TEACHER_INPUT_MAGIC,
                            },
                        },
                    },
                    INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx,
                                dy,
                                mouseData: 0,
                                dwFlags: btn_flag | abs_flags,
                                time: 0,
                                dwExtraInfo: TEACHER_INPUT_MAGIC,
                            },
                        },
                    },
                ]);
                if !down && restore {
                    let pos = {
                        let mut g = saved_cursor().lock().unwrap_or_else(|e| e.into_inner());
                        g.take()
                    };
                    if let Some((sx, sy)) = pos {
                        set_cursor_pos(sx, sy);
                    }
                }
            }
            "mouse_wheel" => {
                let delta = payload.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let restore = payload
                    .get("restore_cursor")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if restore && payload.get("x").is_some() && payload.get("y").is_some() {
                    let prev = get_cursor_pos();
                    let x = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let (dx, dy) = norm_to_virtual_desktop(x, y, mon);
                    send_inputs(&[
                        INPUT {
                            r#type: INPUT_MOUSE,
                            Anonymous: INPUT_0 {
                                mi: MOUSEINPUT {
                                    dx,
                                    dy,
                                    mouseData: 0,
                                    dwFlags: MOUSEEVENTF_MOVE | abs_flags,
                                    time: 0,
                                    dwExtraInfo: TEACHER_INPUT_MAGIC,
                                },
                            },
                        },
                        INPUT {
                            r#type: INPUT_MOUSE,
                            Anonymous: INPUT_0 {
                                mi: MOUSEINPUT {
                                    dx: 0,
                                    dy: 0,
                                    mouseData: delta as u32,
                                    dwFlags: MOUSEEVENTF_WHEEL,
                                    time: 0,
                                    dwExtraInfo: TEACHER_INPUT_MAGIC,
                                },
                            },
                        },
                    ]);
                    if let Some((sx, sy)) = prev {
                        set_cursor_pos(sx, sy);
                    }
                } else {
                    send_inputs(&[INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx: 0,
                                dy: 0,
                                mouseData: delta as u32,
                                dwFlags: MOUSEEVENTF_WHEEL,
                                time: 0,
                                dwExtraInfo: TEACHER_INPUT_MAGIC,
                            },
                        },
                    }]);
                }
            }
            "key_down" | "key_up" => {
                let vk = payload.get("vk").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                if vk == 0 || vk > 0xFE {
                    return;
                }
                let is_up = ev == "key_up";
                let ext = payload.get("extended").and_then(|v| v.as_bool()).unwrap_or(false)
                    || is_extended_vk(vk);
                let provided_scan = payload.get("scan").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                let mut flags = 0u32;
                if is_up {
                    flags |= KEYEVENTF_KEYUP;
                }
                if ext {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                {
                    let mut g = pressed_set().lock().unwrap_or_else(|e| e.into_inner());
                    if is_up {
                        g.remove(&vk);
                    } else {
                        g.insert(vk);
                    }
                }
                send_inputs(&[INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: vk_to_scan(vk, provided_scan),
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: TEACHER_INPUT_MAGIC,
                        },
                    },
                }]);
            }
            "key_text" => {
                let text = payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
                let mut events = Vec::new();
                for unit in text.encode_utf16() {
                    events.push(INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: 0,
                                wScan: unit,
                                dwFlags: KEYEVENTF_UNICODE,
                                time: 0,
                                dwExtraInfo: TEACHER_INPUT_MAGIC,
                            },
                        },
                    });
                    events.push(INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: 0,
                                wScan: unit,
                                dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                                time: 0,
                                dwExtraInfo: TEACHER_INPUT_MAGIC,
                            },
                        },
                    });
                }
                send_inputs(&events);
            }
            _ => {}
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn set_local_input_blocked(enabled: bool) -> bool {
        INPUT_BLOCKED.store(enabled, Ordering::SeqCst);
        enabled
    }
    pub fn release_all_pressed_keys() {
        pressed_set().lock().unwrap().clear();
    }
    pub fn handle_remote_input(payload: &Value) {
        if payload.get("event").and_then(|v| v.as_str()) == Some("input_block") {
            let en = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            set_local_input_blocked(en);
        }
    }
}

pub use imp::{handle_remote_input, release_all_pressed_keys, set_local_input_blocked};
