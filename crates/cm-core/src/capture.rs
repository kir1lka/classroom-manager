//! High-speed Win32 GDI multi-monitor screen capture and JPEG encoding (up to 60 FPS).
//! Uses a reusable thread-local memory DC + top-down 32-bit DIB section for minimal overhead.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use serde::{Deserialize, Serialize};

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
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    const CAPTUREBLT: u32 = 0x4000_0000;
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
                        // Negative height => top-down DIB (no vertical flip needed)
                        biHeight: -height,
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
                index: 0, // assigned after sorting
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
        // Keep primary monitor first so monitor 1 is predictable across restarts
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

    /// Capture raw BGRX pixels of the given monitor (`left, top, width, height`).
    pub fn grab_bgrx(left: i32, top: i32, width: i32, height: i32) -> Option<Vec<u8>> {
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
                let res = BitBlt(
                    dib.mem_dc,
                    0,
                    0,
                    width,
                    height,
                    screen_dc,
                    left,
                    top,
                    SRCCOPY | CAPTUREBLT,
                );
                // Fallback without CAPTUREBLT if desktop rejects layered bitblt
                let res = if res == 0 {
                    BitBlt(dib.mem_dc, 0, 0, width, height, screen_dc, left, top, SRCCOPY)
                } else {
                    res
                };
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                res != 0
            };
            if !ok {
                *slot = None;
                return None;
            }
            let byte_len = (width as usize) * (height as usize) * 4;
            let src = unsafe { std::slice::from_raw_parts(dib.bits, byte_len) };
            Some(src.to_vec())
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
    pub fn grab_bgrx(_l: i32, _t: i32, _w: i32, _h: i32) -> Option<Vec<u8>> {
        None
    }
}

pub use imp::{get_monitor_rect, list_monitors};

/// Resize BGRX buffer into tightly packed RGB using fast nearest/bilinear sampling.
fn bgrx_to_rgb_scaled(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
    fast_mode: bool,
) -> Vec<u8> {
    let mut rgb = vec![0u8; dst_w * dst_h * 3];
    if src_w == dst_w && src_h == dst_h {
        for (i, chunk) in src.chunks_exact(4).enumerate() {
            let o = i * 3;
            rgb[o] = chunk[2];
            rgb[o + 1] = chunk[1];
            rgb[o + 2] = chunk[0];
        }
        return rgb;
    }

    if fast_mode {
        // Ultra-fast nearest-neighbor for 60 FPS streaming
        let x_ratio = (src_w as f32) / (dst_w as f32);
        let y_ratio = (src_h as f32) / (dst_h as f32);
        for dy in 0..dst_h {
            let sy = ((dy as f32) * y_ratio) as usize;
            let sy = sy.min(src_h - 1);
            let row_off = sy * src_w * 4;
            let out_row = dy * dst_w * 3;
            for dx in 0..dst_w {
                let sx = ((dx as f32) * x_ratio) as usize;
                let sx = sx.min(src_w - 1);
                let si = row_off + sx * 4;
                let di = out_row + dx * 3;
                rgb[di] = src[si + 2];
                rgb[di + 1] = src[si + 1];
                rgb[di + 2] = src[si];
            }
        }
    } else {
        // Crisp 2x2 bilinear filtering for sharp text on HD/thumbnails
        let x_scale = (src_w.saturating_sub(1) as f32) / (dst_w.saturating_sub(1).max(1) as f32);
        let y_scale = (src_h.saturating_sub(1) as f32) / (dst_h.saturating_sub(1).max(1) as f32);
        for dy in 0..dst_h {
            let fy = (dy as f32) * y_scale;
            let y0 = (fy.floor() as usize).min(src_h - 1);
            let y1 = (y0 + 1).min(src_h - 1);
            let wy = fy - (y0 as f32);
            let inv_wy = 1.0 - wy;
            let out_row = dy * dst_w * 3;
            for dx in 0..dst_w {
                let fx = (dx as f32) * x_scale;
                let x0 = (fx.floor() as usize).min(src_w - 1);
                let x1 = (x0 + 1).min(src_w - 1);
                let wx = fx - (x0 as f32);
                let inv_wx = 1.0 - wx;

                let i00 = (y0 * src_w + x0) * 4;
                let i10 = (y0 * src_w + x1) * 4;
                let i01 = (y1 * src_w + x0) * 4;
                let i11 = (y1 * src_w + x1) * 4;

                let w00 = inv_wx * inv_wy;
                let w10 = wx * inv_wy;
                let w01 = inv_wx * wy;
                let w11 = wx * wy;

                let di = out_row + dx * 3;
                rgb[di] = (src[i00 + 2] as f32 * w00
                    + src[i10 + 2] as f32 * w10
                    + src[i01 + 2] as f32 * w01
                    + src[i11 + 2] as f32 * w11) as u8;
                rgb[di + 1] = (src[i00 + 1] as f32 * w00
                    + src[i10 + 1] as f32 * w10
                    + src[i01 + 1] as f32 * w01
                    + src[i11 + 1] as f32 * w11) as u8;
                rgb[di + 2] = (src[i00] as f32 * w00
                    + src[i10] as f32 * w10
                    + src[i01] as f32 * w01
                    + src[i11] as f32 * w11) as u8;
            }
        }
    }
    rgb
}

