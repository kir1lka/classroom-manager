#![cfg_attr(windows, windows_subsystem = "windows")]

use cm_core::config::{get_app_data_dir, load_config, save_config, StudentConfig};
use cm_core::security::{hash_password, verify_password};
use cm_core::updater::cleanup_old_executable;
use cm_core::version::APP_VERSION;
use cm_core::win_dpi::{acquire_single_instance, apply_exe_icon_to_hwnd, enable_per_monitor_dpi_v2};
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
use cm_student::client::{ClientEvent, StudentClient};
use cm_student::overlays::ban::ScreenLockOverlay;
use cm_student::overlays::demo::DemoViewerOverlay;
use cm_student::overlays::draw::StudentDrawOverlay;
use cm_student::overlays::pointer::TeacherPointerOverlay;
use cm_student::remote_input::set_local_input_blocked;
use cm_student::router::{CommandRouter, RouterEvent};
use cm_student::system_ops::execute_power_action;
use cm_student::tray::{TrayCallbackEvent, TrayController};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};
use wry::{WebContext, WebView, WebViewBuilder};

const STUDENT_HTML_TEMPLATE: &str = include_str!("../../../web/student/index.html");
const LIQUID_GLASS_CSS: &str = include_str!("../../../web/shared/liquid_glass.css");
const UI_KIT_JS: &str = include_str!("../../../web/shared/ui_kit.js");

fn build_student_html() -> String {
    STUDENT_HTML_TEMPLATE
        .replace("/*__LIQUID_GLASS_CSS__*/", LIQUID_GLASS_CSS)
        .replace("/*__UI_KIT_JS__*/", UI_KIT_JS)
}

#[derive(Debug)]
enum StudentEvent {
    StateChanged { state: String, detail: String },
    LockScreen { title: String, message: String, color: String },
    UnlockScreen,
    ShowMessage { title: String, text: String },
    PowerCountdown { action: String, delay: u32 },
    DemoControl { active: bool, title: String, fullscreen: bool },
    DemoFrame { jpeg: Vec<u8> },
    TeacherPointer { payload: Value },
    DrawEvent { payload: Value },
    OpenSettings,
    RequestExit,
    SelfUpdateExit,
    DialogIpc(Value),
}

enum DialogPurpose {
    Setup,
    PasswordForSettings,
    PasswordForExit,
    Settings,
    Message,
    Countdown,
}

struct ActiveDialog {
    purpose: DialogPurpose,
    init_payload: Value,
    window: Window,
    webview: WebView,
}

fn open_dialog(
    target: &EventLoopWindowTarget<StudentEvent>,
    web_ctx: &mut WebContext,
    proxy: tao::event_loop::EventLoopProxy<StudentEvent>,
    purpose: DialogPurpose,
    title: &str,
    w: f64,
    h: f64,
    init_payload: Value,
) -> Option<ActiveDialog> {
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(w, h))
        .with_resizable(false)
        .with_always_on_top(true)
        .build(target)
        .ok()?;

    #[cfg(windows)]
    apply_exe_icon_to_hwnd(window.hwnd() as isize);

    let html = build_student_html();
    let webview = WebViewBuilder::with_web_context(web_ctx)
        .with_html(html)
        .with_ipc_handler(move |req| {
            if let Ok(v) = serde_json::from_str::<Value>(req.body()) {
                let _ = proxy.send_event(StudentEvent::DialogIpc(v));
            }
        })
        .build(&window)
        .ok()?;

    Some(ActiveDialog {
        purpose,
        init_payload,
        window,
        webview,
    })
}

