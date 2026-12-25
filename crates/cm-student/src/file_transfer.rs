//! Chunked incoming file receiver with SHA-256 verification and preset Windows folders.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Resolve preset tokens (`@desktop`, `@downloads`, `@documents`, `@public_desktop`) or custom path.
pub fn resolve_destination_dir(dest_spec: &str) -> std::io::Result<PathBuf> {
    let spec = {
        let t = dest_spec.trim();
        if t.is_empty() { "@desktop" } else { t }
    };
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let target = match spec.to_lowercase().as_str() {
        "@desktop" => home.join("Desktop"),
        "@downloads" => home.join("Downloads"),
        "@documents" => home.join("Documents"),
        "@public_desktop" => {
            let pub_dir = std::env::var_os("PUBLIC")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.clone());
            pub_dir.join("Desktop")
        }
        _ => PathBuf::from(expand_env_vars(spec)),
    };
    fs::create_dir_all(&target)?;
    Ok(target)
}

fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Ok(val) = std::env::var(&name) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(&name);
                    out.push('%');
                }
                i += end + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    for idx in 1..10_000 {
        let name = if ext.is_empty() {
            format!("{stem} ({idx})")
        } else {
            format!("{stem} ({idx}).{ext}")
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

struct ActiveTransfer {
    final_path: PathBuf,
    part_path: PathBuf,
    expected_size: u64,
    expected_sha256: String,
    overwrite: bool,
    open_after: bool,
    file: File,
    hasher: Sha256,
    received: u64,
}

#[derive(Default)]
pub struct FileTransferReceiver {
    active: HashMap<String, ActiveTransfer>,
}

impl FileTransferReceiver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Prepare temp `.part` file. Returns `Some(error_json)` on immediate failure.
    pub fn start_transfer(&mut self, meta: &Value) -> Option<Value> {
        let transfer_id = meta.get("transfer_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let raw_name = meta.get("filename").and_then(|v| v.as_str()).unwrap_or("").trim();
        let safe_name = Path::new(raw_name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if transfer_id.is_empty() || safe_name.is_empty() || safe_name == "." || safe_name == ".." {
            return Some(json!({
                "transfer_id": transfer_id,
                "ok": false,
                "error": "Некорректное имя файла"
            }));
        }

        let dest_spec = meta.get("dest_dir").and_then(|v| v.as_str()).unwrap_or("@desktop");
        let expected_size = meta.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let expected_sha256 = meta
            .get("sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let overwrite = meta.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(true);
        let open_after = meta.get("open_after").and_then(|v| v.as_bool()).unwrap_or(false);

        let dest_dir = match resolve_destination_dir(dest_spec) {
            Ok(d) => d,
            Err(e) => {
                return Some(json!({
                    "transfer_id": transfer_id,
                    "ok": false,
                    "error": format!("Нет доступа к папке: {e}")
                }));
            }
        };

        let mut final_path = dest_dir.join(&safe_name);
        if !overwrite {
            final_path = unique_path(&final_path);
        }
        let short_id = &transfer_id[..transfer_id.len().min(8)];
        let part_path = dest_dir.join(format!(".{safe_name}.{short_id}.part"));

        let file = match File::create(&part_path) {
            Ok(f) => f,
            Err(e) => {
                return Some(json!({
                    "transfer_id": transfer_id,
                    "ok": false,
                    "error": format!("Не удалось создать временный файл: {e}")
                }));
            }
        };

        self.active.insert(
            transfer_id,
            ActiveTransfer {
                final_path,
                part_path,
                expected_size,
                expected_sha256,
                overwrite,
                open_after,
                file,
                hasher: Sha256::new(),
                received: 0,
            },
        );
        None
    }

    pub fn write_chunk(&mut self, transfer_id: &str, chunk: &[u8]) {
        if let Some(tx) = self.active.get_mut(transfer_id) {
            if tx.file.write_all(chunk).is_ok() {
                tx.hasher.update(chunk);
                tx.received += chunk.len() as u64;
            }
        }
    }

    pub fn finish_transfer(&mut self, transfer_id: &str) -> Value {
        let Some(mut tx) = self.active.remove(transfer_id) else {
            return json!({
                "transfer_id": transfer_id,
                "ok": false,
                "error": "Передача не найдена"
            });
        };
        let _ = tx.file.flush();
        drop(tx.file);

        if tx.expected_size > 0 && tx.received != tx.expected_size {
            let _ = fs::remove_file(&tx.part_path);
            return json!({
                "transfer_id": transfer_id,
                "ok": false,
                "error": format!("Несовпадение размера ({} из {} байт)", tx.received, tx.expected_size)
            });
        }

        let actual_hash = hex::encode(tx.hasher.finalize()).to_lowercase();
        if !tx.expected_sha256.is_empty() && actual_hash != tx.expected_sha256 {
            let _ = fs::remove_file(&tx.part_path);
            return json!({
                "transfer_id": transfer_id,
                "ok": false,
                "error": "Ошибка контрольной суммы SHA-256"
            });
        }

        let target = if tx.overwrite {
            tx.final_path
        } else {
            unique_path(&tx.final_path)
        };
        if let Err(e) = fs::rename(&tx.part_path, &target) {
            let _ = fs::remove_file(&tx.part_path);
            return json!({
                "transfer_id": transfer_id,
                "ok": false,
                "error": format!("Не удалось сохранить файл: {e}")
            });
        }

        if tx.open_after {
            open_file_with_shell(&target);
        }

        json!({
            "transfer_id": transfer_id,
            "ok": true,
            "saved_path": target.to_string_lossy(),
            "bytes": tx.received
        })
    }

    pub fn cleanup_all(&mut self) {
        for (_id, tx) in self.active.drain() {
            drop(tx.file);
            let _ = fs::remove_file(&tx.part_path);
        }
    }
}

#[cfg(windows)]
fn open_file_with_shell(path: &Path) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let file: Vec<u16> = path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn open_file_with_shell(_path: &Path) {}