fn encode_placeholder_jpeg(target_width: u32, quality: u8) -> (u16, u16, Vec<u8>) {
    let w = target_width.clamp(320, 640) as usize;
    let h = ((w * 9) / 16).max(180);
    let mut rgb = vec![14u8; w * h * 3];
    // Draw a subtle glass border frame and center accent bar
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
    let mut encoder = Encoder::new(&mut out, quality.clamp(40, 95));
    encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
    let _ = encoder.encode(&rgb, w as u16, h as u16, ColorType::Rgb);
    (w as u16, h as u16, out)
}

/// Capture selected monitor and encode to JPEG.
/// Returns `(orig_width, orig_height, jpeg_bytes)`.
/// `target_width == 0` preserves native 1:1 resolution.
pub fn capture_screen_jpeg(
    target_width: u32,
    quality: u8,
    monitor_index: i32,
    fast_mode: bool,
) -> (u16, u16, Vec<u8>) {
    let (left, top, orig_w, orig_h) = get_monitor_rect(monitor_index);
    let Some(bgrx) = imp::grab_bgrx(left, top, orig_w, orig_h) else {
        return encode_placeholder_jpeg(if target_width == 0 { 480 } else { target_width }, quality);
    };

    let src_w = orig_w as usize;
    let src_h = orig_h as usize;
    let (dst_w, dst_h) = if target_width > 0 && (target_width as usize) < src_w {
        let dw = target_width as usize;
        let dh = ((src_h as f64) * (dw as f64) / (src_w as f64)).round().max(1.0) as usize;
        (dw, dh)
    } else {
        (src_w, src_h)
    };

    let rgb = bgrx_to_rgb_scaled(&bgrx, src_w, src_h, dst_w, dst_h, fast_mode);
    let q = quality.clamp(35, 96);
    let mut out = Vec::with_capacity((dst_w * dst_h) / 10);
    let mut encoder = Encoder::new(&mut out, q);
    if !fast_mode && q >= 80 {
        encoder.set_sampling_factor(SamplingFactor::R_4_4_4);
    } else {
        encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
    }
    if encoder
        .encode(&rgb, dst_w as u16, dst_h as u16, ColorType::Rgb)
        .is_err()
    {
        return encode_placeholder_jpeg(if target_width == 0 { 480 } else { target_width }, q);
    }
    (
        orig_w.clamp(1, u16::MAX as i32) as u16,
        orig_h.clamp(1, u16::MAX as i32) as u16,
        out,
    )
}
