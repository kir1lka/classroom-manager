//! Configuration persistence for Teacher and Student desktop applications.
//! Fully backward-compatible with legacy Python v3.x `config.json` files.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Return the configuration/log directory for the given role ("teacher" or "student").
/// Honors `CLASSROOM_DATA_DIR` for isolated testing.
pub fn get_app_data_dir(role: &str) -> PathBuf {
    let base = if let Ok(over) = std::env::var("CLASSROOM_DATA_DIR") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            PathBuf::from(trimmed)
        } else {
            default_data_base()
        }
    } else {
        default_data_base()
    };
    let target = base.join(role);
    let _ = fs::create_dir_all(&target);
    target
}

fn default_data_base() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ClassroomManager")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ClassroomEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SavedCommand {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub script: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct KnownStudent {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub os_info: String,
    #[serde(default)]
    pub classroom_id: String,
    #[serde(default)]
    pub app_version: String,
}

fn default_classroom_id() -> String {
    "Cab-101".to_string()
}
fn default_bind_host() -> String {
    "0.0.0.0".to_string()
}
fn default_tcp_port() -> u16 {
    45455
}
fn default_discovery_port() -> u16 {
    45454
}
fn default_mcp_port() -> u16 {
    45460
}
fn default_true() -> bool {
    true
}
fn default_theme() -> String {
    "dark".to_string()
}
fn default_sort_mode() -> String {
    "natural_asc".to_string()
}
fn default_card_width() -> u32 {
    326
}
fn default_thumb_fps() -> f64 {
    1.0
}
fn default_live_fps() -> f64 {
    30.0
}
fn default_thumb_width() -> u32 {
    480
}
fn default_live_width() -> u32 {
    1920
}
fn default_quality() -> u8 {
    88
}
fn default_demo_fps() -> f64 {
    30.0
}
fn default_sidebar_width() -> u32 {
    276
}
fn default_demo_monitor() -> i32 {
    1
}
fn default_pointer_color() -> String {
    "#FF2E93".to_string()
}
fn default_pointer_label() -> String {
    "Препод".to_string()
}
fn default_draw_fade() -> f64 {
    2.0
}
fn default_draw_width() -> u32 {
    5
}
fn default_lock_title() -> String {
    "ЗАБАНЕН".to_string()
}
fn default_lock_message() -> String {
    "срок бана: 1000 лет".to_string()
}
fn default_lock_color() -> String {
    "#FF453A".to_string()
}
fn default_power_countdown() -> u32 {
    15
}
fn default_hotkey() -> String {
    "Ctrl+Alt+Shift+M".to_string()
}
fn default_saved_commands() -> Vec<SavedCommand> {
    vec![
        SavedCommand {
            name: "Имя ПК, пользователь и IP".to_string(),
            script: "hostname; whoami; (Get-NetIPAddress -AddressFamily IPv4 | Where-Object {$_.IPAddress -notlike '127.*'}).IPAddress".to_string(),
        },
        SavedCommand {
            name: "Топ-10 процессов по памяти".to_string(),
            script: "Get-Process | Sort-Object WS -Descending | Select-Object -First 10 Name, Id, @{N='MB';E={[math]::Round($_.WS/1MB,1)}} | Format-Table -AutoSize".to_string(),
        },
        SavedCommand {
            name: "Закрыть все браузеры (Яндекс/Chrome/Edge)".to_string(),
            script: "Stop-Process -Name browser,chrome,msedge,opera,firefox -Force -ErrorAction SilentlyContinue; 'Готово'".to_string(),
        },
        SavedCommand {
            name: "Открыть сайт в браузере".to_string(),
            script: "Start-Process 'https://docs.python.org/3/'".to_string(),
        },
    ]
}

/// Lenient deserializer accepting float/int/string for integer fields in hand-edited JSON.
fn lenient_u16<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let n = match v {
        serde_json::Value::Number(num) => num.as_u64().or_else(|| num.as_f64().map(|f| f.round().max(0.0) as u64)),
        serde_json::Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    };
    Ok(n.unwrap_or(0).min(u16::MAX as u64) as u16)
}

