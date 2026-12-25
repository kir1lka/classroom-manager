//! Native Win32 `UpdateLayeredWindow` Teacher Pointer overlay.
//! Zero drift across multiple monitors and mixed DPI; never steals focus or blocks student mouse.

use serde_json::Value;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::overlays::rgba::{draw_text_centered, measure_text_size, present_layered, Canvas, Rgba};
    use cm_core::capture::get_monitor_rect;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
        HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const HOTSPOT_X: i32 = 44;
    const HOTSPOT_Y: i32 = 38;
    const CANVAS_W: usize = 270;
    const CANVAS_H: usize = 136;

    pub struct TeacherPointerOverlay {
        hwnd: HWND,
        visible: bool,
        last_abs_x: i32,
        last_abs_y: i32,
        color: Rgba,
        label: String,
        ripple_start: Option<Instant>,
    }

    unsafe impl Send for TeacherPointerOverlay {}

    impl TeacherPointerOverlay {
        pub fn new() -> Self {
            let class_name: Vec<u16> = "ClassroomTeacherPointer\0".encode_utf16().collect();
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
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    CANVAS_W as i32,
                    CANVAS_H as i32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                )
            };
            Self {
                hwnd,
                visible: false,
                last_abs_x: 0,
                last_abs_y: 0,
                color: Rgba::from_hex("#FF2E93", 255),
                label: "Препод".to_string(),
                ripple_start: None,
            }
        }

        pub fn handle_event(&mut self, payload: &Value) {
            let ev = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
            if ev == "pointer_hide" {
                self.hide();
                return;
            }
            if let Some(hex) = payload.get("color").and_then(|v| v.as_str()) {
                self.color = Rgba::from_hex(hex, 255);
            }
            if let Some(lbl) = payload.get("label").and_then(|v| v.as_str()) {
                self.label = lbl.trim().chars().take(28).collect();
            }
            let nx = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.0, 1.0);
            let ny = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.0, 1.0);
            let mon = payload.get("monitor").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            let (ml, mt, mw, mh) = get_monitor_rect(mon);
            let abs_x = ml + (nx * ((mw - 1).max(1) as f64)).round() as i32;
            let abs_y = mt + (ny * ((mh - 1).max(1) as f64)).round() as i32;
            self.last_abs_x = abs_x;
            self.last_abs_y = abs_y;

            if ev == "pointer_click" {
                self.ripple_start = Some(Instant::now());
            }
            if !self.visible {
                self.visible = true;
                unsafe {
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
            }
            self.render();
        }

        pub fn tick(&mut self) -> bool {
            if !self.visible {
                return false;
            }
            if let Some(start) = self.ripple_start {
                if start.elapsed().as_secs_f32() >= 0.42 {
                    self.ripple_start = None;
                }
                self.render();
                return true;
            }
            false
        }

        pub fn hide(&mut self) {
            self.visible = false;
            self.ripple_start = None;
            if !self.hwnd.is_null() {
                unsafe {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
            }
        }

        fn render(&self) {
            if self.hwnd.is_null() {
                return;
            }
            let mut c = Canvas::new(CANVAS_W, CANVAS_H);
            let ox = HOTSPOT_X as f32;
            let oy = HOTSPOT_Y as f32;
            let base = self.color;
            let light = base.lighter(1.28);
            let dark = base.darker(0.76);

            // Animated click ripple ring around tip
            if let Some(start) = self.ripple_start {
                let p = (start.elapsed().as_secs_f32() / 0.42).clamp(0.0, 1.0);
                if p < 1.0 {
                    let r = 6.0 + p * 26.0;
                    let a = ((1.0 - p) * 225.0).round() as u8;
                    c.draw_circle_filled(ox, oy, r, light.with_alpha((a as f32 * 0.22) as u8));
                    c.draw_circle_stroke(ox, oy, r, 3.0, base.with_alpha(a));
                }
            }

            // Sharp arrow ~1.5x standard Windows cursor
            let arrow = [
                (ox, oy),
                (ox, oy + 34.0),
                (ox + 8.5, oy + 26.5),
                (ox + 14.2, oy + 38.0),
                (ox + 19.6, oy + 35.3),
                (ox + 14.0, oy + 23.8),
                (ox + 24.5, oy + 23.5),
            ];
            let shadow: Vec<(f32, f32)> = arrow.iter().map(|(x, y)| (x + 1.8, y + 2.4)).collect();
            c.draw_polygon_gradient(&shadow, dark.with_alpha(115), dark.with_alpha(90));
            c.draw_polygon_outline(&arrow, 4.4, Rgba::new(255, 255, 255, 255));
            c.draw_polygon_gradient(&arrow, light, base);

            // Pill badge directly under the arrow with text in cursor color
            if !self.label.is_empty() {
                let (tw, th) = measure_text_size(&self.label, 14, true);
                let pad_x = 11;
                let pad_y = 4;
                let pill_w = (tw + pad_x * 2).clamp(44, CANVAS_W as i32 - (HOTSPOT_X + 12));
                let pill_h = (th + pad_y * 2).max(22);
                let px = HOTSPOT_X + 4;
                let py = HOTSPOT_Y + 42;
                c.draw_rounded_rect(
                    px as f32,
                    py as f32,
                    pill_w as f32,
                    pill_h as f32,
                    pill_h as f32 * 0.5,
                    Some(Rgba::new(9, 13, 24, 224)),
                    Some((base.with_alpha(235), 1.8)),
                );
                let txt_col = if base.is_light() { base } else { light };
                draw_text_centered(&mut c, &self.label, px, py, pill_w, pill_h, 14, true, txt_col);
            }

            present_layered(
                self.hwnd,
                self.last_abs_x - HOTSPOT_X,
                self.last_abs_y - HOTSPOT_Y,
                &c,
            );
            unsafe {
                SetWindowPos(
                    self.hwnd,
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

    impl Drop for TeacherPointerOverlay {
        fn drop(&mut self) {
            if !self.hwnd.is_null() {
                unsafe {
                    DestroyWindow(self.hwnd);
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub struct TeacherPointerOverlay;
    impl TeacherPointerOverlay {
        pub fn new() -> Self { Self }
        pub fn handle_event(&mut self, _p: &Value) {}
        pub fn tick(&mut self) -> bool { false }
        pub fn hide(&mut self) {}
    }
}

pub use imp::TeacherPointerOverlay;
