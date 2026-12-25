//! Lightweight premultiplied-ARGB software renderer + Win32 `UpdateLayeredWindow` helper
//! for razor-sharp, zero-drift, click-through multi-monitor overlays.

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(hex: &str, alpha: u8) -> Self {
        let s = hex.trim().trim_start_matches('#');
        if s.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&s[0..2], 16),
                u8::from_str_radix(&s[2..4], 16),
                u8::from_str_radix(&s[4..6], 16),
            ) {
                return Self { r, g, b, a: alpha };
            }
        }
        Self { r: 255, g: 46, b: 147, a: alpha }
    }

    pub fn lighter(self, factor: f32) -> Self {
        Self {
            r: ((self.r as f32 * factor).min(255.0)) as u8,
            g: ((self.g as f32 * factor).min(255.0)) as u8,
            b: ((self.b as f32 * factor).min(255.0)) as u8,
            a: self.a,
        }
    }

    pub fn darker(self, factor: f32) -> Self {
        Self {
            r: ((self.r as f32 * factor).clamp(0.0, 255.0)) as u8,
            g: ((self.g as f32 * factor).clamp(0.0, 255.0)) as u8,
            b: ((self.b as f32 * factor).clamp(0.0, 255.0)) as u8,
            a: self.a,
        }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn is_light(self) -> bool {
        (0.299 * self.r as f32 + 0.587 * self.g as f32 + 0.114 * self.b as f32) > 150.0
    }
}

