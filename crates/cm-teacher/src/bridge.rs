//! Localhost HTTP + binary WebSocket bridge connecting the Liquid Glass WebView2 UI
//! to `TeacherServer`, `ClassroomMCPServer`, native file pickers, and atomic self-updater.

use crate::mcp_server::ClassroomMCPServer;
use crate::server::{ServerEvent, TeacherServer};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::Router;
use cm_core::capture::list_monitors;
use cm_core::config::{save_config, TeacherConfig};
use cm_core::get_local_ipv4_addresses;
use cm_core::protocol::ScreenMode;
use cm_core::security::{generate_mcp_token, hash_password, verify_password};
use cm_core::updater::{check_latest_release, download_and_apply_update};
use cm_core::version::APP_VERSION;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

const INDEX_HTML: &str = include_str!("../../../web/teacher/index.html");
const LIQUID_GLASS_CSS: &str = include_str!("../../../web/shared/liquid_glass.css");
const UI_KIT_JS: &str = include_str!("../../../web/shared/ui_kit.js");
const TEACHER_CSS: &str = include_str!("../../../web/teacher/teacher.css");
const TEACHER_JS: &str = include_str!("../../../web/teacher/teacher.js");
const TEACHER_ICON_PNG: &[u8] = include_bytes!("../../../assets/teacher_icon.png");

#[derive(Debug, Clone)]
pub enum BridgeUiCommand {
    SetSysKeyHook { enabled: bool, client_id: String },
    ExitApp,
}

#[derive(Clone)]
pub struct BridgeState {
    pub server: Arc<TeacherServer>,
    pub mcp: Arc<Mutex<Option<Arc<ClassroomMCPServer>>>>,
    pub token: String,
    pub ui_tx: broadcast::Sender<String>,
    pub cmd_cb: Arc<dyn Fn(BridgeUiCommand) + Send + Sync>,
    pub mcp_activity_cb: Arc<dyn Fn(String) + Send + Sync>,
}

/// Convert `TeacherConfig` into a safe JSON payload for the frontend without `password_hash`.
pub fn config_public(c: &TeacherConfig) -> Value {
    let mut cfg = c.clone();
    cfg.ensure_classrooms();
    let rooms_json: Vec<Value> = cfg
        .classrooms
        .iter()
        .map(|r| json!({ "id": r.id, "name": r.id, "secret": r.secret }))
        .collect();
    let sort_mode = match cfg.grid_sort_mode.as_str() {
        "online" | "online_first" => "online",
        "custom" => "custom",
        "ip" | "ip_asc" => "ip",
        _ => "natural",
    };
    let card_scale = {
        let w = cfg.grid_card_width.clamp(220, 520);
        (((w - 220) as f64 / 300.0) * 100.0).round() as u64
    };
    let room_key = cfg.classroom_id.clone();
    let card_order = cfg
        .grid_custom_order
        .get(&room_key)
        .cloned()
        .unwrap_or_default();

    json!({
        "initialized": cfg.initialized,
        "remember_login": cfg.remember_login,
        "classroom_id": cfg.classroom_id,
        "class_secret": cfg.class_secret,
        "classrooms": rooms_json,
        "bind_host": cfg.bind_host,
        "tcp_port": cfg.tcp_port,
        "discovery_port": cfg.discovery_port,
        "discovery_enabled": cfg.discovery_enabled,
        "mcp_enabled": cfg.mcp_enabled,
        "mcp_port": cfg.mcp_port,
        "mcp_token": cfg.mcp_token,
        "theme": cfg.theme,
        "sort_mode": sort_mode,
        "card_scale": card_scale,
        "card_order": card_order,
        "sidebar_width": cfg.sidebar_width.clamp(248, 380),
        "sidebar_collapsed": cfg.sidebar_collapsed,
        "power_countdown_seconds": cfg.power_countdown_seconds,
        "thumb_fps": cfg.thumb_fps,
        "live_fps": cfg.live_fps,
        "thumb_width": cfg.thumb_width,
        "live_width": cfg.live_width,
        "live_quality": cfg.live_quality,
        "demo_fps": cfg.demo_fps,
        "demo_width": cfg.demo_width,
        "demo_quality": cfg.demo_quality,
        "demo_fullscreen": cfg.demo_fullscreen,
        "demo_monitor": cfg.demo_monitor,
        "demo_title": cfg.demo_title,
        "pointer_color": cfg.pointer_color,
        "pointer_label": cfg.pointer_label,
        "draw_color": cfg.draw_color,
        "draw_fade_seconds": cfg.draw_fade_seconds,
        "draw_width": cfg.draw_width,
        "lock_title": cfg.lock_title,
        "lock_message": cfg.lock_message,
        "lock_color": cfg.lock_color,
        "auto_update_check": cfg.auto_check_updates,
        "saved_commands": cfg.saved_commands,
    })
}

