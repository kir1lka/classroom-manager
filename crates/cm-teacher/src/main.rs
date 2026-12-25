#![cfg_attr(windows, windows_subsystem = "windows")]

use cm_core::config::{get_app_data_dir, load_config, save_config, TeacherConfig};
use cm_core::security::generate_mcp_token;
use cm_core::updater::cleanup_old_executable;
use cm_core::version::APP_VERSION;
use cm_core::win_dpi::{acquire_single_instance, apply_exe_icon_to_hwnd, enable_per_monitor_dpi_v2};
use cm_teacher::bridge::{start_bridge, BridgeState, BridgeUiCommand};
use cm_teacher::mcp_server::ClassroomMCPServer;
use cm_teacher::server::TeacherServer;
use cm_teacher::sys_key_hook::TeacherSystemKeyHook;
use serde_json::json;
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use tokio::sync::broadcast;
use wry::{DragDropEvent, WebContext, WebViewBuilder};

#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

#[cfg(windows)]
fn is_window_really_foreground(target_hwnd: isize) -> bool {
    if target_hwnd == 0 {
        return false;
    }
    unsafe {
        let fg = windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        !fg.is_null()
            && ((fg as isize) == target_hwnd
                || windows_sys::Win32::UI::WindowsAndMessaging::IsChild(target_hwnd as _, fg) != 0)
    }
}

#[cfg(not(windows))]
fn is_window_really_foreground(_target_hwnd: isize) -> bool {
    true
}

#[derive(Debug)]
enum AppEvent {
    SetSysKeyHook { enabled: bool, client_id: String },
    ExitApp,
}

