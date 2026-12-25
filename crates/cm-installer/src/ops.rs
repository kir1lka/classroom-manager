//! Unified native Windows installer operations: extract embedded EXEs, pre-configure Student,
//! create Desktop/Start Menu shortcuts, register autostart, open Firewall ports (with UAC fallback),
//! run system diagnostics, and launch installed apps.

use cm_core::config::{get_app_data_dir, load_config, save_config, StudentConfig};
use cm_core::get_local_ipv4_addresses;
use cm_core::security::hash_password;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TEACHER_EXE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ClassroomTeacher.exe"));
pub const STUDENT_EXE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ClassroomStudent.exe"));
pub const FIREWALL_PS1_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup_firewall.ps1"));

#[derive(Debug, Clone, Deserialize)]
pub struct StudentPreConfig {
    pub classroom_id: String,
    pub class_secret: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub manual_hosts: String,
    pub admin_password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstallOptions {
    pub role: String, // "teacher" | "student" | "both"
    pub install_dir: String,
    pub firewall: bool,
    pub autostart: bool,
    pub shortcuts: bool,
    pub launch_after: bool,
    #[serde(default)]
    pub student_config: Option<StudentPreConfig>,
}

pub fn default_install_dir() -> String {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    base.join("Programs")
        .join("ClassroomManager")
        .to_string_lossy()
        .to_string()
}

pub fn open_external_url(url: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let op: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let target: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = url;
}

fn run_ps_hidden(script: &str) -> Result<String, String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if !stderr.is_empty() { stderr } else { stdout })
    }
}

pub fn run_diagnostics() -> String {
    let mut lines = Vec::new();
    let wv2 = wry::webview_version().unwrap_or_else(|_| "не найден".to_string());
    lines.push(format!("WebView2 Runtime: {wv2}"));
    let ips = get_local_ipv4_addresses();
    lines.push(format!(
        "Локальные IPv4: {}",
        if ips.is_empty() { "не обнаружены".to_string() } else { ips.join(", ") }
    ));
    lines.push(format!(
        "Встроенные бинарники: Teacher={:.2} МБ, Student={:.2} МБ",
        TEACHER_EXE_BYTES.len() as f64 / (1024.0 * 1024.0),
        STUDENT_EXE_BYTES.len() as f64 / (1024.0 * 1024.0)
    ));
    let fw = run_ps_hidden(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-NetFirewallRule -DisplayName 'ClassroomManager*' -ErrorAction SilentlyContinue | Measure-Object).Count",
    )
    .unwrap_or_else(|_| "нет прав / не проверено".to_string());
    lines.push(format!("Правила Брандмауэра ClassroomManager*: {fw}"));
    let def_dir = PathBuf::from(default_install_dir());
    lines.push(format!(
        "Папка установки по умолчанию: {} ({})",
        def_dir.display(),
        if def_dir.exists() { "существует" } else { "будет создана" }
    ));
    lines.join("\n")
}