pub async fn start_bridge(
    state: BridgeState,
) -> anyhow::Result<(u16, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/liquid_glass.css", get(serve_lg_css))
        .route("/ui_kit.js", get(serve_ui_js))
        .route("/teacher.css", get(serve_teacher_css))
        .route("/teacher.js", get(serve_teacher_js))
        .route("/icon.png", get(serve_icon))
        .route("/ws", get(ws_handler))
        .route("/api/rpc", post(rpc_handler))
        .with_state(state);

    let jh = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok((port, jh))
}

async fn serve_index() -> Response {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        INDEX_HTML,
    )
        .into_response()
}
async fn serve_lg_css() -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        LIQUID_GLASS_CSS,
    )
        .into_response()
}
async fn serve_ui_js() -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        UI_KIT_JS,
    )
        .into_response()
}
async fn serve_teacher_css() -> Response {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        TEACHER_CSS,
    )
        .into_response()
}
async fn serve_teacher_js() -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        TEACHER_JS,
    )
        .into_response()
}
async fn serve_icon() -> Response {
    ([(header::CONTENT_TYPE, "image/png")], TEACHER_ICON_PNG).into_response()
}

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
}

async fn ws_handler(
    State(st): State<BridgeState>,
    Query(q): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if q.token.as_deref() != Some(st.token.as_str()) {
        return (StatusCode::UNAUTHORIZED, "Invalid token").into_response();
    }
    ws.on_upgrade(move |socket| handle_ws_client(socket, st))
}

async fn handle_ws_client(socket: WebSocket, st: BridgeState) {
    let (mut sender, mut receiver) = socket.split();
    let mut srv_rx = st.server.events.subscribe();
    let mut ui_rx = st.ui_tx.subscribe();

    let send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                Ok(ev) = srv_rx.recv() => {
                    match ev {
                        ServerEvent::ScreenFrame { client_id, jpeg, .. } => {
                            let cid_bytes = client_id.as_bytes();
                            if cid_bytes.len() <= 255 {
                                let mut buf = Vec::with_capacity(2 + cid_bytes.len() + jpeg.len());
                                buf.push(0x01);
                                buf.push(cid_bytes.len() as u8);
                                buf.extend_from_slice(cid_bytes);
                                buf.extend_from_slice(&jpeg);
                                if sender.send(Message::Binary(buf)).await.is_err() {
                                    break;
                                }
                            }
                        }
                        ServerEvent::ClientConnected(s) => {
                            let txt = json!({ "type": "client_connected", "student": s }).to_string();
                            if sender.send(Message::Text(txt)).await.is_err() { break; }
                        }
                        ServerEvent::ClientUpdated(s) => {
                            let txt = json!({ "type": "client_updated", "student": s }).to_string();
                            if sender.send(Message::Text(txt)).await.is_err() { break; }
                        }
                        ServerEvent::ClientDisconnected { client_id } => {
                            let txt = json!({ "type": "client_disconnected", "client_id": client_id }).to_string();
                            if sender.send(Message::Text(txt)).await.is_err() { break; }
                        }
                        ServerEvent::Log(line) => {
                            let txt = json!({ "type": "log", "line": line }).to_string();
                            if sender.send(Message::Text(txt)).await.is_err() { break; }
                        }
                    }
                }
                Ok(json_txt) = ui_rx.recv() => {
                    if sender.send(Message::Text(json_txt)).await.is_err() { break; }
                }
                else => break,
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        match kind {
            "remote_input" => {
                if let (Some(cid), Some(payload)) = (
                    v.get("client_id").and_then(|x| x.as_str()),
                    v.get("payload"),
                ) {
                    st.server.send_remote_input(cid, payload).await;
                }
            }
            "screen_control" => {
                if let Some(cid) = v.get("client_id").and_then(|x| x.as_str()) {
                    let mode_u = v.get("mode").and_then(|x| x.as_u64()).unwrap_or(1) as u8;
                    let mode = match mode_u {
                        0 => ScreenMode::Off,
                        2 => ScreenMode::Live,
                        _ => ScreenMode::Thumb,
                    };
                    let fps = v.get("fps").and_then(|x| x.as_f64()).unwrap_or(1.0);
                    let width = v.get("width").and_then(|x| x.as_u64()).unwrap_or(480) as u32;
                    let quality = v.get("quality").and_then(|x| x.as_u64()).unwrap_or(72) as u8;
                    let monitor = v.get("monitor").and_then(|x| x.as_i64()).unwrap_or(1) as i32;
                    let fast = v.get("fast").and_then(|x| x.as_bool()).unwrap_or(false);
                    let _ = st
                        .server
                        .set_screen_mode(cid, mode, fps, width, quality, monitor, fast)
                        .await;
                }
            }
            "sys_key_hook" => {
                let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
                let client_id = v
                    .get("client_id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                (st.cmd_cb)(BridgeUiCommand::SetSysKeyHook { enabled, client_id });
            }
            _ => {}
        }
    }
    send_task.abort();
}

