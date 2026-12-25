//! Authenticated command dispatcher for the Student agent.

use crate::system_ops::{
    execute_power_action, get_system_info, run_powershell, set_student_windows_restrictions,
};
use cm_core::updater::{check_latest_release, download_and_apply_update};
use cm_core::version::APP_VERSION;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum RouterEvent {
    LockScreen { title: String, message: String, color: String },
    UnlockScreen,
    ShowMessage { title: String, text: String },
    PowerCountdown { action: String, delay: u32 },
    SelfUpdateExit,
}

#[derive(Clone)]
pub struct CommandRouter {
    pub screen_locked: Arc<AtomicBool>,
    pub event_cb: Arc<dyn Fn(RouterEvent) + Send + Sync>,
}

impl CommandRouter {
    pub fn new(event_cb: impl Fn(RouterEvent) + Send + Sync + 'static) -> Self {
        Self {
            screen_locked: Arc::new(AtomicBool::new(false)),
            event_cb: Arc::new(event_cb),
        }
    }

    pub fn is_locked(&self) -> bool {
        self.screen_locked.load(Ordering::SeqCst)
    }

    pub fn set_locked(&self, locked: bool) {
        self.screen_locked.store(locked, Ordering::SeqCst);
    }

    pub async fn dispatch(&self, command: &str, params: &Value) -> Value {
        let cmd = command.trim().to_uppercase();
        match cmd.as_str() {
            "PING" => {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                json!({ "ok": true, "data": { "pong": true, "ts": ts }, "error": "" })
            }
            "GET_SYSTEM_INFO" => {
                json!({ "ok": true, "data": get_system_info(), "error": "" })
            }
            "POWERSHELL" => {
                let script = params.get("script").and_then(|v| v.as_str()).unwrap_or("");
                let timeout = params.get("timeout").and_then(|v| v.as_f64()).unwrap_or(30.0);
                let res = run_powershell(script, timeout).await;
                json!({ "ok": true, "data": res, "error": "" })
            }
            "LOCK_SCREEN" => {
                let message = params
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("срок бана: 1000 лет")
                    .to_string();
                let title = params
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ЗАБАНЕН")
                    .to_string();
                let color = params
                    .get("color")
                    .and_then(|v| v.as_str())
                    .unwrap_or("#FF453A")
                    .to_string();
                self.screen_locked.store(true, Ordering::SeqCst);
                (self.event_cb)(RouterEvent::LockScreen { title, message, color });
                json!({ "ok": true, "data": { "locked": true }, "error": "" })
            }
            "UNLOCK_SCREEN" => {
                self.screen_locked.store(false, Ordering::SeqCst);
                (self.event_cb)(RouterEvent::UnlockScreen);
                json!({ "ok": true, "data": { "locked": false }, "error": "" })
            }
            "POWER_ACTION" => {
                let action = params.get("action").and_then(|v| v.as_str()).unwrap_or("");
                let delay = params.get("delay").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                if action == "cancel_shutdown" {
                    (self.event_cb)(RouterEvent::PowerCountdown {
                        action: "cancel".to_string(),
                        delay: 0,
                    });
                    let res = execute_power_action(action);
                    let ok = res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                    let err = if ok { "" } else { res.get("detail").and_then(|v| v.as_str()).unwrap_or("") };
                    return json!({ "ok": ok, "data": res, "error": err });
                }
                if (action == "shutdown" || action == "reboot") && delay > 0 {
                    (self.event_cb)(RouterEvent::PowerCountdown {
                        action: action.to_string(),
                        delay,
                    });
                    return json!({
                        "ok": true,
                        "data": { "ok": true, "detail": format!("Показан таймер ({delay} с) перед {action}") },
                        "error": ""
                    });
                }
                let res = execute_power_action(action);
                let ok = res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let err = if ok { "" } else { res.get("detail").and_then(|v| v.as_str()).unwrap_or("") };
                json!({ "ok": ok, "data": res, "error": err })
            }
            "SHOW_MESSAGE" => {
                let title = params
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Сообщение от учителя")
                    .to_string();
                let text = params
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                (self.event_cb)(RouterEvent::ShowMessage { title, text });
                json!({ "ok": true, "data": { "shown": true }, "error": "" })
            }
            "RESTRICT_SETTINGS" => {
                let enabled = params.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                let res = set_student_windows_restrictions(enabled);
                let ok = res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                let err = if ok { "" } else { res.get("detail").and_then(|v| v.as_str()).unwrap_or("") };
                json!({ "ok": ok, "data": res, "error": err })
            }
            "SELF_UPDATE" => {
                let requested_url = params
                    .get("url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let target_url = if !requested_url.is_empty() {
                    requested_url
                } else {
                    let check = tokio::task::spawn_blocking(|| check_latest_release(APP_VERSION))
                        .await
                        .ok();
                    let Some(chk) = check else {
                        return json!({ "ok": false, "data": {}, "error": "Ошибка проверки релиза" });
                    };
                    if !chk.error.is_empty() {
                        return json!({ "ok": false, "data": {}, "error": chk.error });
                    }
                    if !chk.has_update {
                        return json!({
                            "ok": true,
                            "data": { "updated": false, "detail": "Уже установлена последняя версия" },
                            "error": ""
                        });
                    }
                    chk.release
                        .and_then(|r| r.assets.get("ClassroomStudent.exe").cloned())
                        .unwrap_or_default()
                };

                let apply = tokio::task::spawn_blocking(move || {
                    download_and_apply_update(&target_url, true, false, |_got, _tot| {})
                })
                .await
                .unwrap_or_else(|e| cm_core::updater::UpdateApplyResult {
                    ok: false,
                    detail: String::new(),
                    error: format!("Update task failed: {e}"),
                    needs_exit: false,
                });

                if apply.ok && apply.needs_exit {
                    let cb = self.event_cb.clone();
                    tokio::spawn(async move {
                        // Wait so CMD_RESPONSE flushes cleanly to Teacher before exiting into updated exe
                        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                        (cb)(RouterEvent::SelfUpdateExit);
                    });
                }
                json!({
                    "ok": apply.ok,
                    "data": { "ok": apply.ok, "detail": apply.detail, "updated": apply.ok },
                    "error": apply.error
                })
            }
            _ => json!({
                "ok": false,
                "data": {},
                "error": format!("Неизвестная команда: {command}")
            }),
        }
    }
}
