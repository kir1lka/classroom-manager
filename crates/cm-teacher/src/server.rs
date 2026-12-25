//! Central TLS 1.2/1.3 Teacher server, UDP `CLRMGR1` discovery responder,
//! session registry, file streamer, and selective Teacher screen demo broadcaster.

use cm_core::capture::{capture_screen_jpeg, MonitorInfo};
use cm_core::config::{save_config, KnownStudent, TeacherConfig};
use cm_core::protocol::{
    decode_discovery_packet, decode_json, encode_discovery_packet, pack_file_chunk, read_frame,
    send_json, send_raw, unpack_screen_frame, MessageType, ScreenMode, PROTOCOL_VERSION,
};
use cm_core::security::{
    compute_discovery_tag, create_server_tls_config, ensure_tls_certificate, generate_nonce,
    verify_session_hmac,
};
use futures_util::future::join_all;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{broadcast, oneshot, Mutex as AsyncMutex, RwLock};
use tokio_rustls::TlsAcceptor;
use uuid::Uuid;

const AUTH_TIMEOUT_SEC: u64 = 8;
const FILE_CHUNK_SIZE: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct StudentSnapshot {
    pub client_id: String,
    pub hostname: String,
    pub display_name: String,
    pub label: String,
    pub username: String,
    pub os_info: String,
    pub ip: String,
    pub classroom_id: String,
    pub app_version: String,
    pub screen_width: i32,
    pub screen_height: i32,
    pub monitors: Vec<MonitorInfo>,
    pub active_monitor: i32,
    pub online: bool,
    pub locked: bool,
    pub active_window: String,
    pub last_ping_ms: Option<f64>,
}

pub struct SessionRuntime {
    pub active_monitor: i32,
    pub locked: bool,
    pub active_window: String,
    pub last_ping_ms: Option<f64>,
    pub screen_mode: ScreenMode,
}

pub struct StudentSession {
    pub client_id: String,
    pub hostname: String,
    pub display_name: String,
    pub username: String,
    pub os_info: String,
    pub ip: String,
    pub classroom_id: String,
    pub app_version: String,
    pub screen_width: i32,
    pub screen_height: i32,
    pub monitors: Vec<MonitorInfo>,
    pub runtime: Mutex<SessionRuntime>,
    pub writer: Arc<AsyncMutex<tokio::io::WriteHalf<tokio_rustls::server::TlsStream<TcpStream>>>>,
    pub demo_sending: AtomicBool,
    pub pending_requests: Mutex<HashMap<String, oneshot::Sender<Value>>>,
    pub pending_transfers: Mutex<HashMap<String, oneshot::Sender<Value>>>,
    pub shutdown_tx: Mutex<Option<oneshot::Sender<()>>>,
}

impl StudentSession {
    pub fn label(&self) -> String {
        if !self.display_name.trim().is_empty() {
            self.display_name.trim().to_string()
        } else {
            self.hostname.clone()
        }
    }

    pub fn snapshot(&self) -> StudentSnapshot {
        let rt = self.runtime.lock().unwrap();
        StudentSnapshot {
            client_id: self.client_id.clone(),
            hostname: self.hostname.clone(),
            display_name: self.display_name.clone(),
            label: self.label(),
            username: self.username.clone(),
            os_info: self.os_info.clone(),
            ip: self.ip.clone(),
            classroom_id: self.classroom_id.clone(),
            app_version: self.app_version.clone(),
            screen_width: self.screen_width,
            screen_height: self.screen_height,
            monitors: self.monitors.clone(),
            active_monitor: rt.active_monitor,
            online: true,
            locked: rt.locked,
            active_window: rt.active_window.clone(),
            last_ping_ms: rt.last_ping_ms,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ServerEvent {
    ClientConnected(StudentSnapshot),
    ClientUpdated(StudentSnapshot),
    ClientDisconnected { client_id: String },
    ScreenFrame {
        client_id: String,
        mode: ScreenMode,
        width: u16,
        height: u16,
        jpeg: Arc<Vec<u8>>,
    },
    Log(String),
}

struct DemoState {
    active: bool,
    fullscreen: bool,
    title: String,
    monitor: i32,
    fps: f64,
    width: u32,
    quality: u8,
    target_ids: Option<HashSet<String>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            active: false,
            fullscreen: true,
            title: "Демонстрация экрана учителя".to_string(),
            monitor: 1,
            fps: 30.0,
            width: 1920,
            quality: 88,
            target_ids: None,
            task: None,
        }
    }
}

pub struct TeacherServer {
    pub config: Arc<RwLock<TeacherConfig>>,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
    pub clients: Arc<RwLock<HashMap<String, Arc<StudentSession>>>>,
    pub events: broadcast::Sender<ServerEvent>,
    cert_fingerprint: Arc<Mutex<String>>,
    bound_port: Arc<Mutex<u16>>,
    running: Arc<AtomicBool>,
    accept_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    disc_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    demo: Arc<AsyncMutex<DemoState>>,
}

impl TeacherServer {
    pub fn new(config: TeacherConfig, config_path: PathBuf, data_dir: PathBuf) -> Arc<Self> {
        let (tx, _rx) = broadcast::channel(256);
        Arc::new(Self {
            config: Arc::new(RwLock::new(config)),
            config_path,
            data_dir,
            clients: Arc::new(RwLock::new(HashMap::new())),
            events: tx,
            cert_fingerprint: Arc::new(Mutex::new(String::new())),
            bound_port: Arc::new(Mutex::new(0)),
            running: Arc::new(AtomicBool::new(false)),
            accept_task: Mutex::new(None),
            disc_task: Mutex::new(None),
            demo: Arc::new(AsyncMutex::new(DemoState::default())),
        })
    }