/// Premultiplied BGRA pixel buffer (matches Win32 32-bit DIB section natively).
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            data: vec![0u8; width.max(1) * height.max(1) * 4],
        }
    }

    pub fn clear(&mut self, c: Rgba) {
        let a = c.a as f32 / 255.0;
        let b = (c.b as f32 * a).round() as u8;
        let g = (c.g as f32 * a).round() as u8;
        let r = (c.r as f32 * a).round() as u8;
        for px in self.data.chunks_exact_mut(4) {
            px[0] = b;
            px[1] = g;
            px[2] = r;
            px[3] = c.a;
        }
    }

    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, c: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let cov = coverage.clamp(0.0, 1.0);
        let sa = (c.a as f32 / 255.0) * cov;
        if sa <= 0.001 {
            return;
        }
        let idx = (y as usize * self.width + x as usize) * 4;
        let db = self.data[idx] as f32 / 255.0;
        let dg = self.data[idx + 1] as f32 / 255.0;
        let dr = self.data[idx + 2] as f32 / 255.0;
        let da = self.data[idx + 3] as f32 / 255.0;

        let sr = (c.r as f32 / 255.0) * sa;
        let sg = (c.g as f32 / 255.0) * sa;
        let sb = (c.b as f32 / 255.0) * sa;
        let inv = 1.0 - sa;

        self.data[idx] = ((sb + db * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 1] = ((sg + dg * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 2] = ((sr + dr * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 3] = ((sa + da * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    pub fn draw_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba) {
        let x0 = (cx - radius).floor().max(0.0) as i32;
        let y0 = (cy - radius).floor().max(0.0) as i32;
        let x1 = (cx + radius).ceil().min(self.width as f32 - 1.0) as i32;
        let y1 = (cy + radius).ceil().min(self.height as f32 - 1.0) as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy)) / radius.max(1.0);
                if d < 1.0 {
                    let t = (1.0 - d) * (1.0 - d);
                    self.blend_px(x, y, c, t);
                }
            }
        }
    }

    pub fn draw_circle_filled(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba) {
        let x0 = (cx - radius - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - radius - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + radius + 1.5).ceil().min(self.width as f32 - 1.0) as i32;
        let y1 = (cy + radius + 1.5).ceil().min(self.height as f32 - 1.0) as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dist = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - radius;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn draw_circle_stroke(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, c: Rgba) {
        let half = thickness * 0.5;
        let pad = half + 1.5;
        let x0 = (cx - radius - pad).floor().max(0.0) as i32;
        let y0 = (cy - radius - pad).floor().max(0.0) as i32;
        let x1 = (cx + radius + pad).ceil().min(self.width as f32 - 1.0) as i32;
        let y1 = (cy + radius + pad).ceil().min(self.height as f32 - 1.0) as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dist = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - radius).abs() - half;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, c: Rgba) {
        let half = thickness * 0.5;
        let pad = half + 2.0;
        let bx0 = x1.min(x2) - pad;
        let by0 = y1.min(y2) - pad;
        let bx1 = x1.max(x2) + pad;
        let by1 = y1.max(y2) + pad;
        let ix0 = bx0.floor().max(0.0) as i32;
        let iy0 = by0.floor().max(0.0) as i32;
        let ix1 = bx1.ceil().min(self.width as f32 - 1.0) as i32;
        let iy1 = by1.ceil().min(self.height as f32 - 1.0) as i32;

        let vx = x2 - x1;
        let vy = y2 - y1;
        let len_sq = vx * vx + vy * vy;

        for y in iy0..=iy1 {
            let py = y as f32 + 0.5;
            for x in ix0..=ix1 {
                let px = x as f32 + 0.5;
                let dist = if len_sq < 0.0001 {
                    (px - x1).hypot(py - y1)
                } else {
                    let t = (((px - x1) * vx + (py - y1) * vy) / len_sq).clamp(0.0, 1.0);
                    (px - (x1 + vx * t)).hypot(py - (y1 + vy * t))
                } - half;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    fn sd_rounded_rect(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
        let rr = r.min(hw).min(hh);
        let qx = (px - cx).abs() - (hw - rr);
        let qy = (py - cy).abs() - (hh - rr);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rr
    }

    pub fn draw_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    ) {
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let pad = stroke.map(|s| s.1 * 0.5 + 2.0).unwrap_or(2.0);
        let ix0 = (x - pad).floor().max(0.0) as i32;
        let iy0 = (y - pad).floor().max(0.0) as i32;
        let ix1 = (x + w + pad).ceil().min(self.width as f32 - 1.0) as i32;
        let iy1 = (y + h + pad).ceil().min(self.height as f32 - 1.0) as i32;

        for py_i in iy0..=iy1 {
            let py = py_i as f32 + 0.5;
            for px_i in ix0..=ix1 {
                let px = px_i as f32 + 0.5;
                let sd = Self::sd_rounded_rect(px, py, cx, cy, hw, hh, r);
                if let Some(fc) = fill {
                    let cov = (0.5 - sd).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px_i, py_i, fc, cov);
                    }
                }
                if let Some((sc, sw)) = stroke {
                    let cov = (0.5 - (sd.abs() - sw * 0.5)).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px_i, py_i, sc, cov);
                    }
                }
            }
        }
    }

    pub fn draw_ellipse(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    ) {
        let rx = (w * 0.5).max(1.0);
        let ry = (h * 0.5).max(1.0);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let pad = stroke.map(|s| s.1 + 3.0).unwrap_or(2.0);
        let ix0 = (x - pad).floor().max(0.0) as i32;
        let iy0 = (y - pad).floor().max(0.0) as i32;
        let ix1 = (x + w + pad).ceil().min(self.width as f32 - 1.0) as i32;
        let iy1 = (y + h + pad).ceil().min(self.height as f32 - 1.0) as i32;

        for py_i in iy0..=iy1 {
            let dy = (py_i as f32 + 0.5 - cy) / ry;
            for px_i in ix0..=ix1 {
                let dx = (px_i as f32 + 0.5 - cx) / rx;
                let norm = dx.hypot(dy);
                let approx_px = (norm - 1.0) * rx.min(ry);
                if let Some(fc) = fill {
                    let cov = (0.5 - approx_px).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px_i, py_i, fc, cov);
                    }
                }
                if let Some((sc, sw)) = stroke {
                    let cov = (0.5 - (approx_px.abs() - sw * 0.5)).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(px_i, py_i, sc, cov);
                    }
                }
            }
        }
    }

    /// Draw a filled polygon with anti-aliased edge sampling (2x2 supersampling).
    pub fn draw_polygon_gradient(
        &mut self,
        pts: &[(f32, f32)],
        top_col: Rgba,
        bot_col: Rgba,
    ) {
        if pts.len() < 3 {
            return;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for &(x, y) in pts {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let ix0 = (min_x - 1.0).floor().max(0.0) as i32;
        let iy0 = (min_y - 1.0).floor().max(0.0) as i32;
        let ix1 = (max_x + 1.0).ceil().min(self.width as f32 - 1.0) as i32;
        let iy1 = (max_y + 1.0).ceil().min(self.height as f32 - 1.0) as i32;
        let span_y = (max_y - min_y).max(1.0);

        for py_i in iy0..=iy1 {
            for px_i in ix0..=ix1 {
                let mut hits = 0u32;
                for sy in [0.25f32, 0.75] {
                    for sx in [0.25f32, 0.75] {
                        if point_in_poly(px_i as f32 + sx, py_i as f32 + sy, pts) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    let t = ((py_i as f32 + 0.5 - min_y) / span_y).clamp(0.0, 1.0);
                    let col = Rgba {
                        r: (top_col.r as f32 * (1.0 - t) + bot_col.r as f32 * t) as u8,
                        g: (top_col.g as f32 * (1.0 - t) + bot_col.g as f32 * t) as u8,
                        b: (top_col.b as f32 * (1.0 - t) + bot_col.b as f32 * t) as u8,
                        a: (top_col.a as f32 * (1.0 - t) + bot_col.a as f32 * t) as u8,
                    };
                    self.blend_px(px_i, py_i, col, hits as f32 / 4.0);
                }
            }
        }
    }

    pub fn draw_polygon_outline(&mut self, pts: &[(f32, f32)], thickness: f32, c: Rgba) {
        if pts.len() < 2 {
            return;
        }
        for i in 0..pts.len() {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % pts.len()];
            self.draw_line(x1, y1, x2, y2, thickness, c);
        }
    }
}

fn point_in_poly(px: f32, py: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi) + 0.00001) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Measure text and composite crisp Windows Segoe UI glyphs directly onto `Canvas`.
#[cfg(windows)]
pub fn measure_text_size(text: &str, px_height: i32, bold: bool) -> (i32, i32) {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GetDC, ReleaseDC,
        SelectObject, ANTIALIASED_QUALITY, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, FW_BOLD,
        FW_SEMIBOLD,
    };

    if text.is_empty() {
        return (0, 0);
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let sdc = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(sdc);
        ReleaseDC(std::ptr::null_mut(), sdc);
        let hfont = CreateFontW(
            -px_height,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_SEMIBOLD as i32 },
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        );
        let old = SelectObject(dc, hfont);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        DrawTextW(
            dc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut r,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = size_of::<RECT>();
        SelectObject(dc, old);
        DeleteObject(hfont);
        DeleteDC(dc);
        ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
    }
}

