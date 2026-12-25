//! Localhost MCP (Model Context Protocol) Streamable HTTP JSON-RPC 2.0 server
//! for AI-driven classroom PowerShell, file delivery, lock & management.

use crate::server::TeacherServer;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::post;
use axum::Router;
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

pub fn build_mcp_client_config(port: u16, token: &str) -> String {
    serde_json::to_string_pretty(&json!({
        "mcpServers": {
            "classroom-manager": {
                "url": format!("http://127.0.0.1:{port}/mcp"),
                "headers": {
                    "Authorization": format!("Bearer {token}")
                }
            }
        }
    }))
    .unwrap_or_default()
}

fn mcp_tools_list() -> Value {
    json!([
        {
            "name": "list_classrooms",
            "description": "Показать список всех настроенных кабинетов и текущий активный кабинет.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "list_students",
            "description": "Получить список всех подключённых ПК учеников.",
            "inputSchema": {
                "type": "object",
                "properties": { "classroom_id": { "type": "string" } },
                "additionalProperties": false
            }
        },
        {
            "name": "get_system_info",
            "description": "Запросить системную информацию (ОС, CPU, мониторы, активное окно, версия) с ПК ученика.",
            "inputSchema": {
                "type": "object",
                "properties": { "target": { "type": "string" } },
                "required": ["target"],
                "additionalProperties": false
            }
        },
        {
            "name": "run_powershell",
            "description": "Выполнить PowerShell-скрипт на одном ПК ученика (UTF-8).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "script": { "type": "string" },
                    "timeout": { "type": "number", "default": 30 }
                },
                "required": ["target", "script"],
                "additionalProperties": false
            }
        },
        {
            "name": "run_powershell_all",
            "description": "Массово выполнить PowerShell-скрипт на всех подключённых ПК (или в одном кабинете).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "script": { "type": "string" },
                    "classroom_id": { "type": "string" },
                    "timeout": { "type": "number", "default": 30 }
                },
                "required": ["script"],
                "additionalProperties": false
            }
        },
        {
            "name": "send_message",
            "description": "Показать текстовое сообщение на экране одного ПК или всего класса.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "title": { "type": "string", "default": "Сообщение от учителя" },
                    "target": { "type": "string" },
                    "classroom_id": { "type": "string" }
                },
                "required": ["text"],
                "additionalProperties": false
            }
        },
        {
            "name": "set_screen_lock",
            "description": "Заблокировать или разблокировать экран одного ПК или всего класса.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "locked": { "type": "boolean" },
                    "target": { "type": "string" },
                    "classroom_id": { "type": "string" },
                    "message": { "type": "string" }
                },
                "required": ["locked"],
                "additionalProperties": false
            }
        },
        {
            "name": "send_file",
            "description": "Передать локальный файл учителя на один ПК или весь класс (с SHA-256).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file_path": { "type": "string" },
                    "dest_dir": { "type": "string", "default": "@desktop" },
                    "target": { "type": "string" },
                    "classroom_id": { "type": "string" },
                    "overwrite": { "type": "boolean", "default": true },
                    "open_after": { "type": "boolean", "default": false }
                },
                "required": ["file_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "write_remote_file",
            "description": "Создать файл из текста/base64 и отправить на ПК ученика или весь класс.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filename": { "type": "string" },
                    "content": { "type": "string" },
                    "is_base64": { "type": "boolean", "default": false },
                    "dest_dir": { "type": "string", "default": "@desktop" },
                    "target": { "type": "string" },
                    "classroom_id": { "type": "string" },
                    "overwrite": { "type": "boolean", "default": true },
                    "open_after": { "type": "boolean", "default": false }
                },
                "required": ["filename", "content"],
                "additionalProperties": false
            }
        },
        {
            "name": "browse_local_files",
            "description": "Показать файлы и папки на ПК учителя (@desktop, @downloads, @documents или путь).",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string", "default": "@desktop" } },
                "additionalProperties": false
            }
        }
    ])
}

#[derive(Clone)]
struct McpState {
    server: Arc<TeacherServer>,
    token: String,
    activity_cb: Arc<dyn Fn(String) + Send + Sync>,
}

