<div align="center">
  <img src="assets/teacher_icon.png" width="92" alt="Classroom Manager" />

  <h1>Classroom Manager 4.0</h1>

  <p><strong>Нативная система управления компьютерным классом для Windows LAN на <u>Rust + WebView2</u> в дизайне <u>Liquid Glass</u> — ноль Python, мгновенный запуск, 60 FPS по бинарному WebSocket, курсор преподавателя с рисованием со шлейфом, атомарное автообновление, мульти-кабинеты и встроенный MCP-сервер.</strong></p>

  <p>
    <a href="https://github.com/kir1lka/classroom-manager/releases/latest"><img src="https://img.shields.io/badge/Download-v4.0.0%20Setup%20(.exe)-0A84FF?logo=github" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Core-Rust%20%2B%20WebView2-DEA584?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/OS-Windows%2010%2F11-0078D6?logo=windows&logoColor=white" alt="Platform" />
    <img src="https://img.shields.io/badge/Stream-Up%20to%2060%20FPS-22C55E" alt="60 FPS" />
    <img src="https://img.shields.io/badge/Security-TLS%201.3%20%2B%20HMAC--SHA256-10B981" alt="Security" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-64748B" alt="License" /></a>
  </p>
</div>

---

## Быстрое скачивание готовых `.exe`

