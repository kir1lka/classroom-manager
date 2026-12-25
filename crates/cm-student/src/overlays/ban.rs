//! Multi-monitor ironclad ban overlay (pure black per physical monitor, animated breathing glow,
//! adaptive multi-line title & pill subtitle that NEVER clip long text).

#[cfg(windows)]
mod imp {
    use crate::overlays::rgba::{draw_text_centered, measure_text_size, present_layered, Canvas, Rgba};
    use crate::remote_input::set_local_input_blocked;
    use cm_core::capture::list_monitors;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
        HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOW, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    pub struct ScreenLockOverlay {
        windows: Vec<HWND>,
        locked: bool,
        last_pulse: Instant,
        title: String,
        message: String,
        color: Rgba,
    }

    unsafe impl Send for ScreenLockOverlay {}

    impl ScreenLockOverlay {
        pub fn new() -> Self {
            Self {
                windows: Vec::new(),
                locked: false,
                last_pulse: Instant::now(),
                title: "ЗАБАНЕН".to_string(),
                message: "срок бана: 1000 лет".to_string(),
                color: Rgba::from_hex("#FF453A", 255),
            }
        }

        pub fn lock(&mut self, title: &str, message: &str, color_hex: &str) {
            self.clear_windows();
            self.locked = true;
            let clean_t = title.trim();
            self.title = if clean_t.is_empty() { "ЗАБАНЕН".to_string() } else { clean_t.to_string() };
            let mut clean_m = message.trim().to_string();
            if clean_m.starts_with('(') && clean_m.ends_with(')') && clean_m.len() > 2 {
                clean_m = clean_m[1..clean_m.len() - 1].trim().to_string();
            }
            if clean_m.is_empty() {
                clean_m = "срок бана: 1000 лет".to_string();
            }
            self.message = clean_m;
            self.color = Rgba::from_hex(color_hex, 255);
            self.last_pulse = Instant::now();

            // Engage ironclad physical mouse & keyboard blocker (blocks Win, Alt+Tab, Alt+F4, Ctrl+Esc)
            set_local_input_blocked(true);

            let class_name: Vec<u16> = "ClassroomBanOverlay\0".encode_utf16().collect();
            let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(DefWindowProcW),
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

            for mon in list_monitors() {
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                        class_name.as_ptr(),
                        class_name.as_ptr(),
                        WS_POPUP,
                        mon.left,
                        mon.top,
                        mon.width,
                        mon.height,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        hinst,
                        std::ptr::null(),
                    )
                };
                if !hwnd.is_null() {
                    self.render_monitor(hwnd, mon.left, mon.top, mon.width, mon.height);
                    unsafe {
                        ShowWindow(hwnd, SW_SHOW);
                        SetWindowPos(hwnd, HWND_TOPMOST, mon.left, mon.top, mon.width, mon.height, 0);
                    }
                    self.windows.push(hwnd);
                }
            }
        }

        pub fn unlock(&mut self) {
            self.locked = false;
            self.clear_windows();
            set_local_input_blocked(false);
        }

        pub fn tick(&mut self) {
            if !self.locked {
                return;
            }
            if self.last_pulse.elapsed().as_millis() >= 480 {
                self.last_pulse = Instant::now();
                for &hwnd in &self.windows {
                    unsafe {
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                }
            }
        }

        fn clear_windows(&mut self) {
            for hwnd in self.windows.drain(..) {
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
        }

        fn render_monitor(&self, hwnd: HWND, ml: i32, mt: i32, mw: i32, mh: i32) {
            let mut c = Canvas::new(mw as usize, mh as usize);
            c.clear(Rgba::new(0, 0, 0, 255));

            let cx = mw as f32 * 0.5;
            let cy = mh as f32 * 0.41;
            let base = self.color;
            let light = base.lighter(1.22);

            // 1. Ambient radial glow
            let glow_r = (mw.min(mh) as f32 * 0.16).clamp(95.0, 170.0);
            c.draw_radial_glow(cx, cy, glow_r * 1.45, base.with_alpha(68));

            // 2. Glass circular ring
            let ring_r = glow_r * 0.68;
            c.draw_circle_filled(cx, cy, ring_r, base.with_alpha(28));
            c.draw_circle_stroke(cx, cy, ring_r, 2.2, light.with_alpha(130));

            // 3. Bold rounded X cross with soft bloom
            let arm = ring_r * 0.46;
            c.draw_line(cx - arm, cy - arm, cx + arm, cy + arm, ring_r * 0.28, base.with_alpha(72));
            c.draw_line(cx + arm, cy - arm, cx - arm, cy + arm, ring_r * 0.28, base.with_alpha(72));
            c.draw_line(cx - arm, cy - arm, cx + arm, cy + arm, ring_r * 0.18, base);
            c.draw_line(cx + arm, cy - arm, cx - arm, cy + arm, ring_r * 0.18, base);

            // 4. Adaptive bold title (never overflows screen edges!)
            let title_chars = self.title.chars().count();
            let title_px = if title_chars > 44 {
                36
            } else if title_chars > 22 {
                48
            } else {
                64
            };
            let title_max_w = ((mw as f32 * 0.86) as i32).max(420);
            let title_y = (cy + ring_r + 36.0) as i32;
            let title_h = if title_chars > 26 { title_px * 3 } else { (title_px as f32 * 1.45) as i32 };
            draw_text_centered(
                &mut c,
                &self.title,
                (mw - title_max_w) / 2,
                title_y,
                title_max_w,
                title_h,
                title_px,
                true,
                Rgba::new(248, 250, 252, 255),
            );

            // 5. Auto-sized subtitle pill (never clips long text!)
            let msg_px = if self.message.chars().count() > 110 { 18 } else { 22 };
            let (tw, th) = measure_text_size(&self.message, msg_px, false);
            let max_pill_w = ((mw as f32 * 0.78) as i32).clamp(380, 1080);
            let pad_x = 32;
            let pad_y = 14;
            let lines_est = ((tw as f32) / ((max_pill_w - pad_x * 2).max(160) as f32)).ceil().max(1.0) as i32;
            let pill_w = if lines_est == 1 {
                (tw + pad_x * 2 + 12).min(max_pill_w).max(200)
            } else {
                max_pill_w
            };
            let pill_h = (th * lines_est + pad_y * 2 + (lines_est - 1) * 6).max(th + pad_y * 2);
            let pill_x = (mw - pill_w) / 2;
            let pill_y = title_y + title_h + 14;

            c.draw_rounded_rect(
                pill_x as f32,
                pill_y as f32,
                pill_w as f32,
                pill_h as f32,
                20.0,
                Some(base.with_alpha(36)),
                Some((light.with_alpha(120), 1.8)),
            );
            draw_text_centered(
                &mut c,
                &self.message,
                pill_x + pad_x / 2,
                pill_y + 2,
                pill_w - pad_x,
                pill_h - 4,
                msg_px,
                false,
                light,
            );

            present_layered(hwnd, ml, mt, &c);
        }
    }

    impl Drop for ScreenLockOverlay {
        fn drop(&mut self) {
            self.unlock();
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct ScreenLockOverlay;
    impl ScreenLockOverlay {
        pub fn new() -> Self { Self }
        pub fn lock(&mut self, _t: &str, _m: &str, _c: &str) {}
        pub fn unlock(&mut self) {}
        pub fn tick(&mut self) {}
    }
}

pub use imp::ScreenLockOverlay;
