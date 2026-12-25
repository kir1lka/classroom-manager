//! Native Win32 `UpdateLayeredWindow` annotation overlay with smooth comet/tail fade.
//! Auto-hides and stops redrawing when all strokes expire (0% idle CPU).

use serde_json::Value;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::overlays::rgba::{present_layered, Canvas, Rgba};
    use cm_core::capture::get_monitor_rect;
    use std::collections::HashMap;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, RegisterClassW,
        ShowWindow, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    struct Stroke {
        tool: String,
        color: Rgba,
        width: f32,
        fade_secs: f32,
        points: Vec<(f32, f32, Instant)>,
        finished: bool,
        finished_at: Option<Instant>,
    }

    pub struct StudentDrawOverlay {
        hwnd: HWND,
        visible: bool,
        vx: i32,
        vy: i32,
        vw: usize,
        vh: usize,
        strokes: HashMap<String, Stroke>,
    }

    unsafe impl Send for StudentDrawOverlay {}

    impl StudentDrawOverlay {
        pub fn new() -> Self {
            let class_name: Vec<u16> = "ClassroomDrawOverlay\0".encode_utf16().collect();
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
                    64,
                    64,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                )
            };
            Self {
                hwnd,
                visible: false,
                vx: 0,
                vy: 0,
                vw: 1920,
                vh: 1080,
                strokes: HashMap::new(),
            }
        }

        fn sync_desktop(&mut self) {
            unsafe {
                self.vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                self.vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                self.vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as usize;
                self.vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as usize;
            }
        }

        fn map_point(&self, nx: f64, ny: f64, monitor: i32) -> (f32, f32) {
            let (ml, mt, mw, mh) = get_monitor_rect(monitor);
            let ax = ml as f64 + nx.clamp(0.0, 1.0) * (mw - 1).max(1) as f64;
            let ay = mt as f64 + ny.clamp(0.0, 1.0) * (mh - 1).max(1) as f64;
            ((ax - self.vx as f64) as f32, (ay - self.vy as f64) as f32)
        }

        pub fn handle_event(&mut self, payload: &Value) {
            let ev = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
            if ev == "draw_clear" {
                self.clear_all();
                return;
            }
            let sid = payload.get("stroke_id").and_then(|v| v.as_str()).unwrap_or("");
            if sid.is_empty() {
                return;
            }
            self.sync_desktop();
            let mon = payload.get("monitor").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
            let nx = payload.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let ny = payload.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let (px, py) = self.map_point(nx, ny, mon);
            let now = Instant::now();

            match ev {
                "draw_start" => {
                    let tool = payload.get("tool").and_then(|v| v.as_str()).unwrap_or("freehand").to_string();
                    let col_hex = payload.get("color").and_then(|v| v.as_str()).unwrap_or("#FF2E93");
                    let width = payload.get("width").and_then(|v| v.as_f64()).unwrap_or(5.0).clamp(2.0, 24.0) as f32;
                    let fade = payload.get("fade").and_then(|v| v.as_f64()).unwrap_or(2.0).clamp(0.4, 30.0) as f32;
                    self.strokes.insert(
                        sid.to_string(),
                        Stroke {
                            tool,
                            color: Rgba::from_hex(col_hex, 255),
                            width,
                            fade_secs: fade,
                            points: vec![(px, py, now)],
                            finished: false,
                            finished_at: None,
                        },
                    );
                }
                "draw_move" => {
                    if let Some(st) = self.strokes.get_mut(sid) {
                        if st.tool == "freehand" {
                            if let Some(&(lx, ly, _)) = st.points.last() {
                                if (px - lx).hypot(py - ly) < 1.5 {
                                    return;
                                }
                            }
                            st.points.push((px, py, now));
                        } else if st.points.len() >= 2 {
                            *st.points.last_mut().unwrap() = (px, py, now);
                        } else {
                            st.points.push((px, py, now));
                        }
                    }
                }
                "draw_end" => {
                    if let Some(st) = self.strokes.get_mut(sid) {
                        if st.tool == "freehand" {
                            st.points.push((px, py, now));
                        } else if st.points.len() >= 2 {
                            *st.points.last_mut().unwrap() = (px, py, now);
                        } else {
                            st.points.push((px, py, now));
                        }
                        st.finished = true;
                        st.finished_at = Some(now);
                    }
                }
                _ => return,
            }

            if !self.strokes.is_empty() {
                if !self.visible {
                    self.visible = true;
                    unsafe {
                        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                self.render();
            }
        }

        pub fn clear_all(&mut self) {
            self.strokes.clear();
            self.visible = false;
            if !self.hwnd.is_null() {
                unsafe {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
            }
        }

        pub fn tick(&mut self) -> bool {
            if self.strokes.is_empty() {
                if self.visible {
                    self.clear_all();
                }
                return false;
            }
            let now = Instant::now();
            self.strokes.retain(|_, st| {
                if st.tool == "freehand" {
                    st.points.retain(|p| now.duration_since(p.2).as_secs_f32() < st.fade_secs);
                    if st.points.is_empty() {
                        return false;
                    }
                    if st.finished && st.points.len() <= 1 {
                        if let Some(ft) = st.finished_at {
                            return now.duration_since(ft).as_secs_f32() < st.fade_secs;
                        }
                    }
                    true
                } else if st.finished {
                    st.finished_at
                        .map(|ft| now.duration_since(ft).as_secs_f32() < st.fade_secs)
                        .unwrap_or(true)
                } else {
                    true
                }
            });
            if self.strokes.is_empty() {
                self.clear_all();
                return false;
            }
            self.render();
            true
        }

        fn seg_alpha(age: f32, fade: f32) -> u8 {
            if age < 0.0 {
                return 255;
            }
            if age >= fade {
                return 0;
            }
            let tail = (fade * 0.35).min(0.55);
            let hold = fade - tail;
            if age <= hold {
                return 255;
            }
            let ratio = 1.0 - (age - hold) / tail.max(0.05);
            (ratio * 255.0).round().clamp(0.0, 255.0) as u8
        }

        fn render(&self) {
            if self.hwnd.is_null() {
                return;
            }
            // Limit software buffer safely on ultra-wide multi-4K setups by rendering onto a tight bbox
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = f32::MIN;
            let mut max_y = f32::MIN;
            let mut pad = 28.0f32;
            for st in self.strokes.values() {
                pad = pad.max(st.width * 4.5 + 18.0);
                for &(x, y, _) in &st.points {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
            if !min_x.is_finite() {
                return;
            }
            let bx0 = (min_x - pad).floor().max(0.0) as i32;
            let by0 = (min_y - pad).floor().max(0.0) as i32;
            let bx1 = (max_x + pad).ceil().min(self.vw as f32) as i32;
            let by1 = (max_y + pad).ceil().min(self.vh as f32) as i32;
            let bw = (bx1 - bx0).max(1) as usize;
            let bh = (by1 - by0).max(1) as usize;

            let mut c = Canvas::new(bw, bh);
            let ox = bx0 as f32;
            let oy = by0 as f32;
            let now = Instant::now();

            for st in self.strokes.values() {
                if st.points.is_empty() {
                    continue;
                }
                if st.tool == "freehand" {
                    if st.points.len() == 1 {
                        let (x, y, t) = st.points[0];
                        let a = Self::seg_alpha(now.duration_since(t).as_secs_f32(), st.fade_secs);
                        if a > 0 {
                            c.draw_circle_filled(x - ox, y - oy, st.width * 0.6, st.color.with_alpha(a));
                        }
                        continue;
                    }
                    for i in 0..st.points.len() - 1 {
                        let (x1, y1, t1) = st.points[i];
                        let (x2, y2, t2) = st.points[i + 1];
                        let age = (now.duration_since(t1).as_secs_f32()
                            + now.duration_since(t2).as_secs_f32())
                            * 0.5;
                        let a = Self::seg_alpha(age, st.fade_secs);
                        if a == 0 {
                            continue;
                        }
                        let life = (1.0 - age / st.fade_secs.max(0.1)).clamp(0.0, 1.0);
                        let taper = 0.42 + 0.58 * (life * 2.5).min(1.0);
                        let sw = (st.width * taper).max(1.5);
                        c.draw_line(
                            x1 - ox,
                            y1 - oy,
                            x2 - ox,
                            y2 - oy,
                            sw + 5.0,
                            st.color.with_alpha((a as f32 * 0.28) as u8),
                        );
                        c.draw_line(x1 - ox, y1 - oy, x2 - ox, y2 - oy, sw, st.color.with_alpha(a));
                    }
                } else if st.points.len() >= 2 {
                    let (mut x1, mut y1, _) = st.points[0];
                    let (x2, y2, _) = *st.points.last().unwrap();
                    let age = if st.finished {
                        st.finished_at
                            .map(|ft| now.duration_since(ft).as_secs_f32())
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let a = Self::seg_alpha(age, st.fade_secs);
                    if a == 0 {
                        continue;
                    }
                    let tail_w = (st.fade_secs * 0.35).min(0.6);
                    if st.finished && (st.tool == "line" || st.tool == "arrow") && age > st.fade_secs - tail_w {
                        let retract = ((age - (st.fade_secs - tail_w)) / tail_w.max(0.05)).clamp(0.0, 1.0);
                        x1 += (x2 - x1) * retract;
                        y1 += (y2 - y1) * retract;
                    }
                    let lx1 = x1 - ox;
                    let ly1 = y1 - oy;
                    let lx2 = x2 - ox;
                    let ly2 = y2 - oy;
                    let glow = st.color.with_alpha((a as f32 * 0.24) as u8);
                    let core = st.color.with_alpha(a);
                    match st.tool.as_str() {
                        "rect" => {
                            let rx = lx1.min(lx2);
                            let ry = ly1.min(ly2);
                            let rw = (lx2 - lx1).abs().max(2.0);
                            let rh = (ly2 - ly1).abs().max(2.0);
                            c.draw_rounded_rect(rx, ry, rw, rh, 8.0, Some(st.color.with_alpha((a as f32 * 0.09) as u8)), Some((glow, st.width + 5.0)));
                            c.draw_rounded_rect(rx, ry, rw, rh, 8.0, None, Some((core, st.width)));
                        }
                        "ellipse" => {
                            let rx = lx1.min(lx2);
                            let ry = ly1.min(ly2);
                            let rw = (lx2 - lx1).abs().max(2.0);
                            let rh = (ly2 - ly1).abs().max(2.0);
                            c.draw_ellipse(rx, ry, rw, rh, Some(st.color.with_alpha((a as f32 * 0.09) as u8)), Some((glow, st.width + 5.0)));
                            c.draw_ellipse(rx, ry, rw, rh, None, Some((core, st.width)));
                        }
                        "line" => {
                            c.draw_line(lx1, ly1, lx2, ly2, st.width + 5.0, glow);
                            c.draw_line(lx1, ly1, lx2, ly2, st.width, core);
                        }
                        "arrow" => {
                            c.draw_line(lx1, ly1, lx2, ly2, st.width + 5.0, glow);
                            c.draw_line(lx1, ly1, lx2, ly2, st.width, core);
                            let dx = lx2 - lx1;
                            let dy = ly2 - ly1;
                            if dx.hypot(dy) > 8.0 {
                                let angle = dy.atan2(dx);
                                let head = (st.width * 3.4).max(16.0);
                                let spread = 28.0f32.to_radians();
                                let a1x = lx2 - head * (angle - spread).cos();
                                let a1y = ly2 - head * (angle - spread).sin();
                                let a2x = lx2 - head * (angle + spread).cos();
                                let a2y = ly2 - head * (angle + spread).sin();
                                c.draw_line(a1x, a1y, lx2, ly2, st.width + 4.0, glow);
                                c.draw_line(a2x, a2y, lx2, ly2, st.width + 4.0, glow);
                                c.draw_line(a1x, a1y, lx2, ly2, st.width, core);
                                c.draw_line(a2x, a2y, lx2, ly2, st.width, core);
                            }
                        }
                        _ => {}
                    }
                }
            }

            present_layered(self.hwnd, self.vx + bx0, self.vy + by0, &c);
        }
    }

    impl Drop for StudentDrawOverlay {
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
    pub struct StudentDrawOverlay;
    impl StudentDrawOverlay {
        pub fn new() -> Self { Self }
        pub fn handle_event(&mut self, _p: &Value) {}
        pub fn tick(&mut self) -> bool { false }
        pub fn clear_all(&mut self) {}
    }
}

pub use imp::StudentDrawOverlay;
