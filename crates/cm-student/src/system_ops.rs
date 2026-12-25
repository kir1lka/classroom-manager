//! Student OS operations: system info, PowerShell UTF-8 execution, power actions, and Windows policies.

use cm_core::capture::list_monitors;
use cm_core::version::APP_VERSION;
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[cfg(windows)]
pub fn get_active_window_title() -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize]).trim().to_string()
    }
}

#[cfg(not(windows))]
pub fn get_active_window_title() -> String {
    String::new()
}

pub fn get_system_info() -> Value {
    let monitors = list_monitors();
    let (w, h) = monitors
        .first()
        .map(|m| (m.width, m.height))
        .unwrap_or((1920, 1080));
    json!({
        "hostname": cm_core::get_hostname(),
        "username": cm_core::get_username(),
        "os": cm_core::get_os_info(),
        "app_version": APP_VERSION,
        "cpu_count": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        "screen_width": w,
        "screen_height": h,
        "monitors": monitors,
        "active_window": get_active_window_title(),
    })
}

/// Execute a PowerShell command asynchronously with UTF-8 output and strict timeout guard.
pub async fn run_powershell(script: &str, timeout_secs: f64) -> Value {
    if script.trim().is_empty() {
        return json!({
            "returncode": -1,
            "stdout": "",
            "stderr": "Пустая команда"
        });
    }

    let wrapped = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
         $OutputEncoding = [System.Text.Encoding]::UTF8; \
         {script}"
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &wrapped])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "returncode": -1,
                "stdout": "",
                "stderr": format!("Не удалось запустить PowerShell: {e}")
            });
        }
    };

    let dur = Duration::from_secs_f64(timeout_secs.clamp(1.0, 300.0));
    match tokio::time::timeout(dur, child.wait_with_output()).await {
        Ok(Ok(out)) => json!({
            "returncode": out.status.code().unwrap_or(-1),
            "stdout": String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            "stderr": String::from_utf8_lossy(&out.stderr).trim_end().to_string(),
        }),
        Ok(Err(e)) => json!({
            "returncode": -1,
            "stdout": "",
            "stderr": format!("Ошибка выполнения PowerShell: {e}")
        }),
        Err(_) => json!({
            "returncode": -1,
            "stdout": "",
            "stderr": format!("Таймаут выполнения ({timeout_secs:.0} с)")
        }),
    }
}

/// Execute OS power action (`lock_os`, `reboot`, `shutdown`, `cancel_shutdown`).
pub fn execute_power_action(action: &str) -> Value {
    let act = action.trim().to_lowercase();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        match act.as_str() {
            "lock_os" => {
                // Use rundll32 user32.dll,LockWorkStation cleanly
                let ok = std::process::Command::new("rundll32.exe")
                    .args(["user32.dll,LockWorkStation"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .is_ok();
                json!({
                    "ok": ok,
                    "detail": if ok { "Сеанс Windows заблокирован" } else { "Не удалось заблокировать Windows" }
                })
            }
            "reboot" => {
                let res = std::process::Command::new("shutdown")
                    .args(["/r", "/t", "0", "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                let ok = res.map(|s| s.success()).unwrap_or(false);
                json!({
                    "ok": ok,
                    "detail": if ok { "Перезагрузка выполняется" } else { "Ошибка команды перезагрузки" }
                })
            }
            "shutdown" => {
                let res = std::process::Command::new("shutdown")
                    .args(["/s", "/t", "0", "/f"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                let ok = res.map(|s| s.success()).unwrap_or(false);
                json!({
                    "ok": ok,
                    "detail": if ok { "Выключение выполняется" } else { "Ошибка команды выключения" }
                })
            }
            "cancel_shutdown" => {
                let _ = std::process::Command::new("shutdown")
                    .args(["/a"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                json!({
                    "ok": true,
                    "detail": "Отмена выключения/перезагрузки отправлена"
                })
            }
            _ => json!({
                "ok": false,
                "detail": format!("Неизвестное действие питания: {action}")
            }),
        }
    }
    #[cfg(not(windows))]
    {
        json!({ "ok": true, "detail": format!("Simulated power action: {act}") })
    }
}

/// Enable or disable HKCU Windows policies blocking Settings, Control Panel, Task Manager, Win+R, Regedit.
pub fn set_student_windows_restrictions(enabled: bool) -> Value {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE,
        };

        const POLICIES: &[(&str, &str)] = &[
            (r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer", "NoControlPanel"),
            (r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer", "NoRun"),
            (r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "DisableTaskMgr"),
            (r"Software\Microsoft\Windows\CurrentVersion\Policies\System", "DisableRegistryTools"),
        ];

        for (subkey, val_name) in POLICIES {
            let wide_sub: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
            let wide_val: Vec<u16> = val_name.encode_utf16().chain(Some(0)).collect();
            unsafe {
                let mut hkey: HKEY = std::ptr::null_mut();
                if enabled {
                    let mut disp = 0u32;
                    let rc = RegCreateKeyExW(
                        HKEY_CURRENT_USER,
                        wide_sub.as_ptr(),
                        0,
                        std::ptr::null(),
                        REG_OPTION_NON_VOLATILE,
                        KEY_SET_VALUE,
                        std::ptr::null(),
                        &mut hkey,
                        &mut disp,
                    );
                    if rc == ERROR_SUCCESS && !hkey.is_null() {
                        let one: u32 = 1;
                        let _ = RegSetValueExW(
                            hkey,
                            wide_val.as_ptr(),
                            0,
                            REG_DWORD,
                            &one as *const u32 as *const u8,
                            std::mem::size_of::<u32>() as u32,
                        );
                        RegCloseKey(hkey);
                    } else {
                        return json!({
                            "ok": false,
                            "restricted": false,
                            "detail": format!("Ошибка реестра Windows (код {rc})")
                        });
                    }
                } else {
                    let rc = RegOpenKeyExW(
                        HKEY_CURRENT_USER,
                        wide_sub.as_ptr(),
                        0,
                        KEY_SET_VALUE,
                        &mut hkey,
                    );
                    if rc == ERROR_SUCCESS && !hkey.is_null() {
                        let _ = RegDeleteValueW(hkey, wide_val.as_ptr());
                        RegCloseKey(hkey);
                    }
                }
            }
        }
        let msg = if enabled {
            "Настройки Windows, Панель управления, Диспетчер задач и Win+R заблокированы"
        } else {
            "Ограничения настроек Windows сняты"
        };
        json!({ "ok": true, "restricted": enabled, "detail": msg })
    }
    #[cfg(not(windows))]
    {
        json!({ "ok": true, "restricted": enabled, "detail": "Non-Windows (simulated)" })
    }
}