    pub fn cert_fingerprint(&self) -> String {
        self.cert_fingerprint.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn bound_port(&self) -> u16 {
        self.bound_port.lock().map(|g| *g).unwrap_or(0)
    }

    pub fn log_line(&self, line: impl Into<String>) {
        let s = line.into();
        let _ = self.events.send(ServerEvent::Log(s));
    }

    pub async fn start(self: &Arc<Self>) -> anyhow::Result<()> {
        if self.running.load(Ordering::SeqCst) {
            return Ok(());
        }
        let cert_path = self.data_dir.join("certs").join("teacher_cert.pem");
        let key_path = self.data_dir.join("certs").join("teacher_key.pem");
        let fp = ensure_tls_certificate(&cert_path, &key_path, None)?;
        *self.cert_fingerprint.lock().unwrap() = fp.clone();

        let tls_cfg = create_server_tls_config(&cert_path, &key_path)?;
        let acceptor = TlsAcceptor::from(tls_cfg);

        let (bind_host, tcp_port, disc_enabled, disc_port) = {
            let mut c = self.config.write().await;
            c.ensure_classrooms();
            (c.bind_host.clone(), c.tcp_port, c.discovery_enabled, c.discovery_port)
        };

        let bind_addr = format!("{bind_host}:{tcp_port}");
        let listener = TcpListener::bind(&bind_addr).await?;
        let local_port = listener.local_addr()?.port();
        *self.bound_port.lock().unwrap() = local_port;
        self.running.store(true, Ordering::SeqCst);

        self.log_line(format!(
            "Сервер запущен: TLS {bind_host}:{local_port} | SHA-256: {}...",
            &fp[..fp.len().min(23)]
        ));

        let me = self.clone();
        let accept_jh = tokio::spawn(async move {
            while me.running.load(Ordering::SeqCst) {
                let Ok((tcp, peer)) = listener.accept().await else {
                    if !me.running.load(Ordering::SeqCst) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                let _ = tcp.set_nodelay(true);
                let acc = acceptor.clone();
                let srv = me.clone();
                tokio::spawn(async move {
                    if let Ok(tls) = tokio::time::timeout(
                        Duration::from_secs(AUTH_TIMEOUT_SEC),
                        acc.accept(tcp),
                    )
                    .await
                    .ok()
                    .and_then(|r| r.ok())
                    .ok_or(())
                    {
                        srv.handle_student(tls, peer.ip().to_string()).await;
                    }
                });
            }
        });
        *self.accept_task.lock().unwrap() = Some(accept_jh);

        if disc_enabled {
            let me_d = self.clone();
            let disc_jh = tokio::spawn(async move {
                me_d.run_discovery_responder(disc_port, local_port, fp).await;
            });
            *self.disc_task.lock().unwrap() = Some(disc_jh);
        }

        Ok(())
    }

    pub async fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.stop_demo_broadcast().await;
        if let Some(h) = self.accept_task.lock().unwrap().take() {
            h.abort();
        }
        if let Some(h) = self.disc_task.lock().unwrap().take() {
            h.abort();
        }
        let all: Vec<Arc<StudentSession>> = {
            let mut g = self.clients.write().await;
            g.drain().map(|(_, s)| s).collect()
        };
        for s in all {
            Self::abort_session(&s);
        }
    }

    pub async fn restart_network(self: &Arc<Self>) -> anyhow::Result<()> {
        self.stop().await;
        self.start().await
    }

    fn abort_session(session: &StudentSession) {
        if let Some(tx) = session.shutdown_tx.lock().unwrap().take() {
            let _ = tx.send(());
        }
        for (_id, tx) in session.pending_requests.lock().unwrap().drain() {
            let _ = tx.send(json!({ "ok": false, "data": {}, "error": "Ученик отключился" }));
        }
        for (_id, tx) in session.pending_transfers.lock().unwrap().drain() {
            let _ = tx.send(json!({ "ok": false, "error": "Ученик отключился" }));
        }
    }

    async fn run_discovery_responder(&self, disc_port: u16, tcp_port: u16, cert_fp: String) {
        let sock = match UdpSocket::bind(("0.0.0.0", disc_port)).await {
            Ok(s) => s,
            Err(e) => {
                self.log_line(format!("UDP автопоиск (порт {disc_port}) недоступен: {e}"));
                return;
            }
        };
        let _ = sock.set_broadcast(true);
        let mut buf = [0u8; 4096];
        let server_name = cm_core::get_hostname();

        while self.running.load(Ordering::SeqCst) {
            let Ok((n, src)) = sock.recv_from(&mut buf).await else {
                continue;
            };
            let Some(pkt) = decode_discovery_packet(&buf[..n]) else {
                continue;
            };
            if pkt.get("type").and_then(|v| v.as_str()) != Some("DISCOVER") {
                continue;
            }
            let req_tag = pkt.get("tag").and_then(|v| v.as_str()).unwrap_or("");
            if req_tag.is_empty() {
                continue;
            }
            let matched = {
                let c = self.config.read().await;
                c.classrooms.iter().any(|room| {
                    !room.id.trim().is_empty()
                        && !room.secret.trim().is_empty()
                        && compute_discovery_tag(&room.id, &room.secret) == req_tag
                })
            };
            if matched {
                let offer = encode_discovery_packet(&json!({
                    "type": "OFFER",
                    "tag": req_tag,
                    "tcp_port": tcp_port,
                    "server_name": server_name,
                    "cert_fingerprint": cert_fp,
                }));
                let _ = sock.send_to(&offer, src).await;
            }
        }
    }

    async fn handle_student(
        self: &Arc<Self>,
        tls: tokio_rustls::server::TlsStream<TcpStream>,
        peer_ip: String,
    ) {
        let (mut reader, writer_raw) = tokio::io::split(tls);
        let writer = Arc::new(AsyncMutex::new(writer_raw));

        // 1. Challenge-Response authentication
        let nonce = generate_nonce(24);
        let active_room_id = self.config.read().await.classroom_id.clone();
        {
            let mut w = writer.lock().await;
            if send_json(
                &mut *w,
                MessageType::AuthChallenge,
                &json!({
                    "nonce": nonce,
                    "classroom_id": active_room_id,
                    "server_name": cm_core::get_hostname(),
                    "protocol_version": PROTOCOL_VERSION,
                }),
            )
            .await
            .is_err()
            {
                return;
            }
        }

        let auth_data = match tokio::time::timeout(
            Duration::from_secs(AUTH_TIMEOUT_SEC),
            read_frame(&mut reader),
        )
        .await
        {
            Ok(Ok((MessageType::AuthResponse, data))) => match decode_json(&data) {
                Ok(v) => v,
                Err(_) => return,
            },
            _ => return,
        };

        let req_room = auth_data.get("classroom_id").and_then(|v| v.as_str()).unwrap_or("").trim();
        let cand_hmac = auth_data.get("hmac").and_then(|v| v.as_str()).unwrap_or("");

        let matched_room = {
            let mut c = self.config.write().await;
            let rooms = c.ensure_classrooms().clone();
            rooms.into_iter().find_map(|r| {
                let rid = r.id.trim();
                let sec = r.secret.trim();
                if !rid.is_empty()
                    && !sec.is_empty()
                    && req_room.eq_ignore_ascii_case(rid)
                    && verify_session_hmac(sec, rid, &nonce, cand_hmac)
                {
                    Some(rid.to_string())
                } else {
                    None
                }
            })
        };

        let Some(matched_room) = matched_room else {
            self.log_line(format!("Отклонён вход с {peer_ip} (комната={req_room})"));
            let mut w = writer.lock().await;
            let _ = send_json(
                &mut *w,
                MessageType::AuthResult,
                &json!({ "ok": false, "reason": "Неверный ключ класса или ID кабинета" }),
            )
            .await;
            return;
        };

        let client_id = auth_data
            .get("client_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let monitors: Vec<MonitorInfo> = auth_data
            .get("monitors")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .map(|(i, item)| MonitorInfo {
                        index: item.get("index").and_then(|x| x.as_i64()).unwrap_or((i + 1) as i64) as i32,
                        name: item
                            .get("name")
                            .and_then(|x| x.as_str())
                            .unwrap_or(&format!("Монитор {}", i + 1))
                            .to_string(),
                        left: item.get("left").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        top: item.get("top").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                        width: item.get("width").and_then(|x| x.as_i64()).unwrap_or(1920) as i32,
                        height: item.get("height").and_then(|x| x.as_i64()).unwrap_or(1080) as i32,
                        primary: item.get("primary").and_then(|x| x.as_bool()).unwrap_or(i == 0),
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Restore persisted preferred monitor if still valid
        let (initial_mon, thumb_fps, thumb_width) = {
            let mut c = self.config.write().await;
            let saved = c.student_preferred_monitors.get(&client_id).copied();
            let mut mon = 1;
            if let Some(sv) = saved {
                let valid: HashSet<i32> = monitors.iter().map(|m| m.index).collect();
                if sv == 0 && valid.len() > 1 {
                    mon = 0;
                } else if valid.contains(&sv) || (valid.is_empty() && sv == 1) {
                    mon = sv;
                }
            }
            let hostname = auth_data.get("hostname").and_then(|v| v.as_str()).unwrap_or(&peer_ip).to_string();
            let dname = auth_data.get("display_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let uname = auth_data.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let os = auth_data.get("os_info").and_then(|v| v.as_str()).unwrap_or("Windows").to_string();
            let app_ver = auth_data.get("app_version").and_then(|v| v.as_str()).unwrap_or("").to_string();
            c.known_students.insert(
                client_id.clone(),
                KnownStudent {
                    client_id: client_id.clone(),
                    hostname,
                    display_name: dname,
                    username: uname,
                    ip: peer_ip.clone(),
                    os_info: os,
                    classroom_id: matched_room.clone(),
                    app_version: app_ver,
                },
            );
            let _ = save_config(&self.config_path, &*c);
            (mon, c.thumb_fps, c.thumb_width)
        };

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
        let session = Arc::new(StudentSession {
            client_id: client_id.clone(),
            hostname: auth_data.get("hostname").and_then(|v| v.as_str()).unwrap_or(&peer_ip).to_string(),
            display_name: auth_data.get("display_name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            username: auth_data.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            os_info: auth_data.get("os_info").and_then(|v| v.as_str()).unwrap_or("Windows").to_string(),
            ip: peer_ip.clone(),
            classroom_id: matched_room.clone(),
            app_version: auth_data.get("app_version").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            screen_width: auth_data.get("screen_width").and_then(|v| v.as_i64()).unwrap_or(1920) as i32,
            screen_height: auth_data.get("screen_height").and_then(|v| v.as_i64()).unwrap_or(1080) as i32,
            monitors,
            runtime: Mutex::new(SessionRuntime {
                active_monitor: initial_mon,
                locked: false,
                active_window: String::new(),
                last_ping_ms: None,
                screen_mode: if thumb_fps > 0.0 { ScreenMode::Thumb } else { ScreenMode::Off },
            }),
            writer: writer.clone(),
            demo_sending: AtomicBool::new(false),
            pending_requests: Mutex::new(HashMap::new()),
            pending_transfers: Mutex::new(HashMap::new()),
            shutdown_tx: Mutex::new(Some(shutdown_tx)),
        });

        // Replace stale session for same client_id
        if let Some(old) = self.clients.write().await.insert(client_id.clone(), session.clone()) {
            Self::abort_session(&old);
        }

        {
            let mut w = writer.lock().await;
            let _ = send_json(
                &mut *w,
                MessageType::AuthResult,
                &json!({
                    "ok": true,
                    "server_name": cm_core::get_hostname(),
                    "classroom_id": matched_room,
                }),
            )
            .await;
        }

        self.log_line(format!(
            "Подключён: {} ({}) @ {} [{}]",
            session.label(),
            session.username,
            session.ip,
            matched_room
        ));
        let _ = self.events.send(ServerEvent::ClientConnected(session.snapshot()));

        // Start thumbnail preview stream automatically
        if thumb_fps > 0.0 {
            let _ = self
                .set_screen_mode(&client_id, ScreenMode::Thumb, thumb_fps, thumb_width, 72, initial_mon, false)
                .await;
        }

        // Auto-join active Teacher screen demonstration if student matches target scope
        {
            let demo = self.demo.lock().await;
            if demo.active
                && demo
                    .target_ids
                    .as_ref()
                    .map(|set| set.contains(&client_id))
                    .unwrap_or(true)
            {
                let mut w = writer.lock().await;
                let _ = send_json(
                    &mut *w,
                    MessageType::DemoControl,
                    &json!({
                        "active": true,
                        "fullscreen": demo.fullscreen,
                        "title": demo.title,
                    }),
                )
                .await;
            }
        }

        // Receive loop
        while self.running.load(Ordering::SeqCst) {
            let frame_res = tokio::select! {
                _ = &mut shutdown_rx => break,
                r = read_frame(&mut reader) => r,
            };
            let Ok((mtype, data)) = frame_res else {
                break;
            };
            match mtype {
                MessageType::Heartbeat => {
                    if let Ok(hb) = decode_json(&data) {
                        let locked = hb.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
                        let win = hb.get("active_window").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let ts = hb.get("ts").cloned().unwrap_or(json!(0));
                        self.update_student_runtime(&client_id, Some(locked), Some(win), None, None).await;
                        let mut w = writer.lock().await;
                        let _ = send_json(&mut *w, MessageType::HeartbeatAck, &json!({ "ts": ts })).await;
                    }
                }
                MessageType::CmdResponse => {
                    if let Ok(resp) = decode_json(&data) {
                        let req_id = resp.get("request_id").and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(tx) = session.pending_requests.lock().unwrap().remove(req_id) {
                            let _ = tx.send(resp);
                        }
                    }
                }
                MessageType::ScreenFrame => {
                    if let Ok((w, h, mode, jpeg)) = unpack_screen_frame(&data) {
                        let _ = self.events.send(ServerEvent::ScreenFrame {
                            client_id: client_id.clone(),
                            mode,
                            width: w,
                            height: h,
                            jpeg: Arc::new(jpeg.to_vec()),
                        });
                    }
                }
                MessageType::FileResult => {
                    if let Ok(res) = decode_json(&data) {
                        let tid = res.get("transfer_id").and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(tx) = session.pending_transfers.lock().unwrap().remove(tid) {
                            let _ = tx.send(res);
                        }
                    }
                }
                _ => {}
            }
        }

        // Only remove if this exact session Arc is still registered
        let removed = {
            let mut g = self.clients.write().await;
            if g.get(&client_id).map(|cur| Arc::ptr_eq(cur, &session)).unwrap_or(false) {
                g.remove(&client_id).is_some()
            } else {
                false
            }
        };
        if removed {
            Self::abort_session(&session);
            self.log_line(format!("Отключён: {} ({})", session.label(), session.ip));
            let _ = self.events.send(ServerEvent::ClientDisconnected { client_id });
        }
    }

    async fn update_student_runtime(
        &self,
        client_id: &str,
        locked: Option<bool>,
        active_window: Option<String>,
        ping_ms: Option<f64>,
        active_monitor: Option<i32>,
    ) {
        let Some(session) = self.clients.read().await.get(client_id).cloned() else {
            return;
        };
        {
            let mut rt = session.runtime.lock().unwrap();
            if let Some(v) = locked {
                rt.locked = v;
            }
            if let Some(v) = active_window {
                rt.active_window = v;
            }
            if let Some(v) = ping_ms {
                rt.last_ping_ms = Some(v);
            }
            if let Some(v) = active_monitor {
                rt.active_monitor = v;
            }
        }
        let _ = self.events.send(ServerEvent::ClientUpdated(session.snapshot()));
    }

    pub async fn list_snapshots(&self, room_filter: Option<&str>) -> Vec<StudentSnapshot> {
        let online_map: HashMap<String, StudentSnapshot> = {
            let g = self.clients.read().await;
            g.iter()
                .map(|(id, s)| (id.clone(), s.snapshot()))
                .collect()
        };
        let known_map = self.config.read().await.known_students.clone();
        let mut all = Vec::new();
        let mut seen = HashSet::new();

        for (id, snap) in &online_map {
            if let Some(rf) = room_filter {
                if rf != "__ALL_ROOMS__" && !snap.classroom_id.eq_ignore_ascii_case(rf) {
                    continue;
                }
            }
            all.push(snap.clone());
            seen.insert(id.clone());
        }

        for (id, ks) in &known_map {
            if seen.contains(id) {
                continue;
            }
            if let Some(rf) = room_filter {
                if rf != "__ALL_ROOMS__" && !ks.classroom_id.eq_ignore_ascii_case(rf) {
                    continue;
                }
            }
            let eff_id = if ks.client_id.trim().is_empty() {
                id.clone()
            } else {
                ks.client_id.clone()
            };
            all.push(StudentSnapshot {
                client_id: eff_id,
                hostname: ks.hostname.clone(),
                display_name: ks.display_name.clone(),
                label: if !ks.display_name.trim().is_empty() {
                    ks.display_name.clone()
                } else {
                    ks.hostname.clone()
                },
                username: ks.username.clone(),
                os_info: ks.os_info.clone(),
                ip: ks.ip.clone(),
                classroom_id: ks.classroom_id.clone(),
                app_version: ks.app_version.clone(),
                screen_width: 1920,
                screen_height: 1080,
                monitors: Vec::new(),
                active_monitor: 1,
                online: false,
                locked: false,
                active_window: "Нет подключения".to_string(),
                last_ping_ms: None,
            });
        }
        all
    }

    pub async fn send_command(
        &self,
        client_id: &str,
        command: &str,
        params: Value,
        timeout_secs: f64,
    ) -> Value {
        let Some(session) = self.clients.read().await.get(client_id).cloned() else {
            return json!({ "ok": false, "data": {}, "error": "Ученик не в сети" });
        };
        let req_id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        session.pending_requests.lock().unwrap().insert(req_id.clone(), tx);

        let send_err = {
            let mut w = session.writer.lock().await;
            send_json(
                &mut *w,
                MessageType::CmdRequest,
                &json!({
                    "request_id": req_id,
                    "command": command,
                    "params": params,
                }),
            )
            .await
            .err()
        };
        if let Some(e) = send_err {
            session.pending_requests.lock().unwrap().remove(&req_id);
            return json!({ "ok": false, "data": {}, "error": e.to_string() });
        }

        match tokio::time::timeout(Duration::from_secs_f64(timeout_secs.max(1.0)), rx).await {
            Ok(Ok(val)) => val,
            Ok(Err(_)) => json!({ "ok": false, "data": {}, "error": "Сессия закрыта" }),
            Err(_) => {
                session.pending_requests.lock().unwrap().remove(&req_id);
                json!({ "ok": false, "data": {}, "error": format!("Таймаут команды {command}") })
            }
        }
    }

    pub async fn broadcast_command(
        self: &Arc<Self>,
        command: &str,
        params: Value,
        client_ids: Option<Vec<String>>,
        timeout_secs: f64,
    ) -> HashMap<String, Value> {
        let targets = match client_ids {
            Some(ids) => ids,
            None => self.clients.read().await.keys().cloned().collect(),
        };
        let futs = targets.iter().map(|cid| {
            let srv = self.clone();
            let c = cid.clone();
            let cmd = command.to_string();
            let p = params.clone();
            async move {
                let res = srv.send_command(&c, &cmd, p, timeout_secs).await;
                (c, res)
            }
        });
        join_all(futs).await.into_iter().collect()
    }

    pub async fn ping_client(&self, client_id: &str) -> Value {
        let t0 = Instant::now();
        let mut res = self.send_command(client_id, "PING", json!({}), 6.0).await;
        if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let rtt_ms = (t0.elapsed().as_secs_f64() * 10000.0).round() / 10.0;
            if let Some(d) = res.get_mut("data").and_then(|v| v.as_object_mut()) {
                d.insert("rtt_ms".to_string(), json!(rtt_ms));
            }
            self.update_student_runtime(client_id, None, None, Some(rtt_ms), None).await;
        }
        res
    }

    pub async fn lock_screen(
        &self,
        client_id: &str,
        title: Option<&str>,
        message: Option<&str>,
        color: Option<&str>,
    ) -> Value {
        let (cfg_t, cfg_m, cfg_c) = {
            let c = self.config.read().await;
            (c.lock_title.clone(), c.lock_message.clone(), c.lock_color.clone())
        };
        let res = self
            .send_command(
                client_id,
                "LOCK_SCREEN",
                json!({
                    "title": title.unwrap_or(&cfg_t),
                    "message": message.unwrap_or(&cfg_m),
                    "color": color.unwrap_or(&cfg_c),
                }),
                10.0,
            )
            .await;
        if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.update_student_runtime(client_id, Some(true), None, None, None).await;
        }
        res
    }

    pub async fn unlock_screen(&self, client_id: &str) -> Value {
        let res = self.send_command(client_id, "UNLOCK_SCREEN", json!({}), 10.0).await;
        if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            self.update_student_runtime(client_id, Some(false), None, None, None).await;
        }
        res
    }

    pub async fn power_action(&self, client_id: &str, action: &str, delay: Option<u32>) -> Value {
        let eff_delay = match delay {
            Some(d) => d,
            None if action == "shutdown" || action == "reboot" => {
                self.config.read().await.power_countdown_seconds
            }
            None => 0,
        };
        self.log_line(format!("Питание '{action}' (таймер {eff_delay} с) -> {client_id}"));
        self.send_command(
            client_id,
            "POWER_ACTION",
            json!({ "action": action, "delay": eff_delay }),
            10.0,
        )
        .await
    }

    pub async fn set_student_restrictions(&self, client_id: &str, enabled: bool) -> Value {
        self.log_line(format!("Ограничения Windows ({enabled}) -> {client_id}"));
        self.send_command(client_id, "RESTRICT_SETTINGS", json!({ "enabled": enabled }), 10.0)
            .await
    }

    pub async fn trigger_student_update(&self, client_id: &str, url: &str) -> Value {
        self.log_line(format!("Команда автообновления -> {client_id}"));
        self.send_command(client_id, "SELF_UPDATE", json!({ "url": url }), 120.0)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn set_screen_mode(
        &self,
        client_id: &str,
        mode: ScreenMode,
        fps: f64,
        width: u32,
        quality: u8,
        monitor: i32,
        fast: bool,
    ) -> bool {
        let Some(session) = self.clients.read().await.get(client_id).cloned() else {
            return false;
        };
        let ok = {
            let mut w = session.writer.lock().await;
            send_json(
                &mut *w,
                MessageType::ScreenControl,
                &json!({
                    "mode": mode as u8,
                    "fps": fps,
                    "width": width,
                    "quality": quality,
                    "monitor": monitor,
                    "fast": fast,
                }),
            )
            .await
            .is_ok()
        };
        if ok {
            let mut rt = session.runtime.lock().unwrap();
            rt.screen_mode = mode;
            rt.active_monitor = monitor;
        }
        ok
    }

    pub async fn cycle_student_monitor(&self, client_id: &str) -> Option<i32> {
        let (mon_count, cur, is_live) = {
            let g = self.clients.read().await;
            let s = g.get(client_id)?;
            let rt = s.runtime.lock().unwrap();
            (s.monitors.len(), rt.active_monitor, rt.screen_mode == ScreenMode::Live)
        };
        let cfg_snap = {
            let c = self.config.read().await;
            (c.thumb_fps, c.thumb_width, c.live_fps, c.live_width, c.live_quality)
        };
        if mon_count < 2 {
            return None;
        }
        let nxt = if cur >= mon_count as i32 { 1 } else { cur + 1 };
        {
            let mut c = self.config.write().await;
            c.student_preferred_monitors.insert(client_id.to_string(), nxt);
            let _ = save_config(&self.config_path, &*c);
        }
        self.update_student_runtime(client_id, None, None, None, Some(nxt)).await;
        if is_live {
            self.set_screen_mode(client_id, ScreenMode::Live, cfg_snap.2, cfg_snap.3, cfg_snap.4, nxt, cfg_snap.2 >= 24.0).await;
        } else {
            let mode = if cfg_snap.0 > 0.0 { ScreenMode::Thumb } else { ScreenMode::Off };
            self.set_screen_mode(client_id, mode, cfg_snap.0.max(0.5), cfg_snap.1, 72, nxt, false).await;
        }
        Some(nxt)
    }

    pub async fn send_remote_input(&self, client_id: &str, payload: &Value) {
        let Some(session) = self.clients.read().await.get(client_id).cloned() else {
            return;
        };
        let mut w = session.writer.lock().await;
        let _ = send_json(&mut *w, MessageType::RemoteInput, payload).await;
    }

    pub async fn send_file(
        &self,
        client_id: &str,
        local_path: &Path,
        dest_dir: &str,
        overwrite: bool,
        open_after: bool,
    ) -> Value {
        let Some(session) = self.clients.read().await.get(client_id).cloned() else {
            return json!({ "ok": false, "error": "Ученик не в сети" });
        };
        if !local_path.is_file() {
            return json!({ "ok": false, "error": format!("Файл не найден: {}", local_path.display()) });
        }
        let filename = local_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let file_size = match std::fs::metadata(local_path) {
            Ok(m) => m.len(),
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };

        let path_owned = local_path.to_path_buf();
        let sha_hex = tokio::task::spawn_blocking(move || -> std::io::Result<String> {
            let mut f = File::open(&path_owned)?;
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 512 * 1024];
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 { break; }
                hasher.update(&buf[..n]);
            }
            Ok(hex::encode(hasher.finalize()))
        })
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

        let transfer_id = Uuid::new_v4().simple().to_string();
        let (tx, rx) = oneshot::channel();
        session.pending_transfers.lock().unwrap().insert(transfer_id.clone(), tx);

        {
            let mut w = session.writer.lock().await;
            if let Err(e) = send_json(
                &mut *w,
                MessageType::FileStart,
                &json!({
                    "transfer_id": transfer_id,
                    "filename": filename,
                    "size": file_size,
                    "dest_dir": dest_dir,
                    "overwrite": overwrite,
                    "open_after": open_after,
                    "sha256": sha_hex,
                }),
            )
            .await
            {
                session.pending_transfers.lock().unwrap().remove(&transfer_id);
                return json!({ "ok": false, "error": e.to_string() });
            }
        }

        let mut f = match File::open(local_path) {
            Ok(f) => f,
            Err(e) => {
                session.pending_transfers.lock().unwrap().remove(&transfer_id);
                return json!({ "ok": false, "error": e.to_string() });
            }
        };
        let mut chunk_buf = vec![0u8; FILE_CHUNK_SIZE];
        loop {
            let n = match f.read(&mut chunk_buf) {
                Ok(n) => n,
                Err(e) => {
                    session.pending_transfers.lock().unwrap().remove(&transfer_id);
                    return json!({ "ok": false, "error": e.to_string() });
                }
            };
            if n == 0 {
                break;
            }
            if let Ok(packed) = pack_file_chunk(&transfer_id, &chunk_buf[..n]) {
                let mut w = session.writer.lock().await;
                if let Err(e) = send_raw(&mut *w, MessageType::FileChunk, &packed).await {
                    session.pending_transfers.lock().unwrap().remove(&transfer_id);
                    return json!({ "ok": false, "error": e.to_string() });
                }
            }
        }

        {
            let mut w = session.writer.lock().await;
            let _ = send_json(
                &mut *w,
                MessageType::FileEnd,
                &json!({ "transfer_id": transfer_id }),
            )
            .await;
        }

        match tokio::time::timeout(Duration::from_secs(120), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => json!({ "ok": false, "error": "Соединение прервано" }),
            Err(_) => {
                session.pending_transfers.lock().unwrap().remove(&transfer_id);
                json!({ "ok": false, "error": "Таймаут передачи файла" })
            }
        }
    }

    pub async fn broadcast_file(
        self: &Arc<Self>,
        local_path: PathBuf,
        dest_dir: String,
        overwrite: bool,
        open_after: bool,
        client_ids: Option<Vec<String>>,
    ) -> HashMap<String, Value> {
        let targets = match client_ids {
            Some(ids) => ids,
            None => self.clients.read().await.keys().cloned().collect(),
        };
        let futs = targets.iter().map(|cid| {
            let srv = self.clone();
            let c = cid.clone();
            let p = local_path.clone();
            let d = dest_dir.clone();
            async move {
                let res = srv.send_file(&c, &p, &d, overwrite, open_after).await;
                (c, res)
            }
        });
        join_all(futs).await.into_iter().collect()
    }

    pub async fn is_demo_active(&self) -> bool {
        self.demo.lock().await.active
    }

    pub async fn demo_target_ids(&self) -> Option<Vec<String>> {
        self.demo
            .lock()
            .await
            .target_ids
            .as_ref()
            .map(|s| s.iter().cloned().collect())
    }

    async fn send_demo_control(sessions: &[Arc<StudentSession>], active: bool, fullscreen: bool, title: &str) {
        let payload = json!({
            "active": active,
            "fullscreen": fullscreen,
            "title": title,
        });
        for s in sessions {
            let mut w = s.writer.lock().await;
            let _ = send_json(&mut *w, MessageType::DemoControl, &payload).await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_demo_broadcast(
        self: &Arc<Self>,
        fps: Option<f64>,
        width: Option<u32>,
        quality: Option<u8>,
        fullscreen: Option<bool>,
        title: Option<String>,
        monitor: Option<i32>,
        target_ids: Option<Vec<String>>,
    ) {
        let (cfg_fps, cfg_w, cfg_q, cfg_fs, cfg_title, cfg_mon, room_id) = {
            let c = self.config.read().await;
            (c.demo_fps, c.demo_width, c.demo_quality, c.demo_fullscreen, c.demo_title.clone(), c.demo_monitor, c.classroom_id.clone())
        };
        let eff_fps = fps.unwrap_or(cfg_fps).clamp(1.0, 60.0);
        let eff_w = width.unwrap_or(cfg_w);
        let eff_q = quality.unwrap_or(cfg_q).clamp(40, 95);
        let eff_fs = fullscreen.unwrap_or(cfg_fs);
        let eff_mon = monitor.unwrap_or(cfg_mon);
        let raw_title = title.unwrap_or(cfg_title);
        let eff_title = if raw_title.trim().is_empty() {
            format!("Демонстрация экрана учителя ({room_id})")
        } else {
            raw_title.trim().to_string()
        };
        let new_targets: Option<HashSet<String>> = target_ids.map(|v| v.into_iter().collect());

        let (prev_targets, was_active) = {
            let mut d = self.demo.lock().await;
            if let Some(t) = d.task.take() {
                t.abort();
            }
            let prev = d.target_ids.clone();
            let wa = d.active;
            d.active = true;
            d.fullscreen = eff_fs;
            d.title = eff_title.clone();
            d.monitor = eff_mon;
            d.fps = eff_fps;
            d.width = eff_w;
            d.quality = eff_q;
            d.target_ids = new_targets.clone();
            (prev, wa)
        };

        let all_sessions: Vec<(String, Arc<StudentSession>)> = {
            let g = self.clients.read().await;
            g.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
        };
        let new_sessions: Vec<Arc<StudentSession>> = all_sessions
            .iter()
            .filter(|(id, _)| new_targets.as_ref().map(|s| s.contains(id)).unwrap_or(true))
            .map(|(_, s)| s.clone())
            .collect();

        if was_active {
            let new_ids: HashSet<String> = new_sessions.iter().map(|s| s.client_id.clone()).collect();
            let removed: Vec<Arc<StudentSession>> = all_sessions
                .iter()
                .filter(|(id, _)| {
                    prev_targets.as_ref().map(|p| p.contains(id)).unwrap_or(true) && !new_ids.contains(id)
                })
                .map(|(_, s)| s.clone())
                .collect();
            if !removed.is_empty() {
                Self::send_demo_control(&removed, false, eff_fs, &eff_title).await;
            }
        }

        Self::send_demo_control(&new_sessions, true, eff_fs, &eff_title).await;
        self.log_line(format!(
            "Демонстрация экрана запущена ({eff_fps:.0} FPS, {eff_w}px, q={eff_q}%, {})",
            match &new_targets {
                None => "весь класс".to_string(),
                Some(s) => format!("выбрано {} ПК", s.len()),
            }
        ));

        let me = self.clone();
        let (frame_tx, mut frame_rx) =
            tokio::sync::watch::channel::<Option<(u64, Arc<Vec<u8>>)>>(None);
        let demo_alive = Arc::new(AtomicBool::new(true));
        let cap_alive = demo_alive.clone();
        let cap_srv_running = self.running.clone();
        let cap_demo_arc = self.demo.clone();
        let _cap_thread = std::thread::Builder::new()
            .name("cm-demo-capture".to_string())
            .spawn(move || {
                let mut seq = 0u64;
                let interval = Duration::from_secs_f64((1.0 / eff_fps).max(0.005));
                while cap_srv_running.load(Ordering::SeqCst) && cap_alive.load(Ordering::Relaxed) {
                    let t0 = Instant::now();
                    let (_ow, _oh, jpeg) =
                        capture_screen_jpeg(eff_w, eff_q, eff_mon, eff_fps >= 25.0);
                    seq = seq.wrapping_add(1);
                    let _ = frame_tx.send(Some((seq, Arc::new(jpeg))));
                    while cap_srv_running.load(Ordering::SeqCst)
                        && cap_alive.load(Ordering::Relaxed)
                        && t0.elapsed() < interval
                    {
                        let rem = interval.saturating_sub(t0.elapsed());
                        std::thread::sleep(rem.min(Duration::from_millis(6)));
                    }
                }
                let _ = cap_demo_arc;
            });

        let jh = tokio::spawn(async move {
            struct DemoGuard(Arc<AtomicBool>);
            impl Drop for DemoGuard {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::SeqCst);
                }
            }
            struct SendFlagGuard(Arc<StudentSession>);
            impl Drop for SendFlagGuard {
                fn drop(&mut self) {
                    self.0.demo_sending.store(false, Ordering::Release);
                }
            }
            let _guard = DemoGuard(demo_alive);

            while me.running.load(Ordering::SeqCst) {
                if frame_rx.changed().await.is_err() {
                    break;
                }
                let (active, targets) = {
                    let d = me.demo.lock().await;
                    (d.active, d.target_ids.clone())
                };
                if !active {
                    break;
                }
                let Some((_seq, arc_jpg)) = frame_rx.borrow_and_update().clone() else {
                    continue;
                };
                let sessions: Vec<Arc<StudentSession>> = {
                    let g = me.clients.read().await;
                    g.iter()
                        .filter(|(id, _)| targets.as_ref().map(|s| s.contains(*id)).unwrap_or(true))
                        .map(|(_, s)| s.clone())
                        .collect()
                };
                // Independent per-student non-blocking push so 1 slow Wi-Fi client never stalls fast PCs
                for s in sessions {
                    if s.demo_sending
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
                        .is_err()
                    {
                        continue;
                    }
                    let j = arc_jpg.clone();
                    tokio::spawn(async move {
                        let _fg = SendFlagGuard(s.clone());
                        // Timeout ONLY acquiring the writer lock, NEVER mid-frame send_raw
                        // (cancelling a partial TLS write corrupts the stream and drops the student!).
                        if let Ok(mut w) =
                            tokio::time::timeout(Duration::from_millis(120), s.writer.lock()).await
                        {
                            let _ = send_raw(&mut *w, MessageType::DemoFrame, &j).await;
                        }
                    });
                }
            }
        });
        self.demo.lock().await.task = Some(jh);
    }

    pub async fn stop_demo_broadcast(&self) {
        let (task, was_active, fs, title) = {
            let mut d = self.demo.lock().await;
            let wa = d.active;
            d.active = false;
            d.target_ids = None;
            (d.task.take(), wa, d.fullscreen, d.title.clone())
        };
        if let Some(t) = task {
            t.abort();
        }
        if was_active {
            let all: Vec<Arc<StudentSession>> =
                self.clients.read().await.values().cloned().collect();
            Self::send_demo_control(&all, false, fs, &title).await;
            self.log_line("Демонстрация экрана остановлена");
        }
    }
}

pub fn now_timestamp_str() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dt = chrono::DateTime::<chrono::Local>::from(UNIX_EPOCH + Duration::from_secs(secs));
    dt.format("%H:%M:%S").to_string()
}
