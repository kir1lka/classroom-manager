//! Native Win32 system tray icon (dynamic colored status orb) & HWND-bound global hotkey.

pub fn parse_hotkey_string(hotkey_str: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let mut mods = MOD_NOREPEAT;
    let mut vk = 0u32;

    for raw in hotkey_str.split('+') {
        let part = raw.trim().to_uppercase();
        if part.is_empty() {
            continue;
        }
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "META" => mods |= MOD_WIN,
            "F1" => vk = 0x70,
            "F2" => vk = 0x71,
            "F3" => vk = 0x72,
            "F4" => vk = 0x73,
            "F5" => vk = 0x74,
            "F6" => vk = 0x75,
            "F7" => vk = 0x76,
            "F8" => vk = 0x77,
            "F9" => vk = 0x78,
            "F10" => vk = 0x79,
            "F11" => vk = 0x7A,
            "F12" => vk = 0x7B,
            "HOME" => vk = 0x24,
            "END" => vk = 0x23,
            "INSERT" => vk = 0x2D,
            "DELETE" => vk = 0x2E,
            "SPACE" => vk = 0x20,
            s if s.len() == 1 => {
                let ch = s.as_bytes()[0];
                if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
                    vk = ch as u32;
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if vk == 0 { None } else { Some((mods, vk)) }
}

#[cfg(windows)]
mod imp {
    use super::parse_hotkey_string;
    use cm_core::version::APP_VERSION;
    use std::mem::size_of;
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, GetCursorPos, RegisterClassW,
        SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_GRAYED, MF_SEPARATOR,
        MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
        WM_HOTKEY, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    const WM_TRAYICON: u32 = WM_USER + 42;
    const ID_TRAY: u32 = 1001;
    const ID_HOTKEY: i32 = 77;
    const CMD_SETTINGS: usize = 2001;
    const CMD_EXIT: usize = 2002;

    #[derive(Clone, Copy)]
    pub enum TrayCallbackEvent {
        OpenSettings,
        RequestExit,
    }

    struct SharedTrayState {
        status_label: String,
        cb: Box<dyn Fn(TrayCallbackEvent) + Send + Sync>,
    }

    static TRAY_STATE: OnceLock<Mutex<Option<SharedTrayState>>> = OnceLock::new();

    fn tray_state() -> &'static Mutex<Option<SharedTrayState>> {
        TRAY_STATE.get_or_init(|| Mutex::new(None))
    }

    fn make_orb_icon(r: u8, g: u8, b: u8) -> HICON {
        const SZ: i32 = 32;
        let mut pixels = vec![0u8; (SZ * SZ * 4) as usize];
        let c = SZ as f32 * 0.5;
        for y in 0..SZ {
            for x in 0..SZ {
                let dx = x as f32 + 0.5 - c;
                let dy = y as f32 + 0.5 - c;
                let dist = dx.hypot(dy);
                let idx = ((y * SZ + x) * 4) as usize;
                if dist <= 13.5 {
                    let a = (13.5 - dist).clamp(0.0, 1.0);
                    // Subtle top-left glass specular highlight
                    let hi = (1.0 - ((dx + 3.5).hypot(dy + 4.0) / 11.0)).clamp(0.0, 1.0) * 0.55;
                    let rim = if dist > 10.5 { 0.78 } else { 1.0 };
                    let pr = (((r as f32 * rim) * (1.0 - hi) + 255.0 * hi).clamp(0.0, 255.0)) as u8;
                    let pg = (((g as f32 * rim) * (1.0 - hi) + 255.0 * hi).clamp(0.0, 255.0)) as u8;
                    let pb = (((b as f32 * rim) * (1.0 - hi) + 255.0 * hi).clamp(0.0, 255.0)) as u8;
                    pixels[idx] = (pb as f32 * a) as u8;
                    pixels[idx + 1] = (pg as f32 * a) as u8;
                    pixels[idx + 2] = (pr as f32 * a) as u8;
                    pixels[idx + 3] = (255.0 * a) as u8;
                }
            }
        }
        unsafe {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SZ,
                    biHeight: -SZ,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed(); 1],
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let hbm_color = CreateDIBSection(
                std::ptr::null_mut(),
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if hbm_color.is_null() || bits.is_null() {
                return std::ptr::null_mut();
            }
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
            let mask_bytes = vec![0u8; ((SZ / 8) * SZ) as usize];
            let hbm_mask = CreateBitmap(SZ, SZ, 1, 1, mask_bytes.as_ptr() as *const _);
            let ii = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            let icon = CreateIconIndirect(&ii);
            DeleteObject(hbm_color);
            DeleteObject(hbm_mask);
            icon
        }
    }

    fn show_context_menu(hwnd: HWND) {
        let status = tray_state()
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.status_label.clone()))
            .unwrap_or_else(|| format!("v{APP_VERSION} • Запуск..."));

        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let w_status: Vec<u16> = status.encode_utf16().chain(Some(0)).collect();
            let w_settings: Vec<u16> = "Настройки (по паролю)...\0".encode_utf16().collect();
            let w_exit: Vec<u16> = "Выход (по паролю)...\0".encode_utf16().collect();

            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w_status.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, CMD_SETTINGS, w_settings.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_EXIT, w_exit.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);

            if cmd as usize == CMD_SETTINGS || cmd as usize == CMD_EXIT {
                let ev = if cmd as usize == CMD_SETTINGS {
                    TrayCallbackEvent::OpenSettings
                } else {
                    TrayCallbackEvent::RequestExit
                };
                if let Ok(g) = tray_state().lock() {
                    if let Some(st) = g.as_ref() {
                        (st.cb)(ev);
                    }
                }
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_HOTKEY => {
                if wparam as i32 == ID_HOTKEY {
                    if let Ok(g) = tray_state().lock() {
                        if let Some(st) = g.as_ref() {
                            (st.cb)(TrayCallbackEvent::OpenSettings);
                        }
                    }
                }
                0
            }
            WM_TRAYICON => {
                let sub = (lparam & 0xFFFF) as u32;
                if sub == WM_RBUTTONUP {
                    show_context_menu(hwnd);
                } else if sub == WM_LBUTTONDBLCLK {
                    if let Ok(g) = tray_state().lock() {
                        if let Some(st) = g.as_ref() {
                            (st.cb)(TrayCallbackEvent::OpenSettings);
                        }
                    }
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub struct TrayController {
        hwnd: HWND,
        hicon: HICON,
        hotkey_registered: bool,
    }

    unsafe impl Send for TrayController {}

    impl TrayController {
        pub fn new(
            hotkey_str: &str,
            cb: impl Fn(TrayCallbackEvent) + Send + Sync + 'static,
        ) -> Self {
            *tray_state().lock().unwrap() = Some(SharedTrayState {
                status_label: format!("v{APP_VERSION} • Поиск учителя..."),
                cb: Box::new(cb),
            });

            let class_name: Vec<u16> = "ClassroomStudentTrayHost\0".encode_utf16().collect();
            let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            unsafe {
                RegisterClassW(&wc);
            }
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                )
            };

            let hicon = make_orb_icon(255, 159, 10);
            let mut me = Self {
                hwnd,
                hicon,
                hotkey_registered: false,
            };
            me.add_tray_icon(&format!("Classroom Student v{APP_VERSION} — запуск..."));
            me.register_hotkey(hotkey_str);
            me
        }

        fn fill_tip(buf: &mut [u16; 128], text: &str) {
            let wide: Vec<u16> = text.encode_utf16().take(127).collect();
            for (i, ch) in wide.iter().enumerate() {
                buf[i] = *ch;
            }
            buf[wide.len()] = 0;
        }

        fn add_tray_icon(&self, tooltip: &str) {
            if self.hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = ID_TRAY;
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = self.hicon;
            Self::fill_tip(&mut nid.szTip, tooltip);
            unsafe {
                Shell_NotifyIconW(NIM_ADD, &nid);
            }
        }

        pub fn update_state(&mut self, state: &str, detail: &str, classroom_id: &str) {
            let (r, g, b) = match state {
                "CONNECTED" => (48, 209, 88),
                "AUTHENTICATING" => (10, 132, 255),
                "AUTH_ERROR" | "UNCONFIGURED" => (255, 69, 58),
                "STOPPED" => (100, 116, 139),
                _ => (255, 159, 10),
            };
            let new_icon = make_orb_icon(r, g, b);
            if !new_icon.is_null() {
                let old = self.hicon;
                self.hicon = new_icon;
                if !old.is_null() {
                    unsafe {
                        DestroyIcon(old);
                    }
                }
            }
            let label = format!("v{APP_VERSION} • {} ({classroom_id})", if detail.is_empty() { state } else { detail });
            if let Ok(mut st) = tray_state().lock() {
                if let Some(s) = st.as_mut() {
                    s.status_label = label.clone();
                }
            }
            if !self.hwnd.is_null() {
                let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = ID_TRAY;
                nid.uFlags = NIF_ICON | NIF_TIP;
                nid.hIcon = self.hicon;
                Self::fill_tip(&mut nid.szTip, &format!("Classroom Student — {label}"));
                unsafe {
                    Shell_NotifyIconW(NIM_MODIFY, &nid);
                }
            }
        }

        pub fn register_hotkey(&mut self, hotkey_str: &str) -> bool {
            if self.hwnd.is_null() {
                return false;
            }
            if self.hotkey_registered {
                unsafe {
                    UnregisterHotKey(self.hwnd, ID_HOTKEY);
                }
                self.hotkey_registered = false;
            }
            let Some((mods, vk)) = parse_hotkey_string(hotkey_str) else {
                return false;
            };
            let ok = unsafe { RegisterHotKey(self.hwnd, ID_HOTKEY, mods, vk) != 0 };
            self.hotkey_registered = ok;
            ok
        }
    }

    impl Drop for TrayController {
        fn drop(&mut self) {
            if !self.hwnd.is_null() {
                if self.hotkey_registered {
                    unsafe {
                        UnregisterHotKey(self.hwnd, ID_HOTKEY);
                    }
                }
                let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = ID_TRAY;
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                    DestroyWindow(self.hwnd);
                }
            }
            if !self.hicon.is_null() {
                unsafe {
                    DestroyIcon(self.hicon);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    #[derive(Clone, Copy)]
    pub enum TrayCallbackEvent { OpenSettings, RequestExit }
    pub struct TrayController;
    impl TrayController {
        pub fn new(_hk: &str, _cb: impl Fn(TrayCallbackEvent) + Send + Sync + 'static) -> Self { Self }
        pub fn update_state(&mut self, _s: &str, _d: &str, _r: &str) {}
        pub fn register_hotkey(&mut self, _hk: &str) -> bool { false }
    }
}

pub use imp::{TrayCallbackEvent, TrayController};