fn main() {
    enable_per_monitor_dpi_v2();
    cleanup_old_executable();

    let win_title = format!("Classroom Manager — Учитель v{APP_VERSION}");
    let _guard = match acquire_single_instance(
        "Local\\ClassroomManagerTeacherApp",
        Some("Classroom Manager"),
    ) {
        Some(g) => g,
        None => return,
    };

    let data_dir = get_app_data_dir("teacher");
    let config_path = data_dir.join("config.json");
    let mut config = load_config::<TeacherConfig>(&config_path);
    config.ensure_classrooms();
    if config.mcp_token.trim().is_empty() {
        config.mcp_token = generate_mcp_token();
        let _ = save_config(&config_path, &config);
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to start Tokio runtime");

    let server = TeacherServer::new(config.clone(), config_path, data_dir.clone());
    let (ui_tx, _ui_rx) = broadcast::channel::<String>(128);

    let mcp_slot: Arc<Mutex<Option<Arc<ClassroomMCPServer>>>> = Arc::new(Mutex::new(None));
    let mcp_ui_tx = ui_tx.clone();
    let mcp_activity_cb: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |line: String| {
        let _ = mcp_ui_tx.send(json!({ "type": "mcp_activity", "line": line }).to_string());
    });

    let srv_start = server.clone();
    let mcp_slot_start = mcp_slot.clone();
    let mcp_cb_start = mcp_activity_cb.clone();
    let start_mcp = config.mcp_enabled;
    let mcp_port = config.mcp_port;
    let mcp_token = config.mcp_token.clone();

    rt.block_on(async move {
        let _ = srv_start.start().await;
        if start_mcp {
            let mcp = Arc::new(ClassroomMCPServer::new(
                srv_start.clone(),
                mcp_port,
                mcp_token,
                move |line| mcp_cb_start(line),
            ));
            if mcp.start().await.is_ok() {
                *mcp_slot_start.lock().unwrap() = Some(mcp);
            }
        }
    });

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let session_token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );

    let proxy_cmd = proxy.clone();
    let bridge_state = BridgeState {
        server: server.clone(),
        mcp: mcp_slot.clone(),
        token: session_token.clone(),
        ui_tx: ui_tx.clone(),
        cmd_cb: Arc::new(move |cmd| match cmd {
            BridgeUiCommand::SetSysKeyHook { enabled, client_id } => {
                let _ = proxy_cmd.send_event(AppEvent::SetSysKeyHook { enabled, client_id });
            }
            BridgeUiCommand::ExitApp => {
                let _ = proxy_cmd.send_event(AppEvent::ExitApp);
            }
        }),
        mcp_activity_cb,
    };

    let (bridge_port, _bridge_jh) = rt
        .block_on(start_bridge(bridge_state))
        .expect("Failed to start local UI bridge");

    let window = WindowBuilder::new()
        .with_title(&win_title)
        .with_inner_size(LogicalSize::new(1380.0, 860.0))
        .with_min_inner_size(LogicalSize::new(1020.0, 660.0))
        .build(&event_loop)
        .expect("Failed to create Teacher window");

    #[cfg(windows)]
    let teacher_hwnd: isize = window.hwnd() as isize;
    #[cfg(not(windows))]
    let teacher_hwnd: isize = 0;

    apply_exe_icon_to_hwnd(teacher_hwnd);

    let active_hook_cid: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let hook_cid_cb = active_hook_cid.clone();
    let hook_srv = server.clone();
    let hook_handle = rt.handle().clone();
    let mut sys_hook = TeacherSystemKeyHook::new(move |payload| {
        let cid = hook_cid_cb.lock().map(|g| g.clone()).unwrap_or_default();
        if !cid.is_empty() {
            let s = hook_srv.clone();
            hook_handle.spawn(async move {
                s.send_remote_input(&cid, &payload).await;
            });
        }
    });

    let mut web_ctx = WebContext::new(Some(data_dir.join("webview2")));
    let url = format!("http://127.0.0.1:{bridge_port}/?token={session_token}");
    let dnd_tx = ui_tx.clone();

    let mut wb = WebViewBuilder::with_web_context(&mut web_ctx)
        .with_url(&url)
        .with_hotkeys_zoom(false)
        .with_drag_drop_handler(move |ev| {
            if let DragDropEvent::Drop { paths, .. } = ev {
                let list: Vec<String> = paths
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                if !list.is_empty() {
                    let _ = dnd_tx.send(
                        json!({ "type": "files_dropped", "paths": list }).to_string(),
                    );
                }
            }
            false
        });
    #[cfg(windows)]
    {
        wb = wb.with_browser_accelerator_keys(false);
    }
    let _webview = wb.build(&window).expect("Failed to build WebView2 UI");

    let focus_tx = ui_tx.clone();
    let shutdown_srv = server.clone();
    let shutdown_rt = rt.handle().clone();
    let shutdown_mcp = mcp_slot.clone();

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event: WindowEvent::Focused(focused), .. } => {
                if !focused {
                    // Clicking inside the WebView2 child HWND triggers parent Focused(false) on Windows.
                    // Only deactivate system-key hook when foreground truly left our window!
                    if !is_window_really_foreground(teacher_hwnd) {
                        sys_hook.set_active(false, 0);
                        *active_hook_cid.lock().unwrap() = String::new();
                        let _ = focus_tx.send(json!({ "type": "window_focus", "focused": false }).to_string());
                    }
                } else {
                    let _ = focus_tx.send(json!({ "type": "window_focus", "focused": true }).to_string());
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                sys_hook.set_active(false, 0);
                *active_hook_cid.lock().unwrap() = String::new();
                if let Some(m) = shutdown_mcp.lock().unwrap().take() {
                    m.stop();
                }
                let srv = shutdown_srv.clone();
                let _ = shutdown_rt.block_on(async move {
                    srv.stop().await;
                });
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(ev) => match ev {
                AppEvent::SetSysKeyHook { enabled, client_id } => {
                    if enabled && !client_id.is_empty() {
                        *active_hook_cid.lock().unwrap() = client_id;
                        sys_hook.set_active(true, teacher_hwnd);
                    } else {
                        *active_hook_cid.lock().unwrap() = String::new();
                        sys_hook.set_active(false, 0);
                    }
                }
                AppEvent::ExitApp => {
                    sys_hook.set_active(false, 0);
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
