//! Zero-Python atomic Windows self-updater powered by GitHub Releases.
//! Uses direct running-executable rename (`current.exe` -> `current.exe.old`) + copy + relaunch,
//! with automatic `.old` cleanup on next boot and UAC fallback only for protected folders like `Program Files`.

use crate::version::{APP_VERSION, GITHUB_RELEASES_API};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub html_url: String,
    pub assets: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub has_update: bool,
    pub current_version: String,
    pub release: Option<ReleaseInfo>,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateApplyResult {
    pub ok: bool,
    pub detail: String,
    pub error: String,
    pub needs_exit: bool,
}

/// Parse `"v4.0.0"` or `"4.1.2-beta"` into `(major, minor, patch)`.
pub fn parse_version(raw: &str) -> (u64, u64, u64) {
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(n) = cur.parse::<u64>() {
                nums.push(n);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        if let Ok(n) = cur.parse::<u64>() {
            nums.push(n);
        }
    }
    (
        nums.first().copied().unwrap_or(0),
        nums.get(1).copied().unwrap_or(0),
        nums.get(2).copied().unwrap_or(0),
    )
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

/// Delete leftover `<current_exe>.old` created by a previous atomic self-update.
/// Runs quietly in a background thread so startup is never slowed down.
pub fn cleanup_old_executable() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old_path = old_exe_path(&exe);
    if !old_path.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..15 {
            if !old_path.exists() {
                break;
            }
            if fs::remove_file(&old_path).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(350));
        }
    });
}

fn old_exe_path(exe: &Path) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

/// Query GitHub Releases API (default `GITHUB_RELEASES_API`) for the latest release.
pub fn check_latest_release(current_version: &str) -> UpdateCheckResult {
    check_release_from_url(GITHUB_RELEASES_API, current_version)
}

pub fn check_release_from_url(api_url: &str, current_version: &str) -> UpdateCheckResult {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .build();
    let raw_json: Option<serde_json::Value> = agent
        .get(api_url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &format!("ClassroomManager/{current_version}"))
        .call()
        .ok()
        .and_then(|r| r.into_json().ok());

    let data = match raw_json {
        Some(v) => v,
        None => match fetch_json_via_powershell(api_url) {
            Ok(v) => v,
            Err(e) => {
                return UpdateCheckResult {
                    has_update: false,
                    current_version: current_version.to_string(),
                    release: None,
                    error: e,
                };
            }
        },
    };

    let tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() {
        return UpdateCheckResult {
            has_update: false,
            current_version: current_version.to_string(),
            release: None,
            error: "Не удалось получить тег последнего релиза".to_string(),
        };
    }

    let mut assets = HashMap::new();
    if let Some(arr) = data.get("assets").and_then(|v| v.as_array()) {
        for item in arr {
            if let (Some(name), Some(url)) = (
                item.get("name").and_then(|v| v.as_str()),
                item.get("browser_download_url").and_then(|v| v.as_str()),
            ) {
                if !name.trim().is_empty() && !url.trim().is_empty() {
                    assets.insert(name.trim().to_string(), url.trim().to_string());
                }
            }
        }
    }

    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer_version(&version, current_version);
    let info = ReleaseInfo {
        version,
        tag,
        notes: data
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        html_url: data
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        assets,
    };

    UpdateCheckResult {
        has_update,
        current_version: current_version.to_string(),
        release: Some(info),
        error: String::new(),
    }
}

#[cfg(windows)]
fn fetch_json_via_powershell(url: &str) -> Result<serde_json::Value, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let esc = url.replace('\'', "''");
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         (Invoke-WebRequest -Uri '{esc}' -Headers @{{Accept='application/vnd.github+json'}} -UseBasicParsing -TimeoutSec 12).Content"
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn fetch_json_via_powershell(_url: &str) -> Result<serde_json::Value, String> {
    Err("Не удалось подключиться к GitHub Releases".to_string())
}

