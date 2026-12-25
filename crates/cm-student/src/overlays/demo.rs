//! High-speed double-buffered Win32 viewer for Teacher screen demonstration broadcast.
//! Decodes incoming JPEGs on a dedicated latest-frame worker thread using `zune-jpeg`
//! so `tao`'s UI thread never stalls and old frames never queue up.

#[cfg(windows)]
mod imp {
    use cm_core::capture::list_monitors;
    use std::mem::size_of;
    use std::sync::{Arc, Condvar, Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect,
        SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        PAINTSTRUCT, SRCCOPY,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, RegisterClassW,
        SetWindowPos, SetWindowTextW, ShowWindow, HWND_TOPMOST, SW_HIDE, SW_SHOW, WM_CLOSE,
        WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW,
        WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
    };

    const COLORONCOLOR: i32 = 3;

    struct FrameBuf {
        bgra: Vec<u8>,
        width: i32,
        height: i32,
    }

    struct DecodeMailbox {
        pending: Mutex<Option<(isize, Vec<u8>)>>,
        cv: Condvar,
    }

    static LAST_FRAME: OnceLock<Mutex<Option<FrameBuf>>> = OnceLock::new();
    static MAILBOX: OnceLock<Arc<DecodeMailbox>> = OnceLock::new();
    static WORKER_STARTED: OnceLock<()> = OnceLock::new();

