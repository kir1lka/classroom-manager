//! Smooth double-buffered Win32 JPEG viewer for Teacher screen demonstration broadcast.

#[cfg(windows)]
mod imp {
    use cm_core::capture::list_monitors;
    use std::mem::size_of;
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, EndPaint, FillRect, InvalidateRect,
        SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HALFTONE, PAINTSTRUCT, SRCCOPY,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, RegisterClassW, SetWindowPos,
        SetWindowTextW, ShowWindow, HWND_TOPMOST, SW_HIDE, SW_SHOW, WM_CLOSE, WM_ERASEBKGND,
        WM_PAINT, WNDCLASSW, WS_CAPTION, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP,
        WS_SYSMENU, WS_THICKFRAME,
    };

    struct FrameBuf {
        bgra: Vec<u8>,
        width: i32,
        height: i32,
    }

    static LAST_FRAME: OnceLock<Mutex<Option<FrameBuf>>> = OnceLock::new();

    fn frame_slot() -> &'static Mutex<Option<FrameBuf>> {
        LAST_FRAME.get_or_init(|| Mutex::new(None))
    }

    unsafe extern "system" fn demo_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CLOSE => 0, // Prevent students from closing demo window
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut rc);
                let cw = (rc.right - rc.left).max(1);
                let ch = (rc.bottom - rc.top).max(1);
                let bg = CreateSolidBrush(0x0011_0805);
                FillRect(hdc, &rc, bg);
                windows_sys::Win32::Graphics::Gdi::DeleteObject(bg);

                if let Ok(guard) = frame_slot().lock() {
                    if let Some(fb) = guard.as_ref() {
                        let scale = (cw as f32 / fb.width as f32).min(ch as f32 / fb.height as f32);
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
                        SetStretchBltMode(hdc, HALFTONE);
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

            let caption = format!("● LIVE — {title}");
            let wide_title: Vec<u16> = caption.encode_utf16().chain(Some(0)).collect();
            let (style, ex_style, x, y, w, h) = if fullscreen {
                let mon = list_monitors().into_iter().next().unwrap();
                (WS_POPUP, WS_EX_TOPMOST, mon.left, mon.top, mon.width, mon.height)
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
            if let Ok(img) = image::load_from_memory_with_format(jpeg_bytes, image::ImageFormat::Jpeg) {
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
                if let Ok(mut g) = frame_slot().lock() {
                    *g = Some(FrameBuf {
                        bgra,
                        width: w as i32,
                        height: h as i32,
                    });
                }
                unsafe {
                    InvalidateRect(self.hwnd, std::ptr::null(), 0);
                }
            }
        }

        pub fn stop_demo(&mut self) {
            self.active = false;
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