fn main() {
    enable_per_monitor_dpi_v2();
    cleanup_old_executable();

    let _guard = match acquire_single_instance("Local\\ClassroomManagerStudentAgent", None) {
        Some(g) => g,
        None => return,
    };

    let data_dir: PathBuf = get_app_data_dir("student");
    let config_path = data_dir.join("config.json");
    let mut config = load_config::<StudentConfig>(&config_path);
    let mut web_ctx = WebContext::new(Some(data_dir.join("webview2")));

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime failed");
    let _rt_guard = rt.enter();

    let event_loop = EventLoopBuilder::<StudentEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let needs_setup = !config.initialized || config.admin_password_hash.trim().is_empty();
    let mut current_state = if needs_setup {
        "UNCONFIGURED".to_string()
    } else {
        "DISCOVERING".to_string()
    };
    let mut current_detail = String::new();

    let proxy_router = proxy.clone();
    let router = CommandRouter::new(move |ev| {
        let mapped = match ev {
            RouterEvent::LockScreen { title, message, color } => {
                StudentEvent::LockScreen { title, message, color }
            }
            RouterEvent::UnlockScreen => StudentEvent::UnlockScreen,
            RouterEvent::ShowMessage { title, text } => StudentEvent::ShowMessage { title, text },
            RouterEvent::PowerCountdown { action, delay } => {
                StudentEvent::PowerCountdown { action, delay }
            }
            RouterEvent::SelfUpdateExit => StudentEvent::SelfUpdateExit,
        };
        let _ = proxy_router.send_event(mapped);
    });

    let proxy_client = proxy.clone();
    let client = Arc::new(StudentClient::new(
        config.clone(),
        config_path.clone(),
        router.clone(),
        move |ev| {
            let mapped = match ev {
                ClientEvent::StateChanged { state, detail } => {
                    StudentEvent::StateChanged { state, detail }
                }
                ClientEvent::DemoControl { active, title, fullscreen } => {
                    StudentEvent::DemoControl { active, title, fullscreen }
                }
                ClientEvent::DemoFrame { jpeg } => StudentEvent::DemoFrame { jpeg },
                ClientEvent::TeacherPointer { payload } => {
                    StudentEvent::TeacherPointer { payload }
                }
                ClientEvent::DrawEvent { payload } => StudentEvent::DrawEvent { payload },
            };
            let _ = proxy_client.send_event(mapped);
        },
    ));

    let proxy_tray = proxy.clone();
    let mut tray = TrayController::new(&config.hotkey, move |ev| match ev {
        TrayCallbackEvent::OpenSettings => {
            let _ = proxy_tray.send_event(StudentEvent::OpenSettings);
        }
        TrayCallbackEvent::RequestExit => {
            let _ = proxy_tray.send_event(StudentEvent::RequestExit);
        }
    });

    let mut pointer_overlay = TeacherPointerOverlay::new();
    let mut draw_overlay = StudentDrawOverlay::new();
    let mut ban_overlay = ScreenLockOverlay::new();
    let mut demo_overlay = DemoViewerOverlay::new();

    if !needs_setup {
        let _ = client.start();
    }

    let mut active_dialog: Option<ActiveDialog> = None;
    let mut started_client = !needs_setup;
    let mut startup_setup_opened = false;

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(16));

        match event {
            Event::NewEvents(StartCause::Init) => {
                if needs_setup && !startup_setup_opened {
                    startup_setup_opened = true;
                    let init = json!({
                        "mode": "setup",
                        "version": APP_VERSION,
                        "status": "Требуется настройка",
                        "config": config,
                    });
                    active_dialog = open_dialog(
                        target,
                        &mut web_ctx,
                        proxy.clone(),
                        DialogPurpose::Setup,
                        "Первичная настройка — Classroom Student",
                        680.0,
                        610.0,
                        init,
                    );
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                let _ = pointer_overlay.tick();
                let _ = draw_overlay.tick();
                ban_overlay.tick();
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if let Some(d) = active_dialog.take() {
                    let was_setup = matches!(d.purpose, DialogPurpose::Setup);
                    drop(d);
                    if was_setup && !started_client {
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(ev) => match ev {
                StudentEvent::StateChanged { state, detail } => {
                    current_state = state.clone();
                    current_detail = detail.clone();
                    tray.update_state(&state, &detail, &config.classroom_id);
                }
                StudentEvent::LockScreen { title, message, color } => {
                    ban_overlay.lock(&title, &message, &color);
                }
                StudentEvent::UnlockScreen => {
                    ban_overlay.unlock();
                }
                StudentEvent::DemoControl { active, title, fullscreen } => {
                    if active {
                        demo_overlay.start_demo(&title, fullscreen);
                    } else {
                        demo_overlay.stop_demo();
                    }
                }
                StudentEvent::DemoFrame { jpeg } => {
                    demo_overlay.update_frame(&jpeg);
                }
                StudentEvent::TeacherPointer { payload } => {
                    pointer_overlay.handle_event(&payload);
                }
                StudentEvent::DrawEvent { payload } => {
                    draw_overlay.handle_event(&payload);
                }
                StudentEvent::ShowMessage { title, text } => {
                    let init = json!({
                        "mode": "message",
                        "title": title,
                        "text": text,
                    });
                    active_dialog = open_dialog(
                        target,
                        &mut web_ctx,
                        proxy.clone(),
                        DialogPurpose::Message,
                        "Сообщение от учителя",
                        490.0,
                        310.0,
                        init,
                    );
                }
                StudentEvent::PowerCountdown { action, delay } => {
                    if action == "cancel" || delay == 0 {
                        if matches!(active_dialog.as_ref().map(|d| &d.purpose), Some(DialogPurpose::Countdown)) {
                            active_dialog = None;
                        }
                    } else {
                        let init = json!({
                            "mode": "countdown",
                            "powerAction": action,
                            "seconds": delay,
                        });
                        active_dialog = open_dialog(
                            target,
                            &mut web_ctx,
                            proxy.clone(),
                            DialogPurpose::Countdown,
                            "Питание компьютера — Classroom Manager",
                            480.0,
                            420.0,
                            init,
                        );
                    }
                }
                StudentEvent::OpenSettings => {
                    if let Some(d) = active_dialog.as_ref() {
                        d.window.set_focus();
                        return;
                    }
                    let init = json!({
                        "mode": "password",
                        "version": APP_VERSION,
                        "title": "Открыть настройки рабочего места",
                    });
                    active_dialog = open_dialog(
                        target,
                        &mut web_ctx,
                        proxy.clone(),
                        DialogPurpose::PasswordForSettings,
                        "Требуется пароль учителя",
                        460.0,
                        300.0,
                        init,
                    );
                }
                StudentEvent::RequestExit => {
                    if let Some(d) = active_dialog.as_ref() {
                        d.window.set_focus();
                        return;
                    }
                    let init = json!({
                        "mode": "password",
                        "version": APP_VERSION,
                        "title": "Остановить и закрыть агент ученика",
                    });
                    active_dialog = open_dialog(
                        target,
                        &mut web_ctx,
                        proxy.clone(),
                        DialogPurpose::PasswordForExit,
                        "Требуется пароль учителя",
                        460.0,
                        300.0,
                    init,
                    );
                }
                StudentEvent::SelfUpdateExit => {
                    set_local_input_blocked(false);
                    pointer_overlay.hide();
                    draw_overlay.clear_all();
                    ban_overlay.unlock();
                    demo_overlay.stop_demo();
                    client.stop();
                    std::process::exit(0);
                }
                StudentEvent::DialogIpc(msg) => {
                    let action = msg.get("action").and_then(|v| v.as_str()).unwrap_or("");
                    match action {
                        "ready" => {
                            if let Some(d) = active_dialog.as_ref() {
                                let js = format!(
                                    "window.__INIT_STUDENT_DIALOG__ && window.__INIT_STUDENT_DIALOG__({});",
                                    d.init_payload
                                );
                                let _ = d.webview.evaluate_script(&js);
                            }
                        }
                        "cancel" => {
                            if let Some(d) = active_dialog.take() {
                                let was_setup = matches!(d.purpose, DialogPurpose::Setup);
                                drop(d);
                                if was_setup && !started_client {
                                    *control_flow = ControlFlow::Exit;
                                }
                            }
                        }
                        "verify_password" => {
                            let pwd = msg.get("password").and_then(|v| v.as_str()).unwrap_or("");
                            let ok = verify_password(pwd, &config.admin_password_hash);
                            if !ok {
                                if let Some(d) = active_dialog.as_ref() {
                                    let _ = d.webview.evaluate_script(
                                        "window.__ON_AUTH_ERROR__ && window.__ON_AUTH_ERROR__('Неверный пароль. Проверьте раскладку и попробуйте снова.');"
                                    );
                                }
                                return;
                            }
                            let purpose = active_dialog.take().map(|d| d.purpose);
                            match purpose {
                                Some(DialogPurpose::PasswordForExit) => {
                                    set_local_input_blocked(false);
                                    pointer_overlay.hide();
                                    draw_overlay.clear_all();
                                    ban_overlay.unlock();
                                    demo_overlay.stop_demo();
                                    client.stop();
                                    *control_flow = ControlFlow::Exit;
                                }
                                Some(DialogPurpose::PasswordForSettings) => {
                                    let status = if current_detail.is_empty() {
                                        current_state.clone()
                                    } else {
                                        format!("{current_state} — {current_detail}")
                                    };
                                    let init = json!({
                                        "mode": "settings",
                                        "version": APP_VERSION,
                                        "status": status,
                                        "config": config,
                                    });
                                    active_dialog = open_dialog(
                                        target,
                                        &mut web_ctx,
                                        proxy.clone(),
                                        DialogPurpose::Settings,
                                        "Настройки рабочего места — Classroom Student",
                                        680.0,
                                        620.0,
                                        init,
                                    );
                                }
                                _ => {}
                            }
                        }
                        "save_settings" => {
                            let room = msg.get("classroom_id").and_then(|v| v.as_str()).unwrap_or("Cab-101").trim().to_string();
                            let secret = msg.get("class_secret").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let dname = msg.get("display_name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let manual = msg.get("manual_host").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let disc = msg.get("discovery_enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                            let hk = msg.get("hotkey").and_then(|v| v.as_str()).unwrap_or("Ctrl+Alt+Shift+M").trim().to_string();
                            let new_pwd = msg.get("new_password").and_then(|v| v.as_str()).unwrap_or("");

                            config.classroom_id = room;
                            config.class_secret = secret;
                            config.display_name = dname;
                            config.manual_host = manual;
                            config.discovery_enabled = disc;
                            config.hotkey = if hk.is_empty() { "Ctrl+Alt+Shift+M".to_string() } else { hk };
                            if !new_pwd.is_empty() {
                                if let Ok(h) = hash_password(new_pwd) {
                                    config.admin_password_hash = h;
                                }
                            }
                            config.initialized = true;
                            let _ = save_config(&config_path, &config);
                            tray.register_hotkey(&config.hotkey);
                            active_dialog = None;

                            if !started_client {
                                started_client = true;
                                client.update_config(config.clone());
                                let _ = client.start();
                            } else {
                                client.update_config(config.clone());
                            }
                        }
                        "unlock_local" => {
                            router.set_locked(false);
                            set_local_input_blocked(false);
                            pointer_overlay.hide();
                            draw_overlay.clear_all();
                            ban_overlay.unlock();
                            demo_overlay.stop_demo();
                            active_dialog = None;
                        }
                        "exit_agent" => {
                            set_local_input_blocked(false);
                            pointer_overlay.hide();
                            draw_overlay.clear_all();
                            ban_overlay.unlock();
                            demo_overlay.stop_demo();
                            client.stop();
                            active_dialog = None;
                            *control_flow = ControlFlow::Exit;
                        }
                        "power_execute" => {
                            let pa = msg.get("power_action").and_then(|v| v.as_str()).unwrap_or("shutdown").to_string();
                            active_dialog = None;
                            let _ = execute_power_action(&pa);
                        }
                        _ => {}
                    }
                }
            },
            Event::LoopDestroyed => {
                set_local_input_blocked(false);
                pointer_overlay.hide();
                draw_overlay.clear_all();
                ban_overlay.unlock();
                demo_overlay.stop_demo();
                client.stop();
            }
            _ => {}
        }
    });
}