    fn frame_slot() -> &'static Mutex<Option<FrameBuf>> {
        LAST_FRAME.get_or_init(|| Mutex::new(None))
    }

    fn mailbox() -> &'static Arc<DecodeMailbox> {
        MAILBOX.get_or_init(|| {
            Arc::new(DecodeMailbox {
                pending: Mutex::new(None),
                cv: Condvar::new(),
            })
        })
    }

    fn decode_jpeg_to_bgra(jpeg_bytes: &[u8]) -> Option<FrameBuf> {
        let cursor = std::io::Cursor::new(jpeg_bytes);
        let mut dec = zune_jpeg::JpegDecoder::new(cursor);
        let opts = zune_jpeg::zune_core::options::DecoderOptions::default()
            .jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::BGRA);
        dec.set_options(opts);
        if let Ok(bgra) = dec.decode() {
            if let Some((w, h)) = dec.dimensions() {
                if w > 0 && h > 0 && bgra.len() == w * h * 4 {
                    return Some(FrameBuf {
                        bgra,
                        width: w as i32,
                        height: h as i32,
                    });
                }
            }
        }
        // Fallback decoder for edge-case JPEG markers
        let img = image::load_from_memory_with_format(jpeg_bytes, image::ImageFormat::Jpeg).ok()?;
        let rgb = img.to_rgb8();
        let (w, h) = rgb.dimensions();
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (i, px) in rgb.pixels().enumerate() {
            let o = i * 4;
            bgra[o] = px[2];
            bgra[o + 1] = px[1];
            bgra[o + 2] = px[0];
            bgra[o + 3] = 255;
        }
        Some(FrameBuf {
            bgra,
            width: w as i32,
            height: h as i32,
        })
    }

    fn ensure_decoder_worker() {
        WORKER_STARTED.get_or_init(|| {
            let mb = mailbox().clone();
            let _ = thread::Builder::new()
                .name("cm-demo-decode".to_string())
                .spawn(move || loop {
                    let item = {
                        let mut guard = mb.pending.lock().unwrap();
                        while guard.is_none() {
                            guard = mb.cv.wait(guard).unwrap();
                        }
                        guard.take()
                    };
                    if let Some((hwnd_raw, jpeg)) = item {
                        if let Some(fb) = decode_jpeg_to_bgra(&jpeg) {
                            if let Ok(mut g) = frame_slot().lock() {
                                *g = Some(fb);
                            }
                            if hwnd_raw != 0 {
                                unsafe {
                                    InvalidateRect(hwnd_raw as HWND, std::ptr::null(), 0);
                                }
                            }
                        }
                    }
                });
        });
    }

    unsafe extern "system" fn demo_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CLOSE => 0,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                let cw = (rc.right - rc.left).max(1);
                let ch = (rc.bottom - rc.top).max(1);
                let bg = CreateSolidBrush(0x0011_0805);
                FillRect(hdc, &rc, bg);
                DeleteObject(bg);

                if let Ok(guard) = frame_slot().lock() {
                    if let Some(fb) = guard.as_ref() {
                        let scale =
                            (cw as f32 / fb.width as f32).min(ch as f32 / fb.height as f32);
                        let dw = (fb.width as f32 * scale).round().max(1.0) as i32;
                        let dh = (fb.height as f32 * scale).round().max(1.0) as i32;
                        let dx = (cw - dw) / 2;
                        let dy = (ch - dh) / 2;
                        let bmi = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER {
                                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                                biWidth: fb.width,
                                biHeight: -fb.height,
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
                        // COLORONCOLOR is ~10x faster than HALFTONE while our source capture uses 2x2 box / bilinear LUT
                        SetStretchBltMode(hdc, COLORONCOLOR);
                        StretchDIBits(
                            hdc,
                            dx,
                            dy,
                            dw,
                            dh,
                            0,
                            0,
                            fb.width,
                            fb.height,
                            fb.bgra.as_ptr() as *const _,
                            &bmi,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                    }
                }
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub struct DemoViewerOverlay {
        hwnd: HWND,
        active: bool,
    }

    unsafe impl Send for DemoViewerOverlay {}

    impl DemoViewerOverlay {
        pub fn new() -> Self {
            Self {
                hwnd: std::ptr::null_mut(),
                active: false,
            }
        }

        pub fn start_demo(&mut self, title: &str, fullscreen: bool) {
            self.stop_demo();
            ensure_decoder_worker();
            self.active = true;

            let class_name: Vec<u16> = "ClassroomDemoViewer\0".encode_utf16().collect();
            let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(demo_wnd_proc),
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

            let caption = if title.trim().is_empty() {
                "Демонстрация экрана учителя".to_string()
            } else {
                title.trim().to_string()
            };
            let wide_title: Vec<u16> = caption.encode_utf16().chain(Some(0)).collect();
            let (style, ex_style, x, y, w, h) = if fullscreen {
                let mon = list_monitors().into_iter().next().unwrap();
                (
                    WS_POPUP,
                    WS_EX_TOPMOST,
                    mon.left,
                    mon.top,
                    mon.width,
                    mon.height,
                )
            } else {
                (
                    WS_OVERLAPPEDWINDOW | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU,
                    0,
                    120,
                    80,
                    1120,
                    680,
                )
            };
            let hwnd = unsafe {
                CreateWindowExW(
                    ex_style,
                    class_name.as_ptr(),
                    wide_title.as_ptr(),
                    style,
                    x,
                    y,
                    w,
                    h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                )
            };
            if !hwnd.is_null() {
                cm_core::win_dpi::apply_exe_icon_to_hwnd(hwnd as isize);
                unsafe {
                    SetWindowTextW(hwnd, wide_title.as_ptr());
                    ShowWindow(hwnd, SW_SHOW);
                    if fullscreen {
                        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, 0);
                    }
                }
                self.hwnd = hwnd;
            }
        }

        pub fn update_frame(&mut self, jpeg_bytes: &[u8]) {
            if !self.active || self.hwnd.is_null() {
                return;
            }
            let mb = mailbox();
            if let Ok(mut guard) = mb.pending.lock() {
                *guard = Some((self.hwnd as isize, jpeg_bytes.to_vec()));
                mb.cv.notify_one();
            }
        }

        pub fn stop_demo(&mut self) {
            self.active = false;
            if let Ok(mut guard) = mailbox().pending.lock() {
                *guard = None;
            }
            if let Ok(mut g) = frame_slot().lock() {
                *g = None;
            }
            if !self.hwnd.is_null() {
                unsafe {
                    ShowWindow(self.hwnd, SW_HIDE);
                    DestroyWindow(self.hwnd);
                }
                self.hwnd = std::ptr::null_mut();
            }
        }
    }

    impl Drop for DemoViewerOverlay {
        fn drop(&mut self) {
            self.stop_demo();
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct DemoViewerOverlay;
    impl DemoViewerOverlay {
        pub fn new() -> Self { Self }
        pub fn start_demo(&mut self, _t: &str, _fs: bool) {}
        pub fn update_frame(&mut self, _j: &[u8]) {}
        pub fn stop_demo(&mut self) {}
    }
}

pub use imp::DemoViewerOverlay;