pub struct ClassroomMCPServer {
    server: Arc<TeacherServer>,
    port: u16,
    token: String,
    activity_cb: Arc<dyn Fn(String) + Send + Sync>,
    bound_port: Arc<Mutex<u16>>,
    task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl ClassroomMCPServer {
    pub fn new(
        server: Arc<TeacherServer>,
        port: u16,
        token: String,
        activity_cb: impl Fn(String) + Send + Sync + 'static,
    ) -> Self {
        Self {
            server,
            port,
            token,
            activity_cb: Arc::new(activity_cb),
            bound_port: Arc::new(Mutex::new(0)),
            task: Mutex::new(None),
        }
    }

    pub fn bound_port(&self) -> u16 {
        self.bound_port.lock().map(|g| *g).unwrap_or(0)
    }

    pub fn is_running(&self) -> bool {
        self.task
            .lock()
            .map(|g| g.as_ref().map(|h| !h.is_finished()).unwrap_or(false))
            .unwrap_or(false)
    }

    pub async fn start(&self) -> anyhow::Result<u16> {
        self.stop();
        let listener = TcpListener::bind(("127.0.0.1", self.port)).await?;
        let local_port = listener.local_addr()?.port();
        *self.bound_port.lock().unwrap() = local_port;

        let st = McpState {
            server: self.server.clone(),
            token: self.token.clone(),
            activity_cb: self.activity_cb.clone(),
        };
        let app = Router::new()
            .route("/mcp", post(handle_mcp_http))
            .with_state(st);

        let jh = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        *self.task.lock().unwrap() = Some(jh);
        Ok(local_port)
    }

    pub fn stop(&self) {
        if let Some(h) = self.task.lock().unwrap().take() {
            h.abort();
        }
        *self.bound_port.lock().unwrap() = 0;
    }
}

async fn handle_mcp_http(
    State(st): State<McpState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth_hdr = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let expected = format!("Bearer {}", st.token);
    if auth_hdr != expected {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Unauthorized: invalid Bearer token" })),
        )
            .into_response();
    }

    let Ok(req) = serde_json::from_slice::<Value>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } })),
        )
            .into_response();
    };

    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    let resp = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "classroom-manager",
                    "version": cm_core::version::APP_VERSION
                }
            }
        }),
        "notifications/initialized" => {
            return StatusCode::ACCEPTED.into_response();
        }
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": mcp_tools_list() }
        }),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            (st.activity_cb)(format!("MCP вызов: {name}"));
            let result = execute_mcp_tool(&st.server, name, &args).await;
            let text = serde_json::to_string_pretty(&result).unwrap_or_default();
            let is_err = result.get("ok").and_then(|v| v.as_bool()) == Some(false);
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_err
                }
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        }),
    };
    (StatusCode::OK, Json(resp)).into_response()
}

async fn resolve_target(srv: &TeacherServer, target: &str) -> Option<String> {
    let q = target.trim().to_lowercase();
    let snaps = srv.list_snapshots(None).await;
    snaps
        .into_iter()
        .filter(|s| s.online)
        .find(|s| {
            s.client_id.to_lowercase() == q
                || s.label.to_lowercase() == q
                || s.hostname.to_lowercase() == q
                || s.ip == target.trim()
        })
        .map(|s| s.client_id)
}

async fn resolve_room_targets(srv: &TeacherServer, room_opt: Option<&str>) -> Vec<String> {
    let snaps = srv.list_snapshots(room_opt).await;
    snaps.into_iter().filter(|s| s.online).map(|s| s.client_id).collect()
}