fn lenient_f64<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let n = match v {
        serde_json::Value::Number(num) => num.as_f64(),
        serde_json::Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    };
    Ok(n.unwrap_or(0.0))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TeacherConfig {
    pub initialized: bool,
    pub password_hash: String,
    pub remember_login: bool,
    #[serde(default = "default_classroom_id")]
    pub classroom_id: String,
    pub class_secret: String,
    pub classrooms: Vec<ClassroomEntry>,
    #[serde(default = "default_bind_host")]
    pub bind_host: String,
    #[serde(default = "default_tcp_port", deserialize_with = "lenient_u16")]
    pub tcp_port: u16,
    #[serde(default = "default_discovery_port", deserialize_with = "lenient_u16")]
    pub discovery_port: u16,
    #[serde(default = "default_true")]
    pub discovery_enabled: bool,
    pub mcp_enabled: bool,
    #[serde(default = "default_mcp_port", deserialize_with = "lenient_u16")]
    pub mcp_port: u16,
    pub mcp_token: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_sort_mode")]
    pub grid_sort_mode: String,
    #[serde(default = "default_card_width")]
    pub grid_card_width: u32,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u32,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    pub grid_custom_order: HashMap<String, Vec<String>>,
    pub known_students: HashMap<String, KnownStudent>,
    pub student_preferred_monitors: HashMap<String, i32>,
    #[serde(default = "default_power_countdown")]
    pub power_countdown_seconds: u32,
    #[serde(default = "default_thumb_fps", deserialize_with = "lenient_f64")]
    pub thumb_fps: f64,
    #[serde(default = "default_live_fps", deserialize_with = "lenient_f64")]
    pub live_fps: f64,
    #[serde(default = "default_thumb_width")]
    pub thumb_width: u32,
    #[serde(default = "default_live_width")]
    pub live_width: u32,
    #[serde(default = "default_quality")]
    pub live_quality: u8,
    #[serde(default = "default_demo_fps", deserialize_with = "lenient_f64")]
    pub demo_fps: f64,
    #[serde(default = "default_live_width")]
    pub demo_width: u32,
    #[serde(default = "default_quality")]
    pub demo_quality: u8,
    #[serde(default = "default_true")]
    pub demo_fullscreen: bool,
    #[serde(default = "default_demo_monitor")]
    pub demo_monitor: i32,
    pub demo_title: String,
    #[serde(default = "default_pointer_color")]
    pub pointer_color: String,
    #[serde(default = "default_pointer_label")]
    pub pointer_label: String,
    #[serde(default = "default_pointer_color")]
    pub draw_color: String,
    #[serde(default = "default_draw_fade", deserialize_with = "lenient_f64")]
    pub draw_fade_seconds: f64,
    #[serde(default = "default_draw_width")]
    pub draw_width: u32,
    #[serde(default = "default_lock_title")]
    pub lock_title: String,
    #[serde(default = "default_lock_message")]
    pub lock_message: String,
    #[serde(default = "default_lock_color")]
    pub lock_color: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_saved_commands")]
    pub saved_commands: Vec<SavedCommand>,
}

impl Default for TeacherConfig {
    fn default() -> Self {
        Self {
            initialized: false,
            password_hash: String::new(),
            remember_login: false,
            classroom_id: default_classroom_id(),
            class_secret: String::new(),
            classrooms: Vec::new(),
            bind_host: default_bind_host(),
            tcp_port: default_tcp_port(),
            discovery_port: default_discovery_port(),
            discovery_enabled: true,
            mcp_enabled: false,
            mcp_port: default_mcp_port(),
            mcp_token: String::new(),
            theme: default_theme(),
            grid_sort_mode: default_sort_mode(),
            grid_card_width: default_card_width(),
            sidebar_width: default_sidebar_width(),
            sidebar_collapsed: false,
            grid_custom_order: HashMap::new(),
            known_students: HashMap::new(),
            student_preferred_monitors: HashMap::new(),
            power_countdown_seconds: default_power_countdown(),
            thumb_fps: default_thumb_fps(),
            live_fps: default_live_fps(),
            thumb_width: default_thumb_width(),
            live_width: default_live_width(),
            live_quality: default_quality(),
            demo_fps: default_demo_fps(),
            demo_width: default_live_width(),
            demo_quality: default_quality(),
            demo_fullscreen: true,
            demo_monitor: default_demo_monitor(),
            demo_title: String::new(),
            pointer_color: default_pointer_color(),
            pointer_label: default_pointer_label(),
            draw_color: default_pointer_color(),
            draw_fade_seconds: default_draw_fade(),
            draw_width: default_draw_width(),
            lock_title: default_lock_title(),
            lock_message: default_lock_message(),
            lock_color: default_lock_color(),
            auto_check_updates: true,
            saved_commands: default_saved_commands(),
        }
    }
}

impl TeacherConfig {
    /// Ensure at least the active classroom exists in `self.classrooms` and normalize entries.
    pub fn ensure_classrooms(&mut self) -> &Vec<ClassroomEntry> {
        let mut cleaned: Vec<ClassroomEntry> = Vec::new();
        let mut seen: Vec<String> = Vec::new();

        for entry in &self.classrooms {
            let rid = entry.id.trim().to_string();
            let sec = entry.secret.trim().to_string();
            if rid.is_empty() {
                continue;
            }
            let lower = rid.to_lowercase();
            if !seen.contains(&lower) {
                cleaned.push(ClassroomEntry { id: rid, secret: sec });
                seen.push(lower);
            }
        }

        let cur_id = {
            let t = self.classroom_id.trim();
            if t.is_empty() { "Cab-101".to_string() } else { t.to_string() }
        };
        let cur_sec = self.class_secret.trim().to_string();
        let cur_lower = cur_id.to_lowercase();

        if !seen.contains(&cur_lower) {
            cleaned.insert(0, ClassroomEntry { id: cur_id, secret: cur_sec });
        } else if let Some(item) = cleaned.iter_mut().find(|c| c.id.to_lowercase() == cur_lower) {
            if !cur_sec.is_empty() && item.secret != cur_sec {
                item.secret = cur_sec;
            } else if cur_sec.is_empty() && !item.secret.is_empty() {
                self.class_secret = item.secret.clone();
            }
            self.classroom_id = item.id.clone();
        }
        self.classrooms = cleaned;
        &self.classrooms
    }

