//! Asyncio-equivalent Tokio TLS client for the Student agent with simultaneous multi-teacher support.

use crate::discovery::{resolve_teacher_candidates, DiscoveredEndpoint};
use crate::file_transfer::FileTransferReceiver;
use crate::remote_input::{handle_remote_input, release_all_pressed_keys, set_local_input_blocked};
use crate::router::CommandRouter;
use crate::system_ops::get_active_window_title;
use cm_core::capture::{capture_screen_jpeg, list_monitors};
use cm_core::config::{save_config, StudentConfig};
use cm_core::protocol::{
    decode_json, pack_screen_frame, read_frame, send_json, send_raw, unpack_file_chunk,
    MessageType, ScreenMode,
};
use cm_core::security::{compute_session_hmac, create_client_tls_config};
use cm_core::version::APP_VERSION;
use rustls_pki_types::ServerName;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tokio_rustls::TlsConnector;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum ClientEvent {
    StateChanged { state: String, detail: String },
    DemoControl { active: bool, title: String, fullscreen: bool },
    DemoFrame { jpeg: Vec<u8> },
    TeacherPointer { payload: Value },
    DrawEvent { payload: Value },
}

struct StreamState {
    mode: ScreenMode,
    fps: f64,
    width: u32,
    quality: u8,
    monitor: i32,
    fast: bool,
}

impl Default for StreamState {
    fn default() -> Self {
        Self {
            mode: ScreenMode::Off,
            fps: 1.0,
            width: 480,
            quality: 72,
            monitor: 1,
            fast: false,
        }
    }
}

pub struct StudentClient {
    config: Arc<Mutex<StudentConfig>>,
    config_path: PathBuf,
    router: CommandRouter,
    event_cb: Arc<dyn Fn(ClientEvent) + Send + Sync>,
    pub client_id: String,
    running: Arc<AtomicBool>,
    wakeup: Arc<Notify>,
    connected_teachers: Arc<Mutex<HashMap<(String, u16), String>>>,
    connected_fps: Arc<Mutex<HashMap<String, (String, u16)>>>,
    active_tasks: Arc<Mutex<HashMap<(String, u16), tokio::task::JoinHandle<()>>>>,
}

