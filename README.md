<div align="center">
  <img src="assets/teacher_icon.png" width="92" alt="Classroom Manager" />

  <h1>Classroom Manager 4.0</h1>

  <p><strong>Нативная система управления компьютерным классом для Windows LAN на <u>Rust + WebView2</u> в дизайне <u>Liquid Glass</u>: без Python, с мгновенным запуском, потоком до 60 FPS с видимым курсором, библиотекой команд PowerShell, сворачиваемой боковой панелью, атомарным автообновлением и встроенным MCP-сервером.</strong></p>

  <p>
    <a href="https://github.com/kir1lka/classroom-manager/releases/latest"><img src="https://img.shields.io/badge/Download-v4.0.1%20Setup%20(.exe)-0A84FF?logo=github" alt="Latest Release" /></a>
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

| Приложение или скрипт | Назначение | Куда устанавливать |
| :--- | :--- | :--- |
| **`ClassroomManagerSetup.exe`** | **Единый установщик** (строго тёмный Liquid Glass без переключателя темы): ставит Учителя, Ученика или оба приложения, сам настраивает Брандмауэр Windows, автозагрузку и ярлыки, включает инструкцию и диагностику | **Любой ПК** |
| **`ClassroomTeacher.exe`** | Консоль преподавателя (тёмная и светлая темы Liquid Glass, 60 FPS по бинарному WebSocket, библиотека команд PowerShell, MCP-сервер) | ПК **учителя** |
| **`ClassroomStudent.exe`** | Лёгкий фоновый агент в трее с нативными Win32 `UpdateLayeredWindow` оверлеями и быстрым декодером `zune-jpeg` | ПК **учеников** |
| **`setup_firewall.ps1`** | Ручное открытие портов TCP `45455` и UDP `45454` (в установщике выполняется автоматически) | ПК учителя |

---

## Скриншоты v4.0.1 (Liquid Glass)

### Панель учителя (тёмная тема Aurora Mesh)
![Панель учителя, тёмная тема Liquid Glass v4.0.1](docs/screenshots/v4_teacher_dark.png)

### Свёрнутая боковая панель (компактная колонка иконок 68px)
![Свёрнутая боковая панель v4.0.1](docs/screenshots/v4_teacher_collapsed.png)

### Студия сохранённых команд PowerShell
![Библиотека команд PowerShell v4.0.1](docs/screenshots/v4_powershell_studio.png)

### Полноэкранный HUD управления (60 FPS, пресеты качества, курсор и рисование)
![Полноэкранный HUD управления v4.0.1](docs/screenshots/v4_remote_hud.png)

### Настройки (готовые пресеты разрешения и живой предпросмотр экрана бана)
![Настройки и предпросмотр экрана бана v4.0.1](docs/screenshots/v4_settings_ban.png)

### Панель учителя (светлая тема Crisp Frost)
![Панель учителя, светлая тема Liquid Glass v4.0.1](docs/screenshots/v4_teacher_light.png)

### Единый установщик (строго тёмная тема)
![Единый установщик v4.0.1](docs/screenshots/v4_installer_dark.png)

---

## Ключевые возможности v4.0.1

- **Полностью нативный Rust + WebView2**: лёгкие `.exe` (~4 МБ), мгновенный запуск, отсутствие ошибок PyInstaller `_MEI*`.
- **60 FPS, высокая чёткость и курсор в демонстрации**: живое отображение курсора мыши в трансляции экрана учителя и при просмотре ученика, захват `SRCCOPY` без задержек на 4K, сглаженное масштабирование (`2×2` box и LUT bilinear), `4:4:4` субдискретизация для чёткого текста, фоновый `zune-jpeg` декодер у ученика и независимая неблокирующая рассылка каждому ПК.
- **Готовые пресеты качества (`Ширина × Высота`)**: `Оригинал 1:1`, `3840×2160`, `2560×1440`, `1920×1080` (60 FPS и Max 94%), `1600×900`, `1280×720` (60 FPS и Эконом), плюс тонкая настройка FPS и чёткости прямо в HUD просмотра ученика.
- **Студия сохранённых команд PowerShell**: создание, редактирование, сохранение и удаление сценариев в `config.json`, а также запуск в один клик из боковой панели **«Мои команды»** и из контекстного меню карточки ученика.
- **Гибкий интерфейс Liquid Glass**: сворачиваемая (`68px`) и растягиваемая (`248–380px`) боковая панель, парящие размытые шапки с мягким затуханием при прокрутке, кастомные стеклянные выпадающие списки, уведомления в правом нижнем углу, удобная кнопка **«Назад к классу»** и фирменная иконка окна.
- **Полная совместимость с v3.x**: `config.json` (включая старые списки `known_students` и `saved_commands`), несколько кабинетов, одновременное подключение к нескольким учителям, переключение мониторов `Экран 1/2` на карточке, таймер перед выключением/перезагрузкой, выборочная демонстрация, атомарное автообновление и встроенный MCP-сервер (10 инструментов, кнопка вкл/выкл).

---

## Сборка и тестирование из исходников

Требуется **Windows 10/11**, **Rust stable** (`cargo`) и **Microsoft Edge WebView2 Runtime** (встроен в Windows 10/11):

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
│   ├── cm-core/             # Протокол, TLS/rustls, HMAC, scrypt, конфиг, GDI захват с курсором, автоапдейтер
│   ├── cm-teacher/          # TLS-сервер, MCP-сервер, Axum/WebSocket мост, перехват системных клавиш
│   ├── cm-student/          # Трей-агент, мульти-учитель, SendInput, Win32 оверлеи и zune-jpeg демо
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