async fn execute_mcp_tool(srv: &Arc<TeacherServer>, name: &str, args: &Value) -> Value {
    match name {
        "list_classrooms" => {
            let c = srv.config.read().await;
            json!({
                "ok": true,
                "active": c.classroom_id,
                "classrooms": c.classrooms.iter().map(|r| json!({ "id": r.id })).collect::<Vec<_>>(),
            })
        }
        "list_students" => {
            let room = args.get("classroom_id").and_then(|v| v.as_str());
            let students = srv.list_snapshots(room).await;
            json!({ "ok": true, "students": students })
        }
        "get_system_info" => {
            let tgt = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let Some(cid) = resolve_target(srv, tgt).await else {
                return json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") });
            };
            srv.send_command(&cid, "GET_SYSTEM_INFO", json!({}), 10.0).await
        }
        "run_powershell" => {
            let tgt = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let script = args.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = args.get("timeout").and_then(|v| v.as_f64()).unwrap_or(30.0);
            let Some(cid) = resolve_target(srv, tgt).await else {
                return json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") });
            };
            srv.send_command(&cid, "POWERSHELL", json!({ "script": script, "timeout": timeout }), timeout + 5.0).await
        }
        "run_powershell_all" => {
            let script = args.get("script").and_then(|v| v.as_str()).unwrap_or("");
            let timeout = args.get("timeout").and_then(|v| v.as_f64()).unwrap_or(30.0);
            let room = args.get("classroom_id").and_then(|v| v.as_str());
            let ids = resolve_room_targets(srv, room).await;
            let res = srv.broadcast_command("POWERSHELL", json!({ "script": script, "timeout": timeout }), Some(ids), timeout + 5.0).await;
            json!({ "ok": true, "results": res })
        }
        "send_message" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("Сообщение от учителя");
            if let Some(tgt) = args.get("target").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let Some(cid) = resolve_target(srv, tgt).await else {
                    return json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") });
                };
                srv.send_command(&cid, "SHOW_MESSAGE", json!({ "title": title, "text": text }), 10.0).await
            } else {
                let room = args.get("classroom_id").and_then(|v| v.as_str());
                let ids = resolve_room_targets(srv, room).await;
                let res = srv.broadcast_command("SHOW_MESSAGE", json!({ "title": title, "text": text }), Some(ids), 10.0).await;
                json!({ "ok": true, "results": res })
            }
        }
        "set_screen_lock" => {
            let locked = args.get("locked").and_then(|v| v.as_bool()).unwrap_or(true);
            let msg = args.get("message").and_then(|v| v.as_str());
            if let Some(tgt) = args.get("target").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let Some(cid) = resolve_target(srv, tgt).await else {
                    return json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") });
                };
                if locked { srv.lock_screen(&cid, None, msg, None).await } else { srv.unlock_screen(&cid).await }
            } else {
                let room = args.get("classroom_id").and_then(|v| v.as_str());
                let ids = resolve_room_targets(srv, room).await;
                let mut out = serde_json::Map::new();
                for cid in ids {
                    let r = if locked { srv.lock_screen(&cid, None, msg, None).await } else { srv.unlock_screen(&cid).await };
                    out.insert(cid, r);
                }
                json!({ "ok": true, "results": out })
            }
        }
        "send_file" => {
            let fp = args.get("file_path").and_then(|v| v.as_str()).unwrap_or("");
            let dest = args.get("dest_dir").and_then(|v| v.as_str()).unwrap_or("@desktop");
            let overwrite = args.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(true);
            let open_after = args.get("open_after").and_then(|v| v.as_bool()).unwrap_or(false);
            let path = PathBuf::from(fp);
            if let Some(tgt) = args.get("target").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                let Some(cid) = resolve_target(srv, tgt).await else {
                    return json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") });
                };
                srv.send_file(&cid, &path, dest, overwrite, open_after).await
            } else {
                let room = args.get("classroom_id").and_then(|v| v.as_str());
                let ids = resolve_room_targets(srv, room).await;
                let res = srv.broadcast_file(path, dest.to_string(), overwrite, open_after, Some(ids)).await;
                json!({ "ok": true, "results": res })
            }
        }
        "write_remote_file" => {
            let raw_name = args.get("filename").and_then(|v| v.as_str()).unwrap_or("file.txt");
            let safe_name = Path::new(raw_name).file_name().and_then(|s| s.to_str()).unwrap_or("file.txt");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let is_b64 = args.get("is_base64").and_then(|v| v.as_bool()).unwrap_or(false);
            let dest = args.get("dest_dir").and_then(|v| v.as_str()).unwrap_or("@desktop");
            let overwrite = args.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(true);
            let open_after = args.get("open_after").and_then(|v| v.as_bool()).unwrap_or(false);
            let bytes = if is_b64 {
                match base64::engine::general_purpose::STANDARD.decode(content) {
                    Ok(b) => b,
                    Err(e) => return json!({ "ok": false, "error": format!("Invalid base64: {e}") }),
                }
            } else {
                content.as_bytes().to_vec()
            };
            let tmp_path = std::env::temp_dir().join(format!("cm_mcp_{}_{}", uuid::Uuid::new_v4().simple(), safe_name));
            if let Err(e) = fs::write(&tmp_path, &bytes) {
                return json!({ "ok": false, "error": e.to_string() });
            }
            let out = if let Some(tgt) = args.get("target").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                match resolve_target(srv, tgt).await {
                    Some(cid) => srv.send_file(&cid, &tmp_path, dest, overwrite, open_after).await,
                    None => json!({ "ok": false, "error": format!("ПК не найден онлайн: {tgt}") }),
                }
            } else {
                let room = args.get("classroom_id").and_then(|v| v.as_str());
                let ids = resolve_room_targets(srv, room).await;
                let res = srv.broadcast_file(tmp_path.clone(), dest.to_string(), overwrite, open_after, Some(ids)).await;
                json!({ "ok": true, "results": res })
            };
            let _ = fs::remove_file(&tmp_path);
            out
        }
        "browse_local_files" => {
            let raw = args.get("path").and_then(|v| v.as_str()).unwrap_or("@desktop");
            let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            let dir = match raw.to_lowercase().as_str() {
                "@desktop" => home.join("Desktop"),
                "@downloads" => home.join("Downloads"),
                "@documents" => home.join("Documents"),
                _ => PathBuf::from(raw),
            };
            let mut entries = Vec::new();
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    let meta = ent.metadata().ok();
                    entries.push(json!({
                        "name": ent.file_name().to_string_lossy(),
                        "path": ent.path().to_string_lossy(),
                        "is_dir": meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
                        "size": meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    }));
                }
            }
            json!({ "ok": true, "path": dir.to_string_lossy(), "entries": entries })
        }
        _ => json!({ "ok": false, "error": format!("Неизвестный MCP-инструмент: {name}") }),
    }
}
