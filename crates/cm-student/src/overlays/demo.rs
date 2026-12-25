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
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush,
        DeleteDC, DeleteObject, EndPaint, FillRect, InvalidateRect, SelectObject,
        SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HBITMAP, HDC, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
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

    struct BackBuffer {
        mem_dc: HDC,
        bmp: HBITMAP,
        old_obj: HGDIOBJ,
        width: i32,
        height: i32,
    }

    impl BackBuffer {
        unsafe fn ensure(&mut self, hdc: HDC, w: i32, h: i32) -> bool {
            if !self.mem_dc.is_null() && !self.bmp.is_null() && self.width == w && self.height == h
            {
                return true;
            }
            self.release();
            let mem_dc = CreateCompatibleDC(hdc);
            if mem_dc.is_null() {
                return false;
            }
            let bmp = CreateCompatibleBitmap(hdc, w, h);
            if bmp.is_null() {
                DeleteDC(mem_dc);
                return false;
            }
            let old_obj = SelectObject(mem_dc, bmp as HGDIOBJ);
            self.mem_dc = mem_dc;
            self.bmp = bmp;
            self.old_obj = old_obj;
            self.width = w;
            self.height = h;
            true
        }

        unsafe fn release(&mut self) {
            if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                SelectObject(self.mem_dc, self.old_obj);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp as HGDIOBJ);
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
            }
            self.mem_dc = std::ptr::null_mut();
            self.bmp = std::ptr::null_mut();
            self.old_obj = std::ptr::null_mut();
            self.width = 0;
            self.height = 0;
        }
    }

    thread_local! {
        static TL_BACKBUF: std::cell::RefCell<BackBuffer> = std::cell::RefCell::new(BackBuffer {
            mem_dc: std::ptr::null_mut(),
            bmp: std::ptr::null_mut(),
            old_obj: std::ptr::null_mut(),
            width: 0,
            height: 0,
        });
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

                TL_BACKBUF.with(|cell| {
                    let mut bb = cell.borrow_mut();
                    let use_bb = bb.ensure(hdc, cw, ch);
                    let target_dc = if use_bb { bb.mem_dc } else { hdc };
                    let bg = CreateSolidBrush(0x0011_0805);

                    let drawn = if let Ok(guard) = frame_slot().lock() {
                        if let Some(fb) = guard.as_ref() {
                            let scale =
                                (cw as f32 / fb.width as f32).min(ch as f32 / fb.height as f32);
                            let dw = (fb.width as f32 * scale).round().max(1.0) as i32;
                            let dh = (fb.height as f32 * scale).round().max(1.0) as i32;
                            let dx = (cw - dw) / 2;
                            let dy = (ch - dh) / 2;

                            // Only fill letterbox strips outside the video rect
                            if dy > 0 {
                                let top_r = RECT { left: 0, top: 0, right: cw, bottom: dy };
                                let bot_r = RECT { left: 0, top: dy + dh, right: cw, bottom: ch };
                                FillRect(target_dc, &top_r, bg);
                                FillRect(target_dc, &bot_r, bg);
                            }
                            if dx > 0 {
                                let left_r = RECT { left: 0, top: dy, right: dx, bottom: dy + dh };
                                let right_r = RECT { left: dx + dw, top: dy, right: cw, bottom: dy + dh };
                                FillRect(target_dc, &left_r, bg);
                                FillRect(target_dc, &right_r, bg);
                            }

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
                            SetStretchBltMode(target_dc, COLORONCOLOR);
                            StretchDIBits(
                                target_dc,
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
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    if !drawn {
                        FillRect(target_dc, &rc, bg);
                    }
                    DeleteObject(bg);

                    if use_bb {
                        BitBlt(hdc, 0, 0, cw, ch, bb.mem_dc, 0, 0, SRCCOPY);
                    }
                });

                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub struct DemoViewerOverlay {
        hwnd: HWND,
        active: bool,
        fullscreen: bool,
    }

    unsafe impl Send for DemoViewerOverlay {}

    impl DemoViewerOverlay {
        pub fn new() -> Self {
            Self {
                hwnd: std::ptr::null_mut(),
                active: false,
                fullscreen: true,
            }
        }

        pub fn start_demo(&mut self, title: &str, fullscreen: bool) {
            ensure_decoder_worker();
            let caption = if title.trim().is_empty() {
                "Демонстрация экрана учителя".to_string()
            } else {
                title.trim().to_string()
            };
            let wide_title: Vec<u16> = caption.encode_utf16().chain(Some(0)).collect();

            // Idempotent when already running in the same mode — avoids window flash on duplicate DemoControl
            if self.active && !self.hwnd.is_null() && self.fullscreen == fullscreen {
                unsafe {
                    SetWindowTextW(self.hwnd, wide_title.as_ptr());
                }
                return;
            }

            self.stop_demo();
            self.active = true;
            self.fullscreen = fullscreen;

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
            TL_BACKBUF.with(|cell| unsafe {
                cell.borrow_mut().release();
            });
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