#[cfg(windows)]
pub fn draw_text_centered(
    canvas: &mut Canvas,
    text: &str,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    px_height: i32,
    bold: bool,
    color: Rgba,
) {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        GetDC, ReleaseDC, SelectObject, SetBkColor, SetTextColor, ANTIALIASED_QUALITY,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX,
        DT_VCENTER, DT_WORDBREAK, FW_BOLD, FW_SEMIBOLD,
    };

    if text.is_empty() || rw <= 0 || rh <= 0 {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let sdc = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(sdc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: rw,
                biHeight: -rh,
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
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(sdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), sdc);
        if bmp.is_null() || bits_ptr.is_null() {
            DeleteDC(dc);
            return;
        }
        let old_bmp = SelectObject(dc, bmp);
        let hfont = CreateFontW(
            -px_height,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_SEMIBOLD as i32 },
            0,
            0,
            0,
            1,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        );
        let old_font = SelectObject(dc, hfont);
        SetBkColor(dc, 0x0000_0000);
        SetTextColor(dc, 0x00FF_FFFF);

        // Compute centered vertical offset for wrapped text
        let mut calc = RECT { left: 0, top: 0, right: rw, bottom: rh };
        use windows_sys::Win32::Graphics::Gdi::DT_CALCRECT;
        let text_h = DrawTextW(
            dc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut calc,
            DT_CALCRECT | DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        let top_off = ((rh - text_h) / 2).max(0);
        let mut draw_r = RECT {
            left: 0,
            top: top_off,
            right: rw,
            bottom: rh,
        };
        DrawTextW(
            dc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut draw_r,
            DT_CENTER | DT_WORDBREAK | DT_VCENTER | DT_NOPREFIX,
        );

        let src = std::slice::from_raw_parts(bits_ptr as *const u8, (rw * rh * 4) as usize);
        for y in 0..rh {
            for x in 0..rw {
                let si = (y * rw + x) as usize * 4;
                // White glyph luminance acts as crisp alpha mask
                let lum = src[si].max(src[si + 1]).max(src[si + 2]);
                if lum > 0 {
                    canvas.blend_px(rx + x, ry + y, color, lum as f32 / 255.0);
                }
            }
        }

        SelectObject(dc, old_font);
        DeleteObject(hfont);
        SelectObject(dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
}

/// Push a premultiplied BGRA `Canvas` directly to a `WS_EX_LAYERED` Win32 window at exact physical `(dst_x, dst_y)`.
#[cfg(windows)]
pub fn present_layered(
    hwnd: windows_sys::Win32::Foundation::HWND,
    dst_x: i32,
    dst_y: i32,
    canvas: &Canvas,
) {
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{POINT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        BLENDFUNCTION, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

    let w = canvas.width as i32;
    let h = canvas.height as i32;
    unsafe {
        let sdc = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(sdc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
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
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(sdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
        if !bmp.is_null() && !bits_ptr.is_null() {
            std::ptr::copy_nonoverlapping(canvas.data.as_ptr(), bits_ptr as *mut u8, canvas.data.len());
            let old = SelectObject(dc, bmp);
            let pt_dst = POINT { x: dst_x, y: dst_y };
            let size = SIZE { cx: w, cy: h };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(hwnd, sdc, &pt_dst, &size, dc, &pt_src, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), sdc);
    }
}