async fn rpc_handler(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let provided = headers
        .get("x-cm-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if provided != st.token {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "Invalid session token" })),
        )
            .into_response();
    }

    let method = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
    match dispatch_rpc(&st, method, &body).await {
        Ok(val) => (StatusCode::OK, Json(val)).into_response(),
        Err(err) => (
            StatusCode::OK,
            Json(json!({ "ok": false, "error": err })),
        )
            .into_response(),
    }
}

fn str_vec(body: &Value, key: &str) -> Vec<String> {
    body.get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

async fn dispatch_rpc(st: &BridgeState, method: &str, body: &Value) -> Result<Value, String> {
    let srv = &st.server;
    match method {
        "get_bootstrap" => {
            let (cfg_pub, initialized, remember) = {
                let c = srv.config.read().await;
                (config_public(&c), c.initialized, c.remember_login)
            };
            let mcp_port = st
                .mcp
                .lock()
                .unwrap()
                .as_ref()
                .map(|m| m.bound_port())
                .unwrap_or(0);
            let students = srv.list_snapshots(None).await;
            Ok(json!({
                "ok": true,
                "version": APP_VERSION,
                "initialized": initialized,
                "remember_login": remember,
                "local_ips": get_local_ipv4_addresses(),
                "cert_fingerprint": srv.cert_fingerprint(),
                "bound_port": srv.bound_port(),
                "mcp_port": mcp_port,
                "demo_active": srv.is_demo_active().await,
                "demo_targets": srv.demo_target_ids().await,
                "config_public": cfg_pub,
                "students": students,
            }))
        }
        "setup_init" => {
            let pw = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let room = body
                .get("classroom_id")
                .and_then(|v| v.as_str())
                .unwrap_or("Cab-101")
                .trim();
            let psk = body
                .get("class_secret")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let remember = body
                .get("remember_login")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if pw.len() < 4 {
                return Err("Пароль должен быть не короче 4 символов".into());
            }
            if room.is_empty() || psk.len() < 4 {
                return Err("Укажите ID кабинета и ключ класса (от 4 символов)".into());
            }
            let hash = hash_password(pw).map_err(|e| e.to_string())?;
            let cfg_pub = {
                let mut c = srv.config.write().await;
                c.initialized = true;
                c.password_hash = hash;
                c.remember_login = remember;
                c.classroom_id = room.to_string();
                c.class_secret = psk.to_string();
                c.classrooms.clear();
                c.ensure_classrooms();
                if c.mcp_token.trim().is_empty() {
                    c.mcp_token = generate_mcp_token();
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "login" => {
            let pw = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let remember = body.get("remember_login").and_then(|v| v.as_bool());
            let cfg_pub = {
                let mut c = srv.config.write().await;
                if !verify_password(pw, &c.password_hash) {
                    return Err("Неверный пароль учителя".into());
                }
                if let Some(rem) = remember {
                    c.remember_login = rem;
                    let _ = save_config(&srv.config_path, &*c);
                }
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "logout" => {
            let mut c = srv.config.write().await;
            c.remember_login = false;
            let _ = save_config(&srv.config_path, &*c);
            Ok(json!({ "ok": true }))
        }
        "change_password" => {
            let new_pw = body.get("new_password").and_then(|v| v.as_str()).unwrap_or("");
            if new_pw.len() < 4 {
                return Err("Новый пароль должен быть не короче 4 символов".into());
            }
            let hash = hash_password(new_pw).map_err(|e| e.to_string())?;
            let mut c = srv.config.write().await;
            c.password_hash = hash;
            save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
        }
        "save_settings" => {
            let Some(patch) = body.get("patch").and_then(|v| v.as_object()) else {
                return Err("Missing patch object".into());
            };
            let (need_restart, cfg_pub) = {
                let mut c = srv.config.write().await;
                let prev_tcp = c.tcp_port;
                let prev_udp = c.discovery_port;
                let prev_bind = c.bind_host.clone();

                if let Some(v) = patch.get("theme").and_then(|x| x.as_str()) {
                    c.theme = if v == "light" { "light".into() } else { "dark".into() };
                }
                if let Some(v) = patch.get("sort_mode").and_then(|x| x.as_str()) {
                    c.grid_sort_mode = match v {
                        "online" => "online_first".into(),
                        "custom" => "custom".into(),
                        "ip" => "ip_asc".into(),
                        _ => "natural_asc".into(),
                    };
                }
                if let Some(v) = patch.get("card_scale").and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|n| n.round() as u64))) {
                    c.grid_card_width = if v <= 3 {
                        match v {
                            0 => 240,
                            1 => 326,
                            2 => 420,
                            _ => 520,
                        }
                    } else {
                        let t = (v.min(100) as f64) / 100.0;
                        (220.0 + t * 300.0).round() as u32
                    };
                }
                if let Some(arr) = patch.get("card_order").and_then(|x| x.as_array()) {
                    let room = c.classroom_id.clone();
                    let ids: Vec<String> = arr
                        .iter()
                        .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                        .collect();
                    c.grid_custom_order.insert(room, ids);
                }
                if let Some(v) = patch.get("pointer_color").and_then(|x| x.as_str()) {
                    c.pointer_color = v.to_string();
                }
                if let Some(v) = patch.get("pointer_label").and_then(|x| x.as_str()) {
                    c.pointer_label = v.to_string();
                }
                if let Some(v) = patch.get("draw_color").and_then(|x| x.as_str()) {
                    c.draw_color = v.to_string();
                }
                if let Some(v) = patch.get("draw_fade_seconds").and_then(|x| x.as_f64()) {
                    c.draw_fade_seconds = v.clamp(0.5, 10.0);
                }
                if let Some(v) = patch.get("draw_width").and_then(|x| x.as_u64()) {
                    c.draw_width = v.clamp(2, 16) as u32;
                }
                if let Some(v) = patch.get("lock_title").and_then(|x| x.as_str()) {
                    c.lock_title = v.to_string();
                }
                if let Some(v) = patch.get("lock_message").and_then(|x| x.as_str()) {
                    c.lock_message = v.to_string();
                }
                if let Some(v) = patch.get("lock_color").and_then(|x| x.as_str()) {
                    c.lock_color = v.to_string();
                }
                if let Some(v) = patch.get("sidebar_width").and_then(|x| x.as_u64()) {
                    c.sidebar_width = (v as u32).clamp(248, 380);
                }
                if let Some(v) = patch.get("sidebar_collapsed").and_then(|x| x.as_bool()) {
                    c.sidebar_collapsed = v;
                }
                if let Some(v) = patch.get("live_fps").and_then(|x| x.as_f64()) {
                    c.live_fps = v.clamp(5.0, 60.0);
                }
                if let Some(v) = patch.get("live_width").and_then(|x| x.as_u64()) {
                    c.live_width = if v == 0 { 0 } else { v.clamp(640, 3840) as u32 };
                }
                if let Some(v) = patch.get("live_quality").and_then(|x| x.as_u64()) {
                    c.live_quality = v.clamp(40, 96) as u8;
                }
                if let Some(v) = patch.get("demo_fps").and_then(|x| x.as_f64()) {
                    c.demo_fps = v.clamp(1.0, 60.0);
                }
                if let Some(v) = patch.get("demo_width").and_then(|x| x.as_u64()) {
                    c.demo_width = if v == 0 { 0 } else { v.clamp(640, 3840) as u32 };
                }
                if let Some(v) = patch.get("demo_quality").and_then(|x| x.as_u64()) {
                    c.demo_quality = v.clamp(40, 96) as u8;
                }
                if let Some(arr) = patch.get("saved_commands").and_then(|x| x.as_array()) {
                    let parsed: Vec<cm_core::config::SavedCommand> = arr
                        .iter()
                        .filter_map(|item| serde_json::from_value(item.clone()).ok())
                        .collect();
                    c.saved_commands = parsed;
                }
                if let Some(v) = patch.get("power_countdown_seconds").and_then(|x| x.as_u64()) {
                    c.power_countdown_seconds = v.clamp(0, 120) as u32;
                }
                if let Some(v) = patch.get("tcp_port").and_then(|x| x.as_u64()) {
                    if v >= 1024 && v <= 65535 {
                        c.tcp_port = v as u16;
                    }
                }
                if let Some(v) = patch.get("discovery_port").and_then(|x| x.as_u64()) {
                    if v >= 1024 && v <= 65535 {
                        c.discovery_port = v as u16;
                    }
                }
                if let Some(v) = patch.get("remember_login").and_then(|x| x.as_bool()) {
                    c.remember_login = v;
                }
                if let Some(v) = patch.get("auto_update_check").and_then(|x| x.as_bool()) {
                    c.auto_check_updates = v;
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                let restart =
                    prev_tcp != c.tcp_port || prev_udp != c.discovery_port || prev_bind != c.bind_host;
                (restart, config_public(&c))
            };
            if need_restart {
                srv.restart_network().await.map_err(|e| e.to_string())?;
            }
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "switch_room" => {
            let rid = body.get("classroom_id").and_then(|v| v.as_str()).unwrap_or("");
            let cfg_pub = {
                let mut c = srv.config.write().await;
                if !c.set_active_classroom(rid) {
                    return Err("Кабинет не найден".into());
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "add_room" => {
            let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
            let secret = body.get("secret").and_then(|v| v.as_str()).unwrap_or("").trim();
            if id.is_empty() || secret.len() < 4 {
                return Err("Нужен ID кабинета и ключ от 4 символов".into());
            }
            let cfg_pub = {
                let mut c = srv.config.write().await;
                c.add_or_update_classroom(id, secret);
                c.set_active_classroom(id);
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "remove_room" => {
            let id = body.get("classroom_id").and_then(|v| v.as_str()).unwrap_or("");
            let cfg_pub = {
                let mut c = srv.config.write().await;
                if !c.remove_classroom(id) {
                    return Err("Нельзя удалить последний кабинет".into());
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "cycle_monitor" => {
            let cid = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
            let nxt = srv
                .cycle_student_monitor(cid)
                .await
                .ok_or_else(|| "У этого ПК один экран или он офлайн".to_string())?;
            Ok(json!({ "ok": true, "active_monitor": nxt }))
        }
        "rename_student" => {
            let cid = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
            let name = body
                .get("display_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let mut c = srv.config.write().await;
            if let Some(ks) = c.known_students.get_mut(cid) {
                ks.display_name = name;
            }
            save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
        }
        "remove_known_student" => {
            let cid = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
            let mut c = srv.config.write().await;
            c.known_students.remove(cid);
            c.student_preferred_monitors.remove(cid);
            save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true }))
        }
        "save_command" => {
            let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let script = body.get("script").and_then(|v| v.as_str()).unwrap_or("").trim();
            let prev_name = body.get("prev_name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() || script.is_empty() {
                return Err("Укажите название и текст команды".into());
            }
            let cfg_pub = {
                let mut c = srv.config.write().await;
                let match_target = if !prev_name.is_empty() { prev_name } else { name };
                if let Some(existing) = c
                    .saved_commands
                    .iter_mut()
                    .find(|cmd| cmd.name.trim().eq_ignore_ascii_case(match_target))
                {
                    existing.name = name.to_string();
                    existing.script = script.to_string();
                } else if let Some(existing) = c
                    .saved_commands
                    .iter_mut()
                    .find(|cmd| cmd.name.trim().eq_ignore_ascii_case(name))
                {
                    existing.name = name.to_string();
                    existing.script = script.to_string();
                } else {
                    c.saved_commands.push(cm_core::config::SavedCommand {
                        name: name.to_string(),
                        script: script.to_string(),
                    });
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "delete_command" => {
            let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() {
                return Err("Не указано имя команды".into());
            }
            let cfg_pub = {
                let mut c = srv.config.write().await;
                c.saved_commands
                    .retain(|cmd| !cmd.name.trim().eq_ignore_ascii_case(name));
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                config_public(&c)
            };
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "lock_students" => {
            let ids = str_vec(body, "client_ids");
            let mut results = HashMap::new();
            for cid in ids {
                results.insert(cid.clone(), srv.lock_screen(&cid, None, None, None).await);
            }
            Ok(json!({ "ok": true, "results": results }))
        }
        "unlock_students" => {
            let ids = str_vec(body, "client_ids");
            let mut results = HashMap::new();
            for cid in ids {
                results.insert(cid.clone(), srv.unlock_screen(&cid).await);
            }
            Ok(json!({ "ok": true, "results": results }))
        }
        "send_message" => {
            let ids = str_vec(body, "client_ids");
            let title = body
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Сообщение от учителя");
            let text = body.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let res = srv
                .broadcast_command(
                    "SHOW_MESSAGE",
                    json!({ "title": title, "text": text }),
                    Some(ids),
                    10.0,
                )
                .await;
            Ok(json!({ "ok": true, "results": res }))
        }
        "run_powershell" => {
            let ids = str_vec(body, "client_ids");
            let script = body.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = body.get("timeout").and_then(|v| v.as_f64()).unwrap_or(30.0);
            let res = srv
                .broadcast_command(
                    "POWERSHELL",
                    json!({ "script": script, "timeout": timeout }),
                    Some(ids),
                    timeout + 5.0,
                )
                .await;
            Ok(json!({ "ok": true, "results": res }))
        }
        "ping_student" => {
            let cid = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
            let result = srv.ping_client(cid).await;
            Ok(json!({ "ok": true, "result": result }))
        }
        "get_system_info" => {
            let cid = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
            let result = srv
                .send_command(cid, "GET_SYSTEM_INFO", json!({}), 10.0)
                .await;
            Ok(json!({ "ok": true, "result": result }))
        }
        "power_action" => {
            let ids = str_vec(body, "client_ids");
            let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("reboot");
            let delay = body.get("delay").and_then(|v| v.as_u64()).map(|d| d as u32);
            let mut results = HashMap::new();
            for cid in ids {
                results.insert(cid.clone(), srv.power_action(&cid, action, delay).await);
            }
            Ok(json!({ "ok": true, "results": results }))
        }
        "set_restrictions" => {
            let ids = str_vec(body, "client_ids");
            let enabled = body.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut results = HashMap::new();
            for cid in ids {
                results.insert(cid.clone(), srv.set_student_restrictions(&cid, enabled).await);
            }
            Ok(json!({ "ok": true, "results": results }))
        }
        "pick_files" => {
            let files = tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("Выберите файлы для отправки")
                    .pick_files()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect::<Vec<_>>()
            })
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true, "paths": files }))
        }
        "send_files" => {
            let paths = str_vec(body, "paths");
            let ids = str_vec(body, "client_ids");
            let dest_dir = body
                .get("dest_dir")
                .and_then(|v| v.as_str())
                .unwrap_or("@desktop")
                .to_string();
            let overwrite = body
                .get("overwrite")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let open_after = body
                .get("open_after")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut combined = HashMap::new();
            for p in paths {
                let res = srv
                    .broadcast_file(
                        PathBuf::from(p),
                        dest_dir.clone(),
                        overwrite,
                        open_after,
                        Some(ids.clone()),
                    )
                    .await;
                for (cid, val) in res {
                    combined.insert(cid, val);
                }
            }
            Ok(json!({ "ok": true, "results": combined }))
        }
        "list_teacher_monitors" => Ok(json!({ "ok": true, "monitors": list_monitors() })),
        "start_demo" => {
            let fps = body.get("fps").and_then(|v| v.as_f64());
            let width = body.get("width").and_then(|v| v.as_u64()).map(|x| x as u32);
            let quality = body.get("quality").and_then(|v| v.as_u64()).map(|x| x as u8);
            let fullscreen = body.get("fullscreen").and_then(|v| v.as_bool());
            let monitor = body.get("monitor").and_then(|v| v.as_i64()).map(|x| x as i32);
            let target_ids = match body.get("target_ids") {
                Some(Value::Array(arr)) => Some(
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                        .collect(),
                ),
                _ => None,
            };
            {
                let mut c = srv.config.write().await;
                if let Some(f) = fps { c.demo_fps = f.clamp(1.0, 60.0); }
                if let Some(w) = width { c.demo_width = if w == 0 { 0 } else { w.clamp(640, 3840) }; }
                if let Some(q) = quality { c.demo_quality = q.clamp(40, 96); }
                if let Some(fs) = fullscreen { c.demo_fullscreen = fs; }
                if let Some(m) = monitor { c.demo_monitor = m; }
                let _ = save_config(&srv.config_path, &*c);
            }
            srv.start_demo_broadcast(fps, width, quality, fullscreen, None, monitor, target_ids)
                .await;
            Ok(json!({ "ok": true }))
        }
        "stop_demo" => {
            srv.stop_demo_broadcast().await;
            Ok(json!({ "ok": true }))
        }
        "set_mcp_enabled" => {
            let enabled = body.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let (port, tok, cfg_pub) = {
                let mut c = srv.config.write().await;
                c.mcp_enabled = enabled;
                if c.mcp_token.trim().is_empty() {
                    c.mcp_token = generate_mcp_token();
                }
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                (c.mcp_port, c.mcp_token.clone(), config_public(&c))
            };
            let old = st.mcp.lock().unwrap().take();
            if let Some(m) = old {
                m.stop();
            }
            let mut bound = 0u16;
            if enabled {
                let cb = st.mcp_activity_cb.clone();
                let new_mcp = Arc::new(ClassroomMCPServer::new(srv.clone(), port, tok, move |l| cb(l)));
                bound = new_mcp.start().await.map_err(|e| e.to_string())?;
                *st.mcp.lock().unwrap() = Some(new_mcp);
            }
            Ok(json!({ "ok": true, "mcp_port": bound, "config_public": cfg_pub }))
        }
        "regenerate_mcp_token" => {
            let (new_tok, port, cfg_pub) = {
                let mut c = srv.config.write().await;
                let tok = generate_mcp_token();
                c.mcp_token = tok.clone();
                save_config(&srv.config_path, &*c).map_err(|e| e.to_string())?;
                (tok, c.mcp_port, config_public(&c))
            };
            let old = st.mcp.lock().unwrap().take();
            if let Some(m) = old {
                m.stop();
            }
            let cb = st.mcp_activity_cb.clone();
            let new_mcp = Arc::new(ClassroomMCPServer::new(srv.clone(), port, new_tok, move |l| cb(l)));
            let _ = new_mcp.start().await;
            *st.mcp.lock().unwrap() = Some(new_mcp);
            Ok(json!({ "ok": true, "config_public": cfg_pub }))
        }
        "check_updates" => {
            let res = tokio::task::spawn_blocking(|| check_latest_release(APP_VERSION))
                .await
                .map_err(|e| e.to_string())?;
            let release_json = res.release.map(|r| {
                let teacher_url = r
                    .assets
                    .get("ClassroomTeacher.exe")
                    .cloned()
                    .unwrap_or_default();
                let student_url = r
                    .assets
                    .get("ClassroomStudent.exe")
                    .cloned()
                    .unwrap_or_default();
                json!({
                    "tag_name": r.tag,
                    "version": r.version,
                    "notes": r.notes,
                    "html_url": r.html_url,
                    "teacher_url": teacher_url,
                    "student_url": student_url,
                })
            });
            Ok(json!({
                "ok": true,
                "has_update": res.has_update,
                "current_version": res.current_version,
                "release": release_json,
                "error": res.error,
            }))
        }
        "apply_teacher_update" => {
            let url = body
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if url.trim().is_empty() {
                return Err("Ссылка на ClassroomTeacher.exe отсутствует".into());
            }
            let apply = tokio::task::spawn_blocking(move || {
                download_and_apply_update(&url, true, true, |_, _| {})
            })
            .await
            .map_err(|e| e.to_string())?;
            if !apply.ok {
                return Err(apply.error);
            }
            if apply.needs_exit {
                let cb = st.cmd_cb.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    cb(BridgeUiCommand::ExitApp);
                });
            }
            Ok(json!({ "ok": true, "detail": apply.detail }))
        }
        "update_students" => {
            let url = body.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ids = str_vec(body, "client_ids");
            if url.trim().is_empty() {
                return Err("Ссылка на ClassroomStudent.exe отсутствует".into());
            }
            let mut results = HashMap::new();
            for cid in ids {
                results.insert(cid.clone(), srv.trigger_student_update(&cid, &url).await);
            }
            Ok(json!({ "ok": true, "results": results }))
        }
        _ => Err(format!("Неизвестный метод RPC: {method}")),
    }
}
