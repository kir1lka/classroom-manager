//! High-speed Win32 GDI multi-monitor screen capture and JPEG encoding (up to 60 FPS).
//! Includes live hardware mouse cursor compositing, zero-stall `SRCCOPY`, zero-copy DIB scaling,
//! 2x2 integer box filtering for 4K->1080p, LUT fixed-point bilinear downscaling, and 4:4:4 clarity.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MonitorInfo {
    pub index: i32,
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

thread_local! {
    static TL_RGB: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static TL_JPEG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[cfg(windows)]
mod imp {
    use super::MonitorInfo;
    use std::cell::RefCell;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
        EnumDisplayMonitors, GetDC, GetMonitorInfoW, ReleaseDC, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
        HMONITOR, MONITORINFOEXW, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, CURSORINFO, CURSOR_SHOWING,
        DI_NORMAL, ICONINFO, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

    struct CachedDib {
        mem_dc: HDC,
        bitmap: HBITMAP,
        old_obj: HGDIOBJ,
        bits: *mut u8,
        width: i32,
        height: i32,
    }

    impl CachedDib {
        fn ensure(width: i32, height: i32) -> Option<Self> {
            unsafe {
                let screen_dc = GetDC(std::ptr::null_mut());
                if screen_dc.is_null() {
                    return None;
                }
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc.is_null() {
                    ReleaseDC(std::ptr::null_mut(), screen_dc);
                    return None;
                }
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height, // top-down DIB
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
                let bitmap = CreateDIBSection(
                    screen_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits_ptr,
                    std::ptr::null_mut(),
                    0,
                );
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                if bitmap.is_null() || bits_ptr.is_null() {
                    DeleteDC(mem_dc);
                    return None;
                }
                let old_obj = SelectObject(mem_dc, bitmap as HGDIOBJ);
                Some(Self {
                    mem_dc,
                    bitmap,
                    old_obj,
                    bits: bits_ptr as *mut u8,
                    width,
                    height,
                })
            }
        }
    }

    impl Drop for CachedDib {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap as HGDIOBJ);
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                }
            }
        }
    }

    thread_local! {
        static TL_DIB: RefCell<Option<CachedDib>> = const { RefCell::new(None) };
    }

    unsafe fn draw_cursor_on_dc(
        mem_dc: HDC,
        mon_left: i32,
        mon_top: i32,
        mon_w: i32,
        mon_h: i32,
    ) {
        let mut ci: CURSORINFO = std::mem::zeroed();
        ci.cbSize = size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut ci) == 0
            || (ci.flags & CURSOR_SHOWING) == 0
            || ci.hCursor.is_null()
        {
            return;
        }
        let mut hotspot_x = 0i32;
        let mut hotspot_y = 0i32;
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(ci.hCursor, &mut ii) != 0 {
            hotspot_x = ii.xHotspot as i32;
            hotspot_y = ii.yHotspot as i32;
            if !ii.hbmMask.is_null() {
                DeleteObject(ii.hbmMask as HGDIOBJ);
            }
            if !ii.hbmColor.is_null() {
                DeleteObject(ii.hbmColor as HGDIOBJ);
            }
        }
        let cx = ci.ptScreenPos.x - mon_left - hotspot_x;
        let cy = ci.ptScreenPos.y - mon_top - hotspot_y;
        if cx > -64 && cy > -64 && cx < mon_w + 64 && cy < mon_h + 64 {
            let _ = DrawIconEx(
                mem_dc,
                cx,
                cy,
                ci.hCursor,
                0,
                0,
                0,
                std::ptr::null_mut(),
                DI_NORMAL,
            );
        }
    }

    unsafe extern "system" fn monitor_enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data as *mut Vec<MonitorInfo>);
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _) != 0 {
            let r = mi.monitorInfo.rcMonitor;
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            let primary = (mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
            list.push(MonitorInfo {
                index: 0,
                name: String::new(),
                left: r.left,
                top: r.top,
                width: w.max(1),
                height: h.max(1),
                primary,
            });
        }
        1
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut list: Vec<MonitorInfo> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(monitor_enum_proc),
                &mut list as *mut Vec<MonitorInfo> as LPARAM,
            );
        }
        list.sort_by_key(|m| (!m.primary, m.left, m.top));
        for (i, m) in list.iter_mut().enumerate() {
            let idx = (i + 1) as i32;
            m.index = idx;
            m.name = format!("Монитор {idx} ({}×{})", m.width, m.height);
        }
        if list.is_empty() {
            list.push(MonitorInfo {
                index: 1,
                name: "Монитор 1 (1920×1080)".to_string(),
                left: 0,
                top: 0,
                width: 1920,
                height: 1080,
                primary: true,
            });
        }
        list
    }

    pub fn get_monitor_rect(monitor_index: i32) -> (i32, i32, i32, i32) {
        if monitor_index == 0 {
            unsafe {
                let l = GetSystemMetrics(SM_XVIRTUALSCREEN);
                let t = GetSystemMetrics(SM_YVIRTUALSCREEN);
                let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                if w > 0 && h > 0 {
                    return (l, t, w, h);
                }
            }
        }
        let mons = list_monitors();
        if let Some(m) = mons.iter().find(|m| m.index == monitor_index) {
            return (m.left, m.top, m.width, m.height);
        }
        let m = &mons[0];
        (m.left, m.top, m.width, m.height)
    }

    /// Capture raw BGRX pixels in-place inside the reusable DIB section (zero 33MB copy)
    /// and composite the live hardware mouse cursor onto the captured desktop frame.
    pub fn with_captured_bgrx<R>(
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        draw_cursor: bool,
        f: impl FnOnce(&[u8]) -> R,
    ) -> Option<R> {
        if width <= 0 || height <= 0 {
            return None;
        }
        TL_DIB.with(|cell| {
            let mut slot = cell.borrow_mut();
            let need_realloc = match slot.as_ref() {
                Some(d) => d.width != width || d.height != height,
                None => true,
            };
            if need_realloc {
                *slot = CachedDib::ensure(width, height);
            }
            let dib = slot.as_ref()?;
            let ok = unsafe {
                let screen_dc = GetDC(std::ptr::null_mut());
                if screen_dc.is_null() {
                    return None;
                }
                // Use pure SRCCOPY without CAPTUREBLT to avoid 25-40 ms DWM stalls on 4K displays
                let res = BitBlt(
                    dib.mem_dc,
                    0,
                    0,
                    width,
                    height,
                    screen_dc,
                    left,
                    top,
                    SRCCOPY,
                );
                if res != 0 && draw_cursor {
                    draw_cursor_on_dc(dib.mem_dc, left, top, width, height);
                }
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                res != 0
            };
            if !ok {
                *slot = None;
                return None;
            }
            let byte_len = (width as usize) * (height as usize) * 4;
            let src = unsafe { std::slice::from_raw_parts(dib.bits, byte_len) };
            Some(f(src))
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::MonitorInfo;
    pub fn list_monitors() -> Vec<MonitorInfo> {
        vec![MonitorInfo {
            index: 1,
            name: "Монитор 1 (1920×1080)".to_string(),
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            primary: true,
        }]
    }
    pub fn get_monitor_rect(_monitor_index: i32) -> (i32, i32, i32, i32) {
        (0, 0, 1920, 1080)
    }
    pub fn with_captured_bgrx<R>(
        _l: i32,
        _t: i32,
        _w: i32,
        _h: i32,
        _draw_cursor: bool,
        _f: impl FnOnce(&[u8]) -> R,
    ) -> Option<R> {
        None
    }
}

pub use imp::{get_monitor_rect, list_monitors};

/// High-speed anti-aliased BGRX -> RGB scaler into reusable `dst`.
/// - 1:1 native: direct byte copy
/// - 2:1 exact (e.g. 3840x2160 -> 1920x1080): SIMD-friendly 2x2 integer box filter
/// - Arbitrary ratio: precomputed horizontal LUT 8-bit fixed-point bilinear filter
fn bgrx_to_rgb_into(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
    dst: &mut Vec<u8>,
) {
    let needed = dst_w * dst_h * 3;
    if dst.len() != needed {
        dst.resize(needed, 0);
    }

    if src_w == dst_w && src_h == dst_h {
        let mut di = 0usize;
        for chunk in src.chunks_exact(4) {
            dst[di] = chunk[2];
            dst[di + 1] = chunk[1];
            dst[di + 2] = chunk[0];
            di += 3;
        }
        return;
    }

    if src_w == dst_w * 2 && src_h == dst_h * 2 {
        let row_stride = src_w * 4;
        for dy in 0..dst_h {
            let r0 = &src[(dy * 2) * row_stride..(dy * 2 + 1) * row_stride];
            let r1 = &src[(dy * 2 + 1) * row_stride..(dy * 2 + 2) * row_stride];
            let out_row = &mut dst[dy * dst_w * 3..(dy + 1) * dst_w * 3];
            for dx in 0..dst_w {
                let s0 = dx * 8;
                let s1 = s0 + 4;
                let di = dx * 3;
                let r = (r0[s0 + 2] as u16 + r0[s1 + 2] as u16 + r1[s0 + 2] as u16 + r1[s1 + 2] as u16 + 2) >> 2;
                let g = (r0[s0 + 1] as u16 + r0[s1 + 1] as u16 + r1[s0 + 1] as u16 + r1[s1 + 1] as u16 + 2) >> 2;
                let b = (r0[s0] as u16 + r0[s1] as u16 + r1[s0] as u16 + r1[s1] as u16 + 2) >> 2;
                out_row[di] = r as u8;
                out_row[di + 1] = g as u8;
                out_row[di + 2] = b as u8;
            }
        }
        return;
    }

    // Fast exact 3:1 downscale (e.g. 3840x2160 -> 1280x720) with 2x2 center tap averaging
    if src_w == dst_w * 3 && src_h == dst_h * 3 {
        let row_stride = src_w * 4;
        for dy in 0..dst_h {
            let r0 = &src[(dy * 3) * row_stride..(dy * 3 + 1) * row_stride];
            let r1 = &src[(dy * 3 + 2) * row_stride..(dy * 3 + 3) * row_stride];
            let out_row = &mut dst[dy * dst_w * 3..(dy + 1) * dst_w * 3];
            for dx in 0..dst_w {
                let s0 = dx * 12;
                let s1 = s0 + 8;
                let di = dx * 3;
                out_row[di] = ((r0[s0 + 2] as u16 + r0[s1 + 2] as u16 + r1[s0 + 2] as u16 + r1[s1 + 2] as u16 + 2) >> 2) as u8;
                out_row[di + 1] = ((r0[s0 + 1] as u16 + r0[s1 + 1] as u16 + r1[s0 + 1] as u16 + r1[s1 + 1] as u16 + 2) >> 2) as u8;
                out_row[di + 2] = ((r0[s0] as u16 + r0[s1] as u16 + r1[s0] as u16 + r1[s1] as u16 + 2) >> 2) as u8;
            }
        }
        return;
    }

    // Precompute horizontal fixed-point LUT (0..=256)
    let x_scale = (src_w.saturating_sub(1) as f32) / (dst_w.saturating_sub(1).max(1) as f32);
    let y_scale = (src_h.saturating_sub(1) as f32) / (dst_h.saturating_sub(1).max(1) as f32);
    let mut x0_lut = Vec::with_capacity(dst_w);
    let mut x1_lut = Vec::with_capacity(dst_w);
    let mut wx_lut = Vec::with_capacity(dst_w);
    for dx in 0..dst_w {
        let fx = (dx as f32) * x_scale;
        let x0 = (fx as usize).min(src_w - 1);
        let x1 = (x0 + 1).min(src_w - 1);
        let wx = ((fx - x0 as f32) * 256.0).round() as u32;
        x0_lut.push(x0 * 4);
        x1_lut.push(x1 * 4);
        wx_lut.push(wx.min(256));
    }

    let row_stride = src_w * 4;
    for dy in 0..dst_h {
        let fy = (dy as f32) * y_scale;
        let y0 = (fy as usize).min(src_h - 1);
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = (((fy - y0 as f32) * 256.0).round() as u32).min(256);
        let inv_wy = 256 - wy;
        let r0 = &src[y0 * row_stride..(y0 + 1) * row_stride];
        let r1 = &src[y1 * row_stride..(y1 + 1) * row_stride];
        let out_row = &mut dst[dy * dst_w * 3..(dy + 1) * dst_w * 3];

        for dx in 0..dst_w {
            let s0 = x0_lut[dx];
            let s1 = x1_lut[dx];
            let wx = wx_lut[dx];
            let inv_wx = 256 - wx;

            let w00 = inv_wx * inv_wy;
            let w10 = wx * inv_wy;
            let w01 = inv_wx * wy;
            let w11 = wx * wy;

            let di = dx * 3;
            out_row[di] = ((r0[s0 + 2] as u32 * w00
                + r0[s1 + 2] as u32 * w10
                + r1[s0 + 2] as u32 * w01
                + r1[s1 + 2] as u32 * w11
                + 32768)
                >> 16) as u8;
            out_row[di + 1] = ((r0[s0 + 1] as u32 * w00
                + r0[s1 + 1] as u32 * w10
                + r1[s0 + 1] as u32 * w01
                + r1[s1 + 1] as u32 * w11
                + 32768)
                >> 16) as u8;
            out_row[di + 2] = ((r0[s0] as u32 * w00
                + r0[s1] as u32 * w10
                + r1[s0] as u32 * w01
                + r1[s1] as u32 * w11
                + 32768)
                >> 16) as u8;
        }
    }
}

fn encode_placeholder_jpeg(target_width: u32, quality: u8) -> (u16, u16, Vec<u8>) {
    let w = target_width.clamp(320, 640) as usize;
    let h = ((w * 9) / 16).max(180);
    let mut rgb = vec![14u8; w * h * 3];
    for x in 0..w {
        for &y in &[2, 3, h - 4, h - 3] {
            let i = (y * w + x) * 3;
            rgb[i] = 48;
            rgb[i + 1] = 56;
            rgb[i + 2] = 72;
        }
    }
    for y in 0..h {
        for &x in &[2, 3, w - 4, w - 3] {
            let i = (y * w + x) * 3;
            rgb[i] = 48;
            rgb[i + 1] = 56;
            rgb[i + 2] = 72;
        }
    }
    let bar_w = (w / 4).max(40);
    let bar_x0 = (w - bar_w) / 2;
    let bar_y0 = h / 2 - 2;
    for y in bar_y0..(bar_y0 + 4) {
        for x in bar_x0..(bar_x0 + bar_w) {
            let i = (y * w + x) * 3;
            rgb[i] = 90;
            rgb[i + 1] = 110;
            rgb[i + 2] = 145;
        }
    }
    let mut out = Vec::with_capacity(8192);
    let mut encoder = Encoder::new(&mut out, quality.clamp(40, 96));
    encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
    let _ = encoder.encode(&rgb, w as u16, h as u16, ColorType::Rgb);
    (w as u16, h as u16, out)
}

/// Capture selected monitor with live hardware cursor composited and encode to crisp JPEG.
/// Returns `(orig_width, orig_height, jpeg_bytes)`.
/// `target_width == 0` preserves native 1:1 resolution.
pub fn capture_screen_jpeg(
    target_width: u32,
    quality: u8,
    monitor_index: i32,
    fast_mode: bool,
) -> (u16, u16, Vec<u8>) {
    let (left, top, orig_w, orig_h) = get_monitor_rect(monitor_index);
    let q = quality.clamp(35, 96);

    let result = imp::with_captured_bgrx(left, top, orig_w, orig_h, true, |bgrx| {
        let src_w = orig_w as usize;
        let src_h = orig_h as usize;
        let (dst_w, dst_h) = if target_width > 0 && (target_width as usize) < src_w {
            let dw = target_width as usize;
            let dh = ((src_h as f64) * (dw as f64) / (src_w as f64))
                .round()
                .max(1.0) as usize;
            (dw, dh)
        } else {
            (src_w, src_h)
        };

        TL_RGB.with(|rgb_cell| {
            let mut rgb = rgb_cell.borrow_mut();
            bgrx_to_rgb_into(bgrx, src_w, src_h, dst_w, dst_h, &mut rgb);

            TL_JPEG.with(|jpg_cell| {
                let mut out = jpg_cell.borrow_mut();
                out.clear();
                let mut encoder = Encoder::new(&mut *out, q);
                let factor = if fast_mode || q < 88 {
                    SamplingFactor::R_4_2_0
                } else if q < 92 {
                    SamplingFactor::R_4_2_2
                } else {
                    SamplingFactor::R_4_4_4
                };
                encoder.set_sampling_factor(factor);
                if encoder
                    .encode(&rgb, dst_w as u16, dst_h as u16, ColorType::Rgb)
                    .is_ok()
                {
                    Some(out.clone())
                } else {
                    None
                }
            })
        })
    });

    match result.flatten() {
        Some(jpeg) => (
            orig_w.clamp(1, u16::MAX as i32) as u16,
            orig_h.clamp(1, u16::MAX as i32) as u16,
            jpeg,
        ),
        None => encode_placeholder_jpeg(if target_width == 0 { 480 } else { target_width }, q),
    }
}