impl StudentClient {
    pub fn new(
        config: StudentConfig,
        config_path: PathBuf,
        router: CommandRouter,
        event_cb: impl Fn(ClientEvent) + Send + Sync + 'static,
    ) -> Self {
        let client_id = load_or_create_client_id(&config_path.parent().unwrap_or(Path::new(".")).join("client_id.txt"));
        Self {
            config: Arc::new(Mutex::new(config)),
            config_path,
            router,
            event_cb: Arc::new(event_cb),
            client_id,
            running: Arc::new(AtomicBool::new(false)),
            wakeup: Arc::new(Notify::new()),
            connected_teachers: Arc::new(Mutex::new(HashMap::new())),
            connected_fps: Arc::new(Mutex::new(HashMap::new())),
            active_tasks: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn update_config(&self, cfg: StudentConfig) {
        if let Ok(mut g) = self.config.lock() {
            *g = cfg;
        }
        self.trigger_reconnect();
    }

    pub fn trigger_reconnect(&self) {
        // Cancel existing loops so new settings take effect immediately
        if let Ok(mut tasks) = self.active_tasks.lock() {
            for (_k, h) in tasks.drain() {
                h.abort();
            }
        }
        if let Ok(mut ct) = self.connected_teachers.lock() {
            ct.clear();
        }
        if let Ok(mut cf) = self.connected_fps.lock() {
            cf.clear();
        }
        self.wakeup.notify_waiters();
    }

    pub fn connected_count(&self) -> usize {
        self.connected_teachers.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn start(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        self.running.store(true, Ordering::SeqCst);
        let me = self.clone();
        tokio::spawn(async move {
            me.discovery_supervisor().await;
        })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Ok(mut tasks) = self.active_tasks.lock() {
            for (_k, h) in tasks.drain() {
                h.abort();
            }
        }
        self.wakeup.notify_waiters();
    }

    fn emit_state(&self, state: &str, detail: &str) {
        (self.event_cb)(ClientEvent::StateChanged {
            state: state.to_string(),
            detail: detail.to_string(),
        });
    }

    fn refresh_connected_state(&self) {
        let count = self.connected_teachers.lock().map(|g| g.len()).unwrap_or(0);
        if count == 0 {
            self.emit_state("DISCOVERING", "Поиск учителя в сети...");
        } else if count == 1 {
            let label = self
                .connected_teachers
                .lock()
                .ok()
                .and_then(|g| g.values().next().cloned())
                .unwrap_or_default();
            self.emit_state("CONNECTED", &format!("На связи: {label}"));
        } else {
            self.emit_state("CONNECTED", &format!("На связи с {count} учителями"));
        }
    }

    async fn discovery_supervisor(self: Arc<Self>) {
        while self.running.load(Ordering::SeqCst) {
            let cfg_snap = self.config.lock().unwrap().clone();
            if cfg_snap.classroom_id.trim().is_empty() || cfg_snap.class_secret.trim().is_empty() {
                self.emit_state("UNCONFIGURED", "Не указан ID кабинета или ключ класса");
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    _ = self.wakeup.notified() => {}
                }
                continue;
            }

            if self.connected_count() == 0 {
                self.emit_state("DISCOVERING", "Поиск учителя в LAN...");
            }

            let candidates = resolve_teacher_candidates(&cfg_snap).await;
            for ep in candidates {
                if !self.running.load(Ordering::SeqCst) {
                    break;
                }
                let key = (ep.host.clone(), ep.port);
                // Clean finished tasks
                {
                    let mut tasks = self.active_tasks.lock().unwrap();
                    tasks.retain(|_, h| !h.is_finished());
                    if tasks.contains_key(&key) {
                        continue;
                    }
                    // Skip if same teacher cert fingerprint already connected via another NIC
                    if !ep.cert_fingerprint.is_empty() {
                        let fps = self.connected_fps.lock().unwrap();
                        if fps.contains_key(&ep.cert_fingerprint.to_uppercase()) {
                            continue;
                        }
                    }
                    let me = self.clone();
                    let ep_clone = ep.clone();
                    let jh = tokio::spawn(async move {
                        let _ = me.run_teacher_session(ep_clone).await;
                    });
                    tasks.insert(key, jh);
                }
            }

            let sleep_ms = if self.connected_count() > 0 { 4500 } else { 2000 };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {}
                _ = self.wakeup.notified() => {}
            }
        }
    }

    async fn run_teacher_session(self: Arc<Self>, ep: DiscoveredEndpoint) {
        let key = (ep.host.clone(), ep.port);
        let cfg_snap = self.config.lock().unwrap().clone();
        let addr = format!("{}:{}", ep.host, ep.port);

        let tcp = match tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(&addr)).await {
            Ok(Ok(s)) => s,
            _ => return,
        };
        let _ = tcp.set_nodelay(true);

        let (tls_cfg, observed_fp) = create_client_tls_config(Some(&cfg_snap.pinned_fingerprint));
        let connector = TlsConnector::from(tls_cfg);
        let server_name = ServerName::try_from("localhost")
            .unwrap_or_else(|_| ServerName::IpAddress(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST).into()));

        let tls_stream = match tokio::time::timeout(Duration::from_secs(6), connector.connect(server_name, tcp)).await {
            Ok(Ok(s)) => s,
            _ => return,
        };

        let peer_fp = observed_fp.lock().map(|g| g.clone()).unwrap_or_default().to_uppercase();
        if !peer_fp.is_empty() {
            let mut fps = self.connected_fps.lock().unwrap();
            if fps.contains_key(&peer_fp) {
                return;
            }
            fps.insert(peer_fp.clone(), key.clone());
        }

        let (mut reader, writer_raw) = tokio::io::split(tls_stream);
        let writer = Arc::new(AsyncMutex::new(writer_raw));