    pub fn add_or_update_classroom(&mut self, room_id: &str, secret: &str) {
        let rid = room_id.trim();
        let sec = secret.trim();
        if rid.is_empty() {
            return;
        }
        self.ensure_classrooms();
        let lower = rid.to_lowercase();
        if let Some(item) = self.classrooms.iter_mut().find(|c| c.id.to_lowercase() == lower) {
            item.id = rid.to_string();
            item.secret = sec.to_string();
            if self.classroom_id.trim().to_lowercase() == lower {
                self.classroom_id = rid.to_string();
                self.class_secret = sec.to_string();
            }
            return;
        }
        self.classrooms.push(ClassroomEntry {
            id: rid.to_string(),
            secret: sec.to_string(),
        });
    }

    pub fn set_active_classroom(&mut self, room_id: &str) -> bool {
        let lower = room_id.trim().to_lowercase();
        self.ensure_classrooms();
        if let Some(item) = self.classrooms.iter().find(|c| c.id.to_lowercase() == lower).cloned() {
            self.classroom_id = item.id;
            self.class_secret = item.secret;
            return true;
        }
        false
    }

    pub fn remove_classroom(&mut self, room_id: &str) -> bool {
        self.ensure_classrooms();
        if self.classrooms.len() <= 1 {
            return false;
        }
        let lower = room_id.trim().to_lowercase();
        let before = self.classrooms.len();
        self.classrooms.retain(|c| c.id.to_lowercase() != lower);
        if self.classrooms.len() == before {
            return false;
        }
        if self.classroom_id.trim().to_lowercase() == lower {
            self.classroom_id = self.classrooms[0].id.clone();
            self.class_secret = self.classrooms[0].secret.clone();
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StudentConfig {
    pub initialized: bool,
    pub admin_password_hash: String,
    #[serde(default = "default_classroom_id")]
    pub classroom_id: String,
    pub class_secret: String,
    #[serde(default = "default_true")]
    pub discovery_enabled: bool,
    #[serde(default = "default_discovery_port", deserialize_with = "lenient_u16")]
    pub discovery_port: u16,
    pub manual_host: String,
    #[serde(default = "default_tcp_port", deserialize_with = "lenient_u16")]
    pub manual_port: u16,
    pub last_server_host: String,
    pub last_server_name: String,
    #[serde(default = "default_tcp_port", deserialize_with = "lenient_u16")]
    pub last_server_port: u16,
    pub pinned_fingerprint: String,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    pub display_name: String,
}

impl Default for StudentConfig {
    fn default() -> Self {
        Self {
            initialized: false,
            admin_password_hash: String::new(),
            classroom_id: default_classroom_id(),
            class_secret: String::new(),
            discovery_enabled: true,
            discovery_port: default_discovery_port(),
            manual_host: String::new(),
            manual_port: default_tcp_port(),
            last_server_host: String::new(),
            last_server_name: String::new(),
            last_server_port: default_tcp_port(),
            pinned_fingerprint: String::new(),
            hotkey: default_hotkey(),
            display_name: String::new(),
        }
    }
}

/// Load JSON configuration from disk, recovering from `.bak` backup if the main file is corrupted.
pub fn load_config<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    if let Some(cfg) = try_load_json::<T>(path) {
        return cfg;
    }
    let bak_path = path.with_extension("json.bak");
    if let Some(cfg) = try_load_json::<T>(&bak_path) {
        tracing::warn!("Recovered config from backup: {}", bak_path.display());
        return cfg;
    }
    T::default()
}

fn try_load_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    // Strip UTF-8 BOM if a user hand-edited the file with Notepad/PowerShell
    let cleaned = text.trim_start_matches('\u{feff}');
    serde_json::from_str::<T>(cleaned).ok()
}

/// Atomically persist configuration JSON to disk, preserving a `.bak` copy of the last valid file.
pub fn save_config<T: Serialize>(path: &Path, cfg: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    if path.exists() {
        let bak_path = path.with_extension("json.bak");
        let _ = fs::copy(path, bak_path);
    }
    let tmp_path = path.with_extension("tmp");
    fs::write(&tmp_path, json.as_bytes())?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Natural alphanumeric sort key so PC1, PC2, ..., PC10 sort in human order.
pub fn natural_sort_key(text: &str) -> Vec<(u8, String, u64)> {
    let mut parts = Vec::new();
    let lower = text.to_lowercase();
    let mut chars = lower.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_digit() {
            let mut num_str = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() {
                    num_str.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let num = num_str.parse::<u64>().unwrap_or(u64::MAX);
            parts.push((0, String::new(), num));
        } else {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if !c.is_ascii_digit() {
                    s.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            parts.push((1, s, 0));
        }
    }
    parts
}