/// Download a file to `dest_path` with progress callbacks and PowerShell proxy fallback.
pub fn download_file_to(
    download_url: &str,
    dest_path: &Path,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(90))
        .build();
    let direct_res = agent
        .get(download_url)
        .set("User-Agent", &format!("ClassroomManager/{APP_VERSION}"))
        .call();

    match direct_res {
        Ok(resp) => {
            let total = resp
                .header("Content-Length")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let mut reader = resp.into_reader();
            let mut out = File::create(dest_path).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; 128 * 1024];
            let mut received = 0u64;
            loop {
                let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                received += n as u64;
                on_progress(received, total);
            }
            out.flush().map_err(|e| e.to_string())?;
            Ok(())
        }
        Err(direct_err) => {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                let u = download_url.replace('\'', "''");
                let d = dest_path.to_string_lossy().replace('\'', "''");
                let cmd = format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                     Invoke-WebRequest -Uri '{u}' -OutFile '{d}' -UseBasicParsing -TimeoutSec 120"
                );
                let res = Command::new("powershell.exe")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("{direct_err}; PowerShell: {e}"))?;
                if res.status.success() && dest_path.exists() {
                    let size = fs::metadata(dest_path).map(|m| m.len()).unwrap_or(0);
                    on_progress(size, size);
                    return Ok(());
                }
                let stderr = String::from_utf8_lossy(&res.stderr).trim().to_string();
                Err(format!("{direct_err}; PowerShell: {stderr}"))
            }
            #[cfg(not(windows))]
            {
                Err(direct_err.to_string())
            }
        }
    }
}

/// Validate a downloaded PE executable (`MZ` header and minimum file size).
pub fn verify_pe_executable(path: &Path, min_bytes: u64) -> Result<u64, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Файл не найден: {e}"))?;
    if meta.len() < min_bytes {
        return Err(format!(
            "Скачанный файл слишком мал ({} байт) — загрузка прервана",
            meta.len()
        ));
    }
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 2];
    f.read_exact(&mut magic)
        .map_err(|e| format!("Не удалось прочитать заголовок: {e}"))?;
    if &magic != b"MZ" {
        return Err("Скачанный файл не является корректным Windows .exe (нет заголовка MZ)".to_string());
    }
    Ok(meta.len())
}

/// Replace `target_exe` atomically with `staged_exe`:
/// 1. Rename running `target_exe` -> `target_exe.old` (Windows allows renaming a running `.exe`!)
/// 2. Copy `staged_exe` -> `target_exe`
/// 3. Clean up `staged_exe`
/// Returns `Ok(true)` if replaced in place directly (no external scripts needed).
pub fn atomic_replace_executable(target_exe: &Path, staged_exe: &Path) -> std::io::Result<()> {
    let old = old_exe_path(target_exe);
    let _ = fs::remove_file(&old);
    if target_exe.exists() {
        fs::rename(target_exe, &old)?;
    }
    if let Err(err) = fs::copy(staged_exe, target_exe) {
        // Roll back immediately so user is never left without a binary!
        if old.exists() {
            let _ = fs::rename(&old, target_exe);
        }
        return Err(err);
    }
    let _ = fs::remove_file(staged_exe);
    Ok(())
}

/// Download a new `.exe` from `download_url`, atomically replace the running binary, and optionally relaunch.
pub fn download_and_apply_update(
    download_url: &str,
    relaunch: bool,
    allow_uac_elevation: bool,
    mut on_progress: impl FnMut(u64, u64),
) -> UpdateApplyResult {
    if download_url.trim().is_empty() {
        return UpdateApplyResult {
            ok: false,
            detail: String::new(),
            error: "Не указана ссылка для скачивания обновления.".to_string(),
            needs_exit: false,
        };
    }

    let Ok(current_exe) = std::env::current_exe() else {
        return UpdateApplyResult {
            ok: false,
            detail: String::new(),
            error: "Не удалось определить путь к текущему .exe".to_string(),
            needs_exit: false,
        };
    };

    let pid = std::process::id();
    let staged = std::env::temp_dir().join(format!("clrmgr_update_{pid}.exe"));
    if let Err(err) = download_file_to(download_url, &staged, &mut on_progress) {
        let _ = fs::remove_file(&staged);
        return UpdateApplyResult {
            ok: false,
            detail: String::new(),
            error: format!("Ошибка скачивания обновления: {err}"),
            needs_exit: false,
        };
    }

    let size_bytes = match verify_pe_executable(&staged, 500_000) {
        Ok(sz) => sz,
        Err(err) => {
            let _ = fs::remove_file(&staged);
            return UpdateApplyResult {
                ok: false,
                detail: String::new(),
                error: err,
                needs_exit: false,
            };
        }
    };

    // Fast atomic native replacement — ZERO PowerShell windows, ZERO PyInstaller _MEI bugs!
    match atomic_replace_executable(&current_exe, &staged) {
        Ok(()) => {
            if relaunch {
                let mut cmd = Command::new(&current_exe);
                if let Some(parent) = current_exe.parent() {
                    cmd.current_dir(parent);
                }
                // Strip any legacy PyInstaller vars just in case
                cmd.env_remove("_MEIPASS").env_remove("_MEIPASS2");
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                let _ = cmd.spawn();
            }
            UpdateApplyResult {
                ok: true,
                detail: format!(
                    "Обновление установлено ({:.1} МБ), перезапуск...",
                    (size_bytes as f64) / (1024.0 * 1024.0)
                ),
                error: String::new(),
                needs_exit: true,
            }
        }
        Err(err) => {
            #[cfg(windows)]
            if allow_uac_elevation {
                return launch_elevated_fallback(&current_exe, &staged, relaunch, size_bytes);
            }
            let _ = fs::remove_file(&staged);
            UpdateApplyResult {
                ok: false,
                detail: String::new(),
                error: format!(
                    "Нет прав на замену файла ({}): {err}",
                    current_exe.display()
                ),
                needs_exit: false,
            }
        }
    }
}