        // 1. Challenge-response authentication
        let challenge_frame = match tokio::time::timeout(Duration::from_secs(8), read_frame(&mut reader)).await {
            Ok(Ok((MessageType::AuthChallenge, data))) => decode_json(&data).ok(),
            _ => None,
        };
        let Some(challenge) = challenge_frame else {
            self.cleanup_teacher_registration(&key, &peer_fp);
            return;
        };
        let nonce = challenge.get("nonce").and_then(|v| v.as_str()).unwrap_or("");
        let server_host_name = challenge
            .get("server_name")
            .and_then(|v| v.as_str())
            .unwrap_or(&ep.server_name)
            .to_string();

        let monitors = list_monitors();
        let (screen_w, screen_h) = monitors
            .first()
            .map(|m| (m.width, m.height))
            .unwrap_or((1920, 1080));
        let hmac_hex = compute_session_hmac(&cfg_snap.class_secret, &cfg_snap.classroom_id, nonce);

        {
            let mut w = writer.lock().await;
            if send_json(
                &mut *w,
                MessageType::AuthResponse,
                &json!({
                    "hmac": hmac_hex,
                    "classroom_id": cfg_snap.classroom_id,
                    "client_id": self.client_id,
                    "hostname": cm_core::get_hostname(),
                    "display_name": cfg_snap.display_name,
                    "username": cm_core::get_username(),
                    "os_info": cm_core::get_os_info(),
                    "app_version": APP_VERSION,
                    "screen_width": screen_w,
                    "screen_height": screen_h,
                    "monitors": monitors,
                }),
            )
            .await
            .is_err()
            {
                self.cleanup_teacher_registration(&key, &peer_fp);
                return;
            }
        }