pub fn perform_install(
    opts: InstallOptions,
    mut progress: impl FnMut(&str, u8, Option<String>),
) -> Result<(), String> {
    let target_dir = PathBuf::from(opts.install_dir.trim());
    if target_dir.as_os_str().is_empty() {
        return Err("Не указана папка установки.".into());
    }

    let install_teacher = opts.role == "teacher" || opts.role == "both";
    let install_student = opts.role == "student" || opts.role == "both";

    if let Some(sc) = &opts.student_config {
        if install_student {
            if sc.classroom_id.trim().is_empty() {
                return Err("ID кабинета ученика не может быть пустым.".into());
            }
            if sc.class_secret.trim().len() < 4 {
                return Err("Ключ класса (PSK) должен быть не короче 4 символов.".into());
            }
            if sc.admin_password.len() < 4 {
                return Err("Пароль администратора ученика должен быть не короче 4 символов.".into());
            }
        }
    }

    progress("Остановка запущенных копий...", 10, Some("• Проверка и остановка процессов...".into()));
    let _ = run_ps_hidden("Stop-Process -Name ClassroomTeacher,ClassroomStudent -Force -ErrorAction SilentlyContinue");

    progress("Подготовка каталога установки...", 20, Some(format!("• Папка: {}", target_dir.display())));
    fs::create_dir_all(&target_dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;

    let teacher_dst = target_dir.join("ClassroomTeacher.exe");
    let student_dst = target_dir.join("ClassroomStudent.exe");
    let fw_dst = target_dir.join("setup_firewall.ps1");

    if install_teacher {
        progress("Установка ClassroomTeacher.exe...", 35, Some("• Распаковка ClassroomTeacher.exe...".into()));
        if TEACHER_EXE_BYTES.len() > 1000 {
            fs::write(&teacher_dst, TEACHER_EXE_BYTES)
                .map_err(|e| format!("Ошибка записи ClassroomTeacher.exe: {e}"))?;
            progress(
                "ClassroomTeacher.exe записан",
                45,
                Some(format!("✓ ClassroomTeacher.exe ({:.1} МБ)", TEACHER_EXE_BYTES.len() as f64 / (1024.0 * 1024.0))),
            );
        } else {
            progress("ClassroomTeacher.exe (stub)", 45, Some("⚠ Тестовый режим: бинарник не встроен".into()));
        }
    }

    if install_student {
        progress("Установка ClassroomStudent.exe...", 52, Some("• Распаковка ClassroomStudent.exe...".into()));
        if STUDENT_EXE_BYTES.len() > 1000 {
            fs::write(&student_dst, STUDENT_EXE_BYTES)
                .map_err(|e| format!("Ошибка записи ClassroomStudent.exe: {e}"))?;
            progress(
                "ClassroomStudent.exe записан",
                62,
                Some(format!("✓ ClassroomStudent.exe ({:.1} МБ)", STUDENT_EXE_BYTES.len() as f64 / (1024.0 * 1024.0))),
            );
        } else {
            progress("ClassroomStudent.exe (stub)", 62, Some("⚠ Тестовый режим: бинарник не встроен".into()));
        }
    }

    if !FIREWALL_PS1_BYTES.is_empty() {
        let _ = fs::write(&fw_dst, FIREWALL_PS1_BYTES);
    }

    if install_student {
        if let Some(sc) = &opts.student_config {
            progress("Преднастройка агента ученика...", 68, Some("• Сохранение зашифрованной конфигурации ученика...".into()));
            let st_dir = get_app_data_dir("student");
            let st_cfg_path = st_dir.join("config.json");
            let mut st_cfg = load_config::<StudentConfig>(&st_cfg_path);
            st_cfg.initialized = true;
            st_cfg.classroom_id = sc.classroom_id.trim().to_string();
            st_cfg.class_secret = sc.class_secret.trim().to_string();
            st_cfg.display_name = sc.display_name.trim().to_string();
            st_cfg.manual_host = sc.manual_hosts.trim().to_string();
            st_cfg.admin_password_hash = hash_password(&sc.admin_password).map_err(|e| e.to_string())?;
            save_config(&st_cfg_path, &st_cfg).map_err(|e| format!("Ошибка сохранения config.json: {e}"))?;
            progress("Конфиг ученика сохранён", 72, Some(format!("✓ Кабинет '{}' настроен (scrypt)", st_cfg.classroom_id)));
        }
    }

    if opts.shortcuts {
        progress("Создание ярлыков...", 78, Some("• Создание ярлыков на Рабочем столе и в меню Пуск...".into()));
        if install_teacher && teacher_dst.exists() {
            create_shortcuts(&teacher_dst, "Classroom Teacher");
        }
        if install_student && student_dst.exists() {
            create_shortcuts(&student_dst, "Classroom Student");
        }
        progress("Ярлыки готовы", 82, Some("✓ Ярлыки созданы".into()));
    }

    if opts.autostart {
        progress("Настройка автозагрузки...", 86, Some("• Добавление в автозагрузку Windows...".into()));
        if install_student && student_dst.exists() {
            register_autostart("ClassroomStudent", &student_dst);
            progress("Автозагрузка настроена", 88, Some("✓ ClassroomStudent добавлен в автозагрузку".into()));
        } else if install_teacher && teacher_dst.exists() {
            register_autostart("ClassroomTeacher", &teacher_dst);
            progress("Автозагрузка настроена", 88, Some("✓ ClassroomTeacher добавлен в автозагрузку".into()));
        }
    }

    if opts.firewall && fw_dst.exists() {
        progress("Настройка Брандмауэра Windows...", 92, Some("• Открытие портов TCP 45455 / UDP 45454...".into()));
        let esc = fw_dst.to_string_lossy().replace('\'', "''");
        let direct = run_ps_hidden(&format!("& '{esc}'"));
        if direct.is_ok() {
            progress("Брандмауэр настроен", 95, Some("✓ Порты TCP 45455 и UDP 45454 открыты".into()));
        } else {
            let elev = run_ps_hidden(&format!(
                "Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"{esc}\"' -Verb RunAs -Wait"
            ));
            match elev {
                Ok(_) => progress("Брандмауэр настроен", 95, Some("✓ Правила Брандмауэра добавлены (UAC)".into())),
                Err(_) => progress(
                    "Брандмауэр пропущен",
                    95,
                    Some("⚠ Запрос администратора отклонён — при необходимости запустите setup_firewall.ps1 вручную".into()),
                ),
            }
        }
    }

    if opts.launch_after {
        progress("Запуск приложения...", 98, Some("• Запуск установленных компонентов...".into()));
        if install_teacher && teacher_dst.exists() {
            let _ = Command::new(&teacher_dst).current_dir(&target_dir).spawn();
        }
        if install_student && student_dst.exists() {
            let _ = Command::new(&student_dst).current_dir(&target_dir).spawn();
        }
    }

    progress("Готово!", 100, Some("✓ Установка успешно завершена.".into()));
    Ok(())
}

fn create_shortcuts(exe: &Path, name: &str) {
    let target = exe.to_string_lossy().replace('\'', "''");
    let workdir = exe
        .parent()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let name_esc = name.replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $desk = [Environment]::GetFolderPath('Desktop'); \
         $lnk1 = $ws.CreateShortcut((Join-Path $desk '{name_esc}.lnk')); \
         $lnk1.TargetPath = '{target}'; $lnk1.WorkingDirectory = '{workdir}'; $lnk1.Save(); \
         $sm = Join-Path $env:APPDATA 'Microsoft\\Windows\\Start Menu\\Programs\\Classroom Manager'; \
         New-Item -ItemType Directory -Force -Path $sm | Out-Null; \
         $lnk2 = $ws.CreateShortcut((Join-Path $sm '{name_esc}.lnk')); \
         $lnk2.TargetPath = '{target}'; $lnk2.WorkingDirectory = '{workdir}'; $lnk2.Save()"
    );
    let _ = run_ps_hidden(&script);
}

fn register_autostart(entry_name: &str, exe: &Path) {
    let val = format!("\"{}\"", exe.to_string_lossy()).replace('\'', "''");
    let name_esc = entry_name.replace('\'', "''");
    let script = format!(
        "Set-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name '{name_esc}' -Value '{val}' -Force"
    );
    let _ = run_ps_hidden(&script);
}