Все три приложения — **чистые нативные Windows `.exe`**, собранные на Rust (без Python и без PyInstaller). Скачайте нужный файл со страницы **[Последнего релиза (Releases)](https://github.com/kir1lka/classroom-manager/releases/latest)**:

| Приложение / Скрипт | Назначение | Куда устанавливать |
| :--- | :--- | :--- |
| **`ClassroomManagerSetup.exe`** | **Единый установщик «всё в одном»** (строго тёмный Liquid Glass без переключателя темы): ставит Учителя / Ученика / Оба, сам настраивает Брандмауэр Windows, автозагрузку, ярлыки + инструкция и диагностика | **Любой ПК** |
| **`ClassroomTeacher.exe`** | Консоль преподавателя (Тёмная / Светлая темы Liquid Glass, бинарный WebSocket 60 FPS, MCP-сервер) | ПК **учителя** |
| **`ClassroomStudent.exe`** | Лёгкий фоновый агент в трее с нативными Win32 `UpdateLayeredWindow` оверлеями | ПК **учеников** |
| **`setup_firewall.ps1`** | Ручное открытие портов TCP `45455` и UDP `45454` (в установщике выполняется автоматически) | ПК учителя |

---

## Скриншоты v4.0.0 (Liquid Glass)

### Панель учителя — Тёмная тема Aurora Mesh
![Панель учителя — тёмная тема Liquid Glass v4](docs/screenshots/v4_teacher_dark.png)

### Панель учителя — Светлая тема Crisp Frost
![Панель учителя — светлая тема Liquid Glass v4](docs/screenshots/v4_teacher_light.png)

### Полноэкранный HUD управления — 60 FPS, курсор преподавателя и рисование со шлейфом
![Полноэкранный HUD управления v4](docs/screenshots/v4_remote_hud.png)

### Настройки и живой предпросмотр экрана бана (автоподгонка шрифта)
![Настройки и предпросмотр экрана бана v4](docs/screenshots/v4_settings_ban.png)

### Единый установщик `ClassroomManagerSetup.exe` (строго тёмная тема)
![Единый установщик v4](docs/screenshots/v4_installer_dark.png)

---

## Что нового в версии 4.0.0

- **Полный переход на Rust + HTML/CSS/JavaScript (WebView2)** — без Python, без `_MEI*` ошибок PyInstaller, мгновенный старт.
- **Дизайн Liquid Glass с анимациями** — Aurora Mesh фон, матовые карточки с бликами, glossy ripple, FLIP-перестановка сетки при сортировке/перетаскивании/масштабе (`S / M / L / XL`), shake-отклик при ошибке пароля и тосты с убывающим индикатором.
- **Атомарное нативное автообновление** — прямая замена работающего `.exe` (`current.exe` → `current.exe.old`) с очисткой `.old` на следующем старте, UAC-фоллбэком для `Program Files` и таблицей версий всех подключённых учеников.
- **60 FPS без base64** — локальный Axum HTTP + бинарный WebSocket мост (`createImageBitmap` → `<canvas>`).
- **Улучшенное управление**:
  - `Наблюдение` / `Управление` / `Взять на себя` (блокировка мыши и клавиатуры ученика) / `Показать на ПК` (цветной курсор с подписью + интерактивные клики и ввод).
  - Выдвижная панель **рисования** (`Перо`, `Стрелка`, `Рамка`, `Круг`, `Линия`) с плавным исчезновением линии с конца.
  - Раскладко-независимая клавиатура (горячие клавиши работают одинаково на RU/EN) и гарантированный сброс клавиш/блокировки/хуков при закрытии окна или потере фокуса.
- **100% обратная совместимость** с `config.json` v3.5.5, протоколом v1–v3.5.5, несколькими кабинетами, мульти-учителями, кнопками `Экран 1/2`, таймером перед выключением/перезагрузкой, выборочной демонстрацией экрана и MCP-сервером (10 инструментов).

---

## Сборка и тестирование из исходников

Требуется **Windows 10/11**, **Rust stable** (`cargo`) и установленный **Microsoft Edge WebView2 Runtime** (встроен в Windows 10/11):

```powershell
# Клонирование
git clone https://github.com/kir1lka/classroom-manager.git
cd classroom-manager

# Запуск всех unit- и интеграционных TLS/MCP тестов
cargo test --workspace

# 3-ступенчатая release-сборка всех трёх .exe в dist\
powershell -ExecutionPolicy Bypass -File scripts\build_exe.ps1
```

### Структура репозитория

```text
classroom-manager/
├── Cargo.toml               # Rust workspace (cm-core, cm-teacher, cm-student, cm-installer)
├── assets/                  # Иконки приложений (.png / .ico)
├── crates/
│   ├── cm-core/             # Протокол, TLS/rustls + HMAC + scrypt, конфиг, GDI захват, автоапдейтер
│   ├── cm-teacher/          # TLS-сервер, MCP-сервер, Axum/WebSocket мост, перехват системных клавиш
│   ├── cm-student/          # Трей-агент, мульти-учитель, SendInput, Win32 оверлеи (курсор/рисование/бан/демо)
│   └── cm-installer/        # Нативный установщик со встроенными Teacher/Student EXE и setup_firewall.ps1
├── web/
│   ├── shared/              # Общая система Liquid Glass (liquid_glass.css, ui_kit.js)
│   ├── teacher/             # SPA учителя (index.html, teacher.css, teacher.js)
│   ├── student/             # Диалоги ученика (настройка, пароль, таймер питания)
│   └── installer/           # Строго тёмный установщик (без переключателя темы)
├── scripts/
│   ├── build_exe.ps1        # 3-ступенчатая сборка release .exe
│   └── setup_firewall.ps1   # Открытие LAN-портов TCP 45455 и UDP 45454
├── docs/                    # RELEASE_NOTES.md и скриншоты
└── .github/workflows/       # CI/CD автосборка и публикация релизов на GitHub
```

---

## Авторы и контрибьюторы

- **Kirill Blinov** ([@kir1lka](https://github.com/kir1lka)) — автор проекта и архитектура
- **Google AI Neon (Antigravity)** — соавтор редизайна Liquid Glass UI, Rust/WebView2 архитектуры v4.0, иконок, 60 FPS движка, установщика и встроенного MCP-сервера

## Лицензия

Проект распространяется под открытой лицензией **[MIT](LICENSE)** (`Copyright (c) 2026 Kirill Blinov & Google AI Neon`).