        let auth_res = match tokio::time::timeout(Duration::from_secs(8), read_frame(&mut reader)).await {
            Ok(Ok((MessageType::AuthResult, data))) => decode_json(&data).ok(),
            _ => None,
        };
        let Some(res) = auth_res else {
            self.cleanup_teacher_registration(&key, &peer_fp);
            return;
        };
        if !res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let reason = res
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("Доступ запрещён");
            if self.connected_count() == 0 {
                self.emit_state("AUTH_ERROR", reason);
            }
            self.cleanup_teacher_registration(&key, &peer_fp);
            tokio::time::sleep(Duration::from_secs(3)).await;
            return;
        }

        // Persist last known teacher server for Tier 3 fallback
        {
            let mut changed = false;
            if let Ok(mut cfg_mut) = self.config.lock() {
                if cfg_mut.last_server_host != ep.host {
                    cfg_mut.last_server_host = ep.host.clone();
                    changed = true;
                }
                if !server_host_name.is_empty() && cfg_mut.last_server_name != server_host_name {
                    cfg_mut.last_server_name = server_host_name.clone();
                    changed = true;
                }
                if cfg_mut.last_server_port != ep.port {
                    cfg_mut.last_server_port = ep.port;
                    changed = true;
                }
                if changed {
                    let _ = save_config(&self.config_path, &*cfg_mut);
                }
            }
        }

        let label = format!(
            "{} ({}:{})",
            if server_host_name.is_empty() { &ep.host } else { &server_host_name },
            ep.host,
            ep.port
        );
        self.connected_teachers.lock().unwrap().insert(key.clone(), label);
        self.refresh_connected_state();

        // Spawn heartbeat + screen streaming tasks
        let stream_state = Arc::new(Mutex::new(StreamState::default()));
        let stream_notify = Arc::new(Notify::new());

        let hb_writer = writer.clone();
        let hb_running = self.running.clone();
        let hb_router = self.router.clone();
        let hb_task = tokio::spawn(async move {
            while hb_running.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_secs(8)).await;
                let win_title = tokio::task::spawn_blocking(get_active_window_title)
                    .await
                    .unwrap_or_default();
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                let mut w = hb_writer.lock().await;
                if send_json(
                    &mut *w,
                    MessageType::Heartbeat,
                    &json!({
                        "ts": ts,
                        "locked": hb_router.is_locked(),
                        "active_window": win_title,
                    }),
                )
                .await
                .is_err()
                {
                    break;
                }
            }
        });

        let st_writer = writer.clone();
        let st_running = self.running.clone();
        let st_state = stream_state.clone();
        let st_notify = stream_notify.clone();
        let (frame_tx, mut frame_rx) =
            tokio::sync::watch::channel::<Option<(u16, u16, ScreenMode, Arc<Vec<u8>>)>>(None);
        let cap_running = self.running.clone();
        let cap_alive = Arc::new(AtomicBool::new(true));
        let cap_alive_thread = cap_alive.clone();
        let cap_state = stream_state.clone();
        let _cap_thread = std::thread::Builder::new()
            .name("cm-student-capture".to_string())
            .spawn(move || {
                while cap_running.load(Ordering::SeqCst) && cap_alive_thread.load(Ordering::Relaxed)
                {
                    let (mode, fps, width, quality, monitor, fast) = {
                        let g = cap_state.lock().unwrap();
                        (g.mode, g.fps, g.width, g.quality, g.monitor, g.fast)
                    };
                    if mode == ScreenMode::Off {
                        std::thread::sleep(Duration::from_millis(40));
                        continue;
                    }
                    let t0 = Instant::now();
                    let (ow, oh, jpeg) = capture_screen_jpeg(width, quality, monitor, fast);
                    let _ = frame_tx.send(Some((ow, oh, mode, Arc::new(jpeg))));
                    let interval =
                        Duration::from_secs_f64((1.0 / fps.clamp(0.2, 60.0)).max(0.001));
                    while cap_running.load(Ordering::SeqCst)
                        && cap_alive_thread.load(Ordering::Relaxed)
                        && t0.elapsed() < interval
                    {
                        let rem = interval.saturating_sub(t0.elapsed());
                        std::thread::sleep(rem.min(Duration::from_millis(8)));
                    }
                }
            });
        let stream_task = tokio::spawn(async move {
            while st_running.load(Ordering::SeqCst) {
                if frame_rx.changed().await.is_err() {
                    break;
                }
                let latest = frame_rx.borrow_and_update().clone();
                if let Some((ow, oh, mode, jpeg)) = latest {
                    let payload = pack_screen_frame(ow, oh, mode, &jpeg);
                    let mut w = st_writer.lock().await;
                    if send_raw(&mut *w, MessageType::ScreenFrame, &payload)
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
            cap_alive.store(false, Ordering::SeqCst);
            let _ = st_state;
            let _ = st_notify;
        });

        let mut file_receiver = FileTransferReceiver::new();
        let mut demo_owned = false;
        let mut input_blocked_owned = false;
        let mut pointer_owned = false;
        let mut draw_owned = false;

        while self.running.load(Ordering::SeqCst) {
            let Ok((mtype, data)) = read_frame(&mut reader).await else {
                break;
            };
            match mtype {
                MessageType::HeartbeatAck => {}
                MessageType::CmdRequest => {
                    if let Ok(req) = decode_json(&data) {
                        let req_id = req.get("request_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let command = req.get("command").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
                        let router = self.router.clone();
                        let w_clone = writer.clone();
                        tokio::spawn(async move {
                            let result = router.dispatch(&command, &params).await;
                            let resp = json!({
                                "request_id": req_id,
                                "ok": result.get("ok").and_then(|v| v.as_bool()).unwrap_or(false),
                                "data": result.get("data").cloned().unwrap_or_else(|| json!({})),
                                "error": result.get("error").and_then(|v| v.as_str()).unwrap_or(""),
                            });
                            let mut w = w_clone.lock().await;
                            let _ = send_json(&mut *w, MessageType::CmdResponse, &resp).await;
                        });
                    }
                }
                MessageType::ScreenControl => {
                    if let Ok(ctrl) = decode_json(&data) {
                        let mode_raw = ctrl.get("mode").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                        let mode = ScreenMode::try_from(mode_raw).unwrap_or(ScreenMode::Off);
                        let fps = ctrl.get("fps").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.2, 60.0);
                        let width = ctrl.get("width").and_then(|v| v.as_u64()).unwrap_or(480) as u32;
                        let quality = ctrl.get("quality").and_then(|v| v.as_u64()).unwrap_or(72) as u8;
                        let monitor = ctrl.get("monitor").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                        let fast = ctrl.get("fast").and_then(|v| v.as_bool()).unwrap_or(fps >= 24.0);
                        {
                            let mut g = stream_state.lock().unwrap();
                            g.mode = mode;
                            g.fps = fps;
                            g.width = width;
                            g.quality = quality;
                            g.monitor = monitor;
                            g.fast = fast;
                        }
                        stream_notify.notify_waiters();
                    }
                }
                MessageType::RemoteInput => {
                    if let Ok(inp) = decode_json(&data) {
                        let ev = inp.get("event").and_then(|v| v.as_str()).unwrap_or("");
                        match ev {
                            "pointer_move" | "pointer_click" | "pointer_hide" => {
                                pointer_owned = ev != "pointer_hide";
                                (self.event_cb)(ClientEvent::TeacherPointer { payload: inp });
                            }
                            "draw_start" | "draw_move" | "draw_end" | "draw_clear" => {
                                draw_owned = ev != "draw_clear";
                                (self.event_cb)(ClientEvent::DrawEvent { payload: inp });
                            }
                            _ => {
                                if ev == "input_block" {
                                    input_blocked_owned = inp
                                        .get("enabled")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(false);
                                }
                                let _ = tokio::task::spawn_blocking(move || handle_remote_input(&inp)).await;
                            }
                        }
                    }
                }
                MessageType::FileStart => {
                    if let Ok(meta) = decode_json(&data) {
                        if let Some(err) = file_receiver.start_transfer(&meta) {
                            let mut w = writer.lock().await;
                            let _ = send_json(&mut *w, MessageType::FileResult, &err).await;
                        }
                    }
                }
                MessageType::FileChunk => {
                    if let Ok((tid, chunk)) = unpack_file_chunk(&data) {
                        file_receiver.write_chunk(&tid, chunk);
                    }
                }
                MessageType::FileEnd => {
                    if let Ok(meta) = decode_json(&data) {
                        let tid = meta.get("transfer_id").and_then(|v| v.as_str()).unwrap_or("");
                        let res = file_receiver.finish_transfer(tid);
                        let mut w = writer.lock().await;
                        let _ = send_json(&mut *w, MessageType::FileResult, &res).await;
                    }
                }
                MessageType::DemoControl => {
                    if let Ok(ctrl) = decode_json(&data) {
                        let active = ctrl.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
                        let title = ctrl
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Демонстрация экрана учителя")
                            .to_string();
                        let fullscreen = ctrl.get("fullscreen").and_then(|v| v.as_bool()).unwrap_or(true);
                        demo_owned = active;
                        (self.event_cb)(ClientEvent::DemoControl {
                            active,
                            title,
                            fullscreen,
                        });
                    }
                }
                MessageType::DemoFrame => {
                    (self.event_cb)(ClientEvent::DemoFrame { jpeg: data });
                }
                _ => {}
            }
        }

        // Clean up session state safely on disconnect
        release_all_pressed_keys();
        if input_blocked_owned && !self.router.is_locked() {
            set_local_input_blocked(false);
        }
        if pointer_owned {
            (self.event_cb)(ClientEvent::TeacherPointer {
                payload: json!({ "event": "pointer_hide" }),
            });
        }
        if draw_owned {
            (self.event_cb)(ClientEvent::DrawEvent {
                payload: json!({ "event": "draw_clear" }),
            });
        }
        if demo_owned {
            (self.event_cb)(ClientEvent::DemoControl {
                active: false,
                title: String::new(),
                fullscreen: true,
            });
        }
        file_receiver.cleanup_all();
        hb_task.abort();
        stream_task.abort();
        self.cleanup_teacher_registration(&key, &peer_fp);
    }

    fn cleanup_teacher_registration(&self, key: &(String, u16), peer_fp: &str) {
        if let Ok(mut ct) = self.connected_teachers.lock() {
            ct.remove(key);
        }
        if !peer_fp.is_empty() {
            if let Ok(mut fps) = self.connected_fps.lock() {
                if fps.get(peer_fp) == Some(key) {
                    fps.remove(peer_fp);
                }
            }
        }
        self.refresh_connected_state();
    }
}

fn load_or_create_client_id(path: &Path) -> String {
    if let Ok(existing) = fs::read_to_string(path) {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let id = Uuid::new_v4().to_string();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, &id);
    id
}
