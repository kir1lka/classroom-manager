#![cfg_attr(windows, windows_subsystem = "windows")]

mod ops;

use cm_core::config::get_app_data_dir;
use cm_core::version::APP_VERSION;
use cm_core::win_dpi::{apply_exe_icon_to_hwnd, enable_per_monitor_dpi_v2};
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
use ops::{default_install_dir, open_external_url, perform_install, run_diagnostics, InstallOptions};
use serde_json::{json, Value};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};

const INSTALLER_HTML: &str = include_str!("../../../web/installer/index.html");
const LIQUID_GLASS_CSS: &str = include_str!("../../../web/shared/liquid_glass.css");
const UI_KIT_JS: &str = include_str!("../../../web/shared/ui_kit.js");
const TEACHER_ICON_PNG: &[u8] = include_bytes!("../../../assets/teacher_icon.png");
const STUDENT_ICON_PNG: &[u8] = include_bytes!("../../../assets/student_icon.png");

fn build_html() -> String {
    use base64::Engine;
    let teacher_b64 = base64::engine::general_purpose::STANDARD.encode(TEACHER_ICON_PNG);
    let student_b64 = base64::engine::general_purpose::STANDARD.encode(STUDENT_ICON_PNG);
    INSTALLER_HTML
        .replace("/*__LIQUID_GLASS_CSS__*/", LIQUID_GLASS_CSS)
        .replace("/*__UI_KIT_JS__*/", UI_KIT_JS)
        .replace("__TEACHER_ICON_PNG__", &teacher_b64)
        .replace("__STUDENT_ICON_PNG__", &student_b64)
}

#[derive(Debug)]
enum SetupEvent {
    Ipc(Value),
    PushJs(Value),
}

fn main() {
    enable_per_monitor_dpi_v2();

    let event_loop = EventLoopBuilder::<SetupEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title(&format!("Установщик — Classroom Manager v{APP_VERSION}"))
        .with_inner_size(LogicalSize::new(1080.0, 780.0))
        .with_min_inner_size(LogicalSize::new(880.0, 620.0))
        .build(&event_loop)
        .expect("Failed to create installer window");

    #[cfg(windows)]
    apply_exe_icon_to_hwnd(window.hwnd() as isize);

    let web_data = get_app_data_dir("installer").join("webview2");
    let mut web_ctx = WebContext::new(Some(web_data));

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::with_web_context(&mut web_ctx)
        .with_html(build_html())
        .with_ipc_handler(move |req| {
            if let Ok(v) = serde_json::from_str::<Value>(req.body()) {
                let _ = ipc_proxy.send_event(SetupEvent::Ipc(v));
            }
        })
        .build(&window)
        .expect("Failed to build installer WebView2");

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(SetupEvent::PushJs(payload)) => {
                let js = format!("window.__cmInstallerEvent && window.__cmInstallerEvent({payload});");
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(SetupEvent::Ipc(msg)) => {
                let action = msg.get("action").and_then(|v| v.as_str()).unwrap_or("");
                match action {
                    "ready" => {
                        let init = json!({
                            "type": "init",
                            "version": APP_VERSION,
                            "default_dir": default_install_dir(),
                        });
                        let js = format!("window.__cmInstallerEvent && window.__cmInstallerEvent({init});");
                        let _ = webview.evaluate_script(&js);
                    }
                    "pick_dir" => {
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                let _ = p.send_event(SetupEvent::PushJs(json!({
                                    "type": "dir_picked",
                                    "path": dir.to_string_lossy(),
                                })));
                            }
                        });
                    }
                    "open_url" => {
                        if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                            open_external_url(u);
                        }
                    }
                    "run_diagnostics" => {
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let text = run_diagnostics();
                            let _ = p.send_event(SetupEvent::PushJs(json!({
                                "type": "diagnostics",
                                "text": text,
                            })));
                        });
                    }
                    "start_install" => {
                        if let Ok(opts) = serde_json::from_value::<InstallOptions>(msg) {
                            let p = proxy.clone();
                            std::thread::spawn(move || {
                                let p_prog = p.clone();
                                let res = perform_install(opts, move |step, percent, log| {
                                    let _ = p_prog.send_event(SetupEvent::PushJs(json!({
                                        "type": "progress",
                                        "step": step,
                                        "percent": percent,
                                        "log": log,
                                    })));
                                });
                                match res {
                                    Ok(()) => {
                                        let _ = p.send_event(SetupEvent::PushJs(json!({ "type": "done" })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(SetupEvent::PushJs(json!({
                                            "type": "error",
                                            "message": err,
                                        })));
                                    }
                                }
                            });
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    });
}