#[cfg(windows)]
fn launch_elevated_fallback(
    target_exe: &Path,
    staged_exe: &Path,
    relaunch: bool,
    size_bytes: u64,
) -> UpdateApplyResult {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    let pid = std::process::id();
    let tmp = std::env::temp_dir();
    let ps1_path = tmp.join(format!("clrmgr_elev_update_{pid}.ps1"));
    let log_path = tmp.join("classroom_updater.log");
    let t_esc = target_exe.to_string_lossy().replace('\'', "''");
    let s_esc = staged_exe.to_string_lossy().replace('\'', "''");
    let w_esc = target_exe
        .parent()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let l_esc = log_path.to_string_lossy().replace('\'', "''");
    let relaunch_line = if relaunch {
        format!("Start-Process -FilePath '{t_esc}' -WorkingDirectory '{w_esc}'\r\n")
    } else {
        String::new()
    };

    let script = format!(
        "$ErrorActionPreference = 'SilentlyContinue'\r\n\
         Add-Content -Path '{l_esc}' -Value \"$(Get-Date -Format s) ELEVATED START pid={pid} target={t_esc}\"\r\n\
         Wait-Process -Id {pid} -Timeout 5 -ErrorAction SilentlyContinue\r\n\
         Stop-Process -Id {pid} -Force -ErrorAction SilentlyContinue\r\n\
         Start-Sleep -Milliseconds 400\r\n\
         $old = '{t_esc}.old'\r\n\
         Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue\r\n\
         for ($i=0; $i -lt 25; $i++) {{\r\n\
           try {{\r\n\
             if (Test-Path -LiteralPath '{t_esc}') {{ Move-Item -LiteralPath '{t_esc}' -Destination $old -Force -ErrorAction SilentlyContinue }}\r\n\
             Copy-Item -LiteralPath '{s_esc}' -Destination '{t_esc}' -Force -ErrorAction Stop\r\n\
             Remove-Item -LiteralPath '{s_esc}' -Force -ErrorAction SilentlyContinue\r\n\
             break\r\n\
           }} catch {{ Start-Sleep -Milliseconds 350 }}\r\n\
         }}\r\n\
         {relaunch_line}\
         Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue\r\n"
    );
    if let Err(e) = fs::write(&ps1_path, script.as_bytes()) {
        let _ = fs::remove_file(staged_exe);
        return UpdateApplyResult {
            ok: false,
            detail: String::new(),
            error: format!("Не удалось создать скрипт обновления: {e}"),
            needs_exit: false,
        };
    }

    let op: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
    let file: Vec<u16> = "powershell.exe".encode_utf16().chain(Some(0)).collect();
    let params_str = format!(
        "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"",
        ps1_path.display()
    );
    let params: Vec<u16> = params_str.encode_utf16().chain(Some(0)).collect();

    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            0,
        )
    };
    if (rc as isize) <= 32 {
        let _ = fs::remove_file(staged_exe);
        let _ = fs::remove_file(&ps1_path);
        return UpdateApplyResult {
            ok: false,
            detail: String::new(),
            error: "Запрос прав администратора (UAC) был отклонён.".to_string(),
            needs_exit: false,
        };
    }

    UpdateApplyResult {
        ok: true,
        detail: format!(
            "Обновление ({:.1} МБ) применяется с правами администратора...",
            (size_bytes as f64) / (1024.0 * 1024.0)
        ),
        error: String::new(),
        needs_exit: true,
    }
}
