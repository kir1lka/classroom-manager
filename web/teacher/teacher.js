/* Classroom Manager v4.0.3 — Teacher Liquid Glass SPA
 * Zero external CDNs, binary WebSocket 60 FPS, FLIP choreography, Saved Commands Studio,
 * Collapsible/Resizable Sidebar, custom glass selects, blur scroll masks, clean Russian copy.
 */
(function () {
  "use strict";

  const U = window.CMUI;
  const SWATCHES = ["#FF2E93", "#0A84FF", "#30D158", "#FF9F0A", "#BF5AF2", "#FF453A"];
  const SCALE_MIN_W = 220;
  const SCALE_MAX_W = 520;
  const SCALE_LABELS = ["S", "M", "L", "XL"];
  const SIDEBAR_MIN = 248;
  const SIDEBAR_MAX = 380;
  const SIDEBAR_DEFAULT = 276;

  // Ready-made stream quality presets (width = 0 means native 1:1)
  const STREAM_PRESETS = [
    { id: "native_60", title: "Оригинал 1:1", label: "Оригинал 1:1, 60 FPS, 90%", res: "Оригинал 1:1", width: 0, fps: 60, quality: 90 },
    { id: "uhd_30", title: "4K UHD", label: "4K (3840×2160), 30 FPS, 92%", res: "3840×2160", width: 3840, fps: 30, quality: 92 },
    { id: "qhd_60", title: "2K QHD", label: "2K (2560×1440), 60 FPS, 88%", res: "2560×1440", width: 2560, fps: 60, quality: 88 },
    { id: "fhd_60", title: "Full HD 60", label: "Full HD (1920×1080), 60 FPS, 86%", res: "1920×1080", width: 1920, fps: 60, quality: 86 },
    { id: "fhd_30_max", title: "Full HD Max", label: "Full HD (1920×1080), 30 FPS, 94%", res: "1920×1080", width: 1920, fps: 30, quality: 94 },
    { id: "hdplus_60", title: "HD+ 60", label: "HD+ (1600×900), 60 FPS, 82%", res: "1600×900", width: 1600, fps: 60, quality: 82 },
    { id: "hd_60", title: "HD 60", label: "HD (1280×720), 60 FPS, 78%", res: "1280×720", width: 1280, fps: 60, quality: 78 },
    { id: "eco_20", title: "Эконом", label: "Эконом (1280×720), 20 FPS, 68%", res: "1280×720", width: 1280, fps: 20, quality: 68 },
  ];

  const RES_OPTIONS = [
    { value: "0", label: "Оригинал 1:1 (без сжатия)" },
    { value: "3840", label: "3840×2160 (4K UHD)" },
    { value: "2560", label: "2560×1440 (2K QHD)" },
    { value: "1920", label: "1920×1080 (Full HD)" },
    { value: "1600", label: "1600×900 (HD+)" },
    { value: "1280", label: "1280×720 (HD)" },
  ];

  const STARTER_TEMPLATES = [
    { name: "Закрыть браузеры", script: "Stop-Process -Name browser,chrome,msedge,opera,firefox -Force -ErrorAction SilentlyContinue; 'Готово'" },
    { name: "Топ-10 процессов по памяти", script: "Get-Process | Sort-Object WS -Descending | Select-Object -First 10 Name, Id, @{N='MB';E={[math]::Round($_.WS/1MB,1)}} | Format-Table -AutoSize" },
    { name: "Свободное место на дисках", script: "Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{N='Free_GB';E={[math]::Round($_.Free/1GB,1)}}, @{N='Used_GB';E={[math]::Round($_.Used/1GB,1)}}" },
    { name: "Имя ПК, пользователь и IP", script: "hostname; whoami; (Get-NetIPAddress -AddressFamily IPv4 | Where-Object {$_.IPAddress -notlike '127.*'}).IPAddress" },
    { name: "Очистить папку Temp", script: "Remove-Item -Path \"$env:TEMP\\*\" -Recurse -Force -ErrorAction SilentlyContinue; 'Готово'" },
  ];

  const MCP_TOOLS = [
    ["list_classrooms", "Показать список кабинетов и текущий активный кабинет."],
    ["list_students", "Список всех подключённых ПК учеников."],
    ["get_system_info", "Системная информация, мониторы, активное окно и версия."],
    ["run_powershell", "Выполнить PowerShell-скрипт (UTF-8) на одном ПК."],
    ["run_powershell_all", "Массово выполнить PowerShell на всём классе или кабинете."],
    ["send_message", "Показать сообщение на экране ученика или класса."],
    ["set_screen_lock", "Забанить или разбанить экран одного ПК или класса."],
    ["send_file", "Передать локальный файл на ПК учеников (SHA-256)."],
    ["write_remote_file", "Создать файл из текста или base64 и отправить ученикам."],
    ["browse_local_files", "Просмотр локальных папок учителя (@desktop, @downloads)."],
  ];

  const CODE_TO_WIN32 = {
    Backspace: [0x08, 0x0E, false], Tab: [0x09, 0x0F, false], Enter: [0x0D, 0x1C, false],
    ShiftLeft: [0xA0, 0x2A, false], ShiftRight: [0xA1, 0x36, false],
    ControlLeft: [0xA2, 0x1D, false], ControlRight: [0xA3, 0x1D, true],
    AltLeft: [0xA4, 0x38, false], AltRight: [0xA5, 0x38, true],
    Pause: [0x13, 0x45, false], CapsLock: [0x14, 0x3A, false], Escape: [0x1B, 0x01, false],
    Space: [0x20, 0x39, false],
    PageUp: [0x21, 0x49, true], PageDown: [0x22, 0x51, true],
    End: [0x23, 0x4F, true], Home: [0x24, 0x47, true],
    ArrowLeft: [0x25, 0x4B, true], ArrowUp: [0x26, 0x48, true],
    ArrowRight: [0x27, 0x4D, true], ArrowDown: [0x28, 0x50, true],
    PrintScreen: [0x2C, 0x37, true], Insert: [0x2D, 0x52, true], Delete: [0x2E, 0x53, true],
    MetaLeft: [0x5B, 0x5B, true], MetaRight: [0x5C, 0x5C, true], ContextMenu: [0x5D, 0x5D, true],
    NumLock: [0x90, 0x45, true], ScrollLock: [0x91, 0x46, false],
    Semicolon: [0xBA, 0x27, false], Equal: [0xBB, 0x0D, false], Comma: [0xBC, 0x33, false],
    Minus: [0xBD, 0x0C, false], Period: [0xBE, 0x34, false], Slash: [0xBF, 0x35, false],
    Backquote: [0xC0, 0x29, false], BracketLeft: [0xDB, 0x1A, false],
    Backslash: [0xDC, 0x2B, false], BracketRight: [0xDD, 0x1B, false], Quote: [0xDE, 0x28, false],
    Numpad0: [0x60, 0x52, false], Numpad1: [0x61, 0x4F, false], Numpad2: [0x62, 0x50, false],
    Numpad3: [0x63, 0x51, false], Numpad4: [0x64, 0x4B, false], Numpad5: [0x65, 0x4C, false],
    Numpad6: [0x66, 0x4D, false], Numpad7: [0x67, 0x47, false], Numpad8: [0x68, 0x48, false],
    Numpad9: [0x69, 0x49, false], NumpadMultiply: [0x6A, 0x37, false],
    NumpadAdd: [0x6B, 0x4E, false], NumpadSubtract: [0x6D, 0x4A, false],
    NumpadDecimal: [0x6E, 0x53, false], NumpadDivide: [0x6F, 0x35, true], NumpadEnter: [0x0D, 0x1C, true],
  };
  for (let i = 0; i < 26; i++) CODE_TO_WIN32["Key" + String.fromCharCode(65 + i)] = [65 + i, 0, false];
  for (let i = 0; i < 10; i++) CODE_TO_WIN32["Digit" + i] = [48 + i, 0, false];
  for (let i = 1; i <= 12; i++) CODE_TO_WIN32["F" + i] = [0x70 + i - 1, 0, false];

  const params = new URLSearchParams(location.search);
  const PREVIEW_SCENE = params.get("preview") || "";
  const SESSION_TOKEN = params.get("token") || window.__CM_TOKEN__ || "";

  const state = {
    version: "4.0.3",
    config: null,
    localIps: [],
    certFp: "",
    boundPort: 45455,
    mcpPort: 0,
    students: new Map(),
    activeRoomFilter: "",
    activeTab: "screens",
    demoActive: false,
    demoTargets: null,
    pskVisible: false,
    mcpTokenVisible: false,
    sidebarWidth: SIDEBAR_DEFAULT,
    sidebarCollapsed: false,
    editingCmdName: "",
    logs: [],
    mcpLogs: [],
    queuedFiles: [],
    latestRelease: null,
    ws: null,
    dragCid: null,
    hud: {
      open: false,
      cid: null,
      mode: "view",
      drawOn: false,
      drawTool: "freehand",
      drawColor: "#FF2E93",
      drawWidth: 5,
      drawFade: 2.0,
      sysKey: false,
      monitor: 1,
      width: 1920,
      fps: 60,
      quality: 86,
      frames: 0,
      fpsTick: performance.now(),
      fpsVal: 0,
      resW: 0,
      resH: 0,
      drawingShape: null,
      lastPointerSend: 0,
      lastMoveSend: 0,
      strokes: [],
      rafId: 0,
    },
  };

  const $ = (id) => document.getElementById(id);
  const qs = (sel, root = document) => root.querySelector(sel);
  const qsa = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  function snapWidth(rawW) {
    const n = Number(rawW);
    if (!Number.isFinite(n) || n <= 0) return 0;
    const std = [1280, 1600, 1920, 2560, 3840];
    let best = std[0];
    let bestDiff = Math.abs(n - best);
    for (const s of std) {
      const d = Math.abs(n - s);
      if (d < bestDiff) { best = s; bestDiff = d; }
    }
    return best;
  }

  function findMatchingPreset(width, fps) {
    const sw = snapWidth(width);
    const f = Number(fps) || 60;
    let found = STREAM_PRESETS.find((p) => p.width === sw && p.fps === f);
    if (!found) found = STREAM_PRESETS.find((p) => p.width === sw);
    return found || STREAM_PRESETS[3];
  }

  function hydrateIcons() {
    qsa("[data-icon]").forEach((el) => {
      const name = el.dataset.icon;
      const sz = el.closest(".empty-icon") ? 28 : el.closest(".dropzone-ic") ? 24 : el.closest(".btn-chev") ? 13 : 16;
      el.innerHTML = U.icon(name, sz);
    });
    const setBtnIc = (id, name, size = 15) => { const el = $(id); if (el) el.innerHTML = U.icon(name, size); };
    setBtnIc("btn-add-room", "plus", 14);
    setBtnIc("btn-psk-eye", state.pskVisible ? "eyeOff" : "eye", 13);
    setBtnIc("btn-psk-copy", "copy", 13);
    setBtnIc("btn-logout", "power", 15);
    setBtnIc("btn-mcp-eye", state.mcpTokenVisible ? "eyeOff" : "eye", 15);
    setBtnIc("hud-power-btn", "power", 15);
    setBtnIc("hud-fs-btn", document.fullscreenElement ? "minimize" : "maximize", 15);
    qsa("[data-toggle-pw]").forEach((b) => { b.innerHTML = U.icon("eye", 15); });
    const gen = $("btn-gen-psk");
    if (gen) gen.innerHTML = U.icon("refresh", 14);
    updateThemeIcon();
    updateCollapseIcon();
  }

  function updateCollapseIcon() {
    const btn = $("btn-sidebar-collapse");
    if (btn) {
      btn.innerHTML = U.icon("panelLeft", 15);
      btn.title = "Свернуть боковую панель";
    }
    const edge = $("btn-sidebar-edge-toggle");
    if (edge) {
      edge.innerHTML = U.icon(state.sidebarCollapsed ? "chevronRight" : "chevronLeft", 13);
      edge.title = state.sidebarCollapsed ? "Развернуть боковую панель" : "Свернуть боковую панель";
    }
    const orb = $("brand-orb-btn");
    if (orb) {
      orb.title = state.sidebarCollapsed ? "Нажмите, чтобы развернуть панель" : "Classroom Manager";
    }
  }

  function closeRoomsFlyout() {
    const existing = $("rooms-flyout");
    if (existing) existing.remove();
  }

  function applySidebarState(width, collapsed, persist = false) {
    closeRoomsFlyout();
    state.sidebarWidth = Math.max(SIDEBAR_MIN, Math.min(SIDEBAR_MAX, Math.round(Number(width) || SIDEBAR_DEFAULT)));
    state.sidebarCollapsed = !!collapsed;
    const shell = $("app-shell");
    shell.classList.toggle("sidebar-collapsed", state.sidebarCollapsed);
    shell.style.setProperty("--sidebar-w", state.sidebarCollapsed ? "72px" : `${state.sidebarWidth}px`);
    updateCollapseIcon();
    renderRooms();
    if (persist && state.config) {
      state.config.sidebar_width = state.sidebarWidth;
      state.config.sidebar_collapsed = state.sidebarCollapsed;
      rpc("save_settings", { patch: { sidebar_width: state.sidebarWidth, sidebar_collapsed: state.sidebarCollapsed } }).catch(() => {});
    }
  }

  function setupSidebarResizer() {
    const resizer = $("sidebar-resizer");
    const shell = $("app-shell");
    if (!resizer) return;
    let dragging = false;
    let startX = 0;
    let startW = state.sidebarWidth;

    resizer.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      dragging = true;
      startX = e.clientX;
      startW = state.sidebarCollapsed ? 72 : state.sidebarWidth;
      shell.classList.add("resizing");
      resizer.setPointerCapture(e.pointerId);
    });
    resizer.addEventListener("pointermove", (e) => {
      if (!dragging) return;
      const raw = startW + (e.clientX - startX);
      if (raw < 155) {
        if (!state.sidebarCollapsed) {
          state.sidebarCollapsed = true;
          shell.classList.add("sidebar-collapsed");
          shell.style.setProperty("--sidebar-w", "72px");
          updateCollapseIcon();
          renderRooms();
        }
      } else {
        const clamped = Math.max(SIDEBAR_MIN, Math.min(SIDEBAR_MAX, Math.round(raw)));
        if (state.sidebarCollapsed && raw > 170) {
          state.sidebarCollapsed = false;
          shell.classList.remove("sidebar-collapsed");
          updateCollapseIcon();
          renderRooms();
        }
        if (!state.sidebarCollapsed) {
          state.sidebarWidth = clamped;
          shell.style.setProperty("--sidebar-w", `${clamped}px`);
        }
      }
    });
    const endDrag = () => {
      if (!dragging) return;
      dragging = false;
      shell.classList.remove("resizing");
      applySidebarState(state.sidebarWidth, state.sidebarCollapsed, true);
    };
    resizer.addEventListener("pointerup", endDrag);
    resizer.addEventListener("pointercancel", endDrag);
    resizer.addEventListener("dblclick", () => applySidebarState(SIDEBAR_DEFAULT, false, true));
  }

  function syncFloatingHeaderPadding() {
    qsa(".tab-panel").forEach((panel) => {
      const bar = qs(".stage-bar", panel);
      const scroller = qs(".grid-scroll, .panel-body", panel);
      if (!bar || !scroller) return;
      const h = bar.offsetHeight;
      if (h > 0) scroller.style.paddingTop = `${h + 14}px`;
      U.updateScrollFeather(scroller);
    });
  }

  function setupFloatingHeaderObserver() {
    if (typeof ResizeObserver !== "function") return;
    const ro = new ResizeObserver(() => syncFloatingHeaderPadding());
    qsa(".stage-bar").forEach((b) => ro.observe(b));
    window.addEventListener("resize", syncFloatingHeaderPadding);
  }

  function updateThemeIcon() {
    const dark = document.documentElement.getAttribute("data-theme") !== "light";
    const el = $("btn-theme-toggle");
    if (el) el.innerHTML = U.icon(dark ? "sun" : "moon", 15);
  }

  function setTheme(theme, persist = true) {
    const t = theme === "light" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", t);
    updateThemeIcon();
    if (persist && state.config) {
      state.config.theme = t;
      rpc("save_settings", { patch: { theme: t } }).catch(() => {});
    }
  }

  function genSecret() {
    const chars = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    const pick = (n) => Array.from({ length: n }, () => chars[Math.floor(Math.random() * chars.length)]).join("");
    return `${pick(4)}-${pick(4)}-${pick(4)}`;
  }

  function roomList() {
    const list = (state.config && Array.isArray(state.config.classrooms)) ? state.config.classrooms : [];
    if (list.length) return list;
    return [{ id: (state.config && state.config.classroom_id) || "LAB-101", name: (state.config && state.config.classroom_id) || "LAB-101", secret: (state.config && state.config.class_secret) || "" }];
  }

  function activeRoomObj() {
    const rooms = roomList();
    if (state.activeRoomFilter && state.activeRoomFilter !== "__ALL_ROOMS__") {
      const f = rooms.find((r) => r.id.toLowerCase() === state.activeRoomFilter.toLowerCase());
      if (f) return f;
    }
    const cfgId = state.config ? state.config.classroom_id : "";
    return rooms.find((r) => r.id.toLowerCase() === cfgId.toLowerCase()) || rooms[0];
  }

  function savedCommands() {
    return (state.config && Array.isArray(state.config.saved_commands)) ? state.config.saved_commands : [];
  }

  function filteredStudents({ onlineOnly = false } = {}) {
    const q = ($("grid-search") ? $("grid-search").value : "").trim().toLowerCase();
    const rf = state.activeRoomFilter;
    const arr = Array.from(state.students.values()).filter((s) => {
      if (onlineOnly && !s.online) return false;
      if (rf && rf !== "__ALL_ROOMS__" && (s.classroom_id || "").toLowerCase() !== rf.toLowerCase()) return false;
      if (q) {
        const hay = `${s.label} ${s.hostname} ${s.username} ${s.ip} ${s.active_window} ${s.classroom_id}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    const sortMode = (state.config && state.config.sort_mode) || "natural";
    const order = (state.config && Array.isArray(state.config.card_order)) ? state.config.card_order : [];
    const orderIdx = new Map(order.map((id, i) => [id, i]));

    arr.sort((a, b) => {
      if (sortMode === "online") {
        if (a.online !== b.online) return a.online ? -1 : 1;
        return U.naturalCompare(a.label, b.label);
      }
      if (sortMode === "ip") return U.naturalCompare(a.ip, b.ip) || U.naturalCompare(a.label, b.label);
      if (sortMode === "custom") {
        const ia = orderIdx.has(a.client_id) ? orderIdx.get(a.client_id) : 99999;
        const ib = orderIdx.has(b.client_id) ? orderIdx.get(b.client_id) : 99999;
        if (ia !== ib) return ia - ib;
        return U.naturalCompare(a.label, b.label);
      }
      return U.naturalCompare(a.label, b.label);
    });
    return arr;
  }

  function scopedRoomLabel() {
    if (state.activeRoomFilter === "__ALL_ROOMS__") return "Все кабинеты";
    const r = activeRoomObj();
    return r ? (r.name || r.id) : "кабинет";
  }

  function roomTargetIds(onlineOnly = true) {
    const rf = state.activeRoomFilter;
    return Array.from(state.students.values())
      .filter((s) => (!onlineOnly || s.online) && (rf === "__ALL_ROOMS__" || !rf || (s.classroom_id || "").toLowerCase() === rf.toLowerCase()))
      .map((s) => s.client_id);
  }

  async function rpc(method, payload = {}) {
    if (PREVIEW_SCENE) return handlePreviewRpc(method, payload);
    const resp = await fetch("/api/rpc", {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-CM-Token": SESSION_TOKEN },
      body: JSON.stringify({ method, ...payload }),
    });
    const data = await resp.json().catch(() => ({ ok: false, error: "Ошибка ответа сервера" }));
    if (!resp.ok || data.ok === false) throw new Error(data.error || `HTTP ${resp.status}`);
    return data;
  }

  function wsSend(obj) {
    if (PREVIEW_SCENE) return;
    if (state.ws && state.ws.readyState === WebSocket.OPEN) state.ws.send(JSON.stringify(obj));
  }

  // ================= WEBSOCKET BINARY STREAM (LATEST-FRAME QUEUE) =================
  function connectWs() {
    if (PREVIEW_SCENE) return;
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${location.host}/ws?token=${encodeURIComponent(SESSION_TOKEN)}`);
    ws.binaryType = "arraybuffer";
    state.ws = ws;

    ws.onmessage = (ev) => {
      if (typeof ev.data === "string") {
        try { handleServerEvent(JSON.parse(ev.data)); } catch (_) {}
        return;
      }
      const bytes = new Uint8Array(ev.data);
      if (bytes.length < 3 || bytes[0] !== 0x01) return;
      const cidLen = bytes[1];
      if (bytes.length < 2 + cidLen + 1) return;
      const cid = new TextDecoder().decode(bytes.subarray(2, 2 + cidLen));
      const jpeg = bytes.subarray(2 + cidLen);
      renderFrameForClient(cid, jpeg);
    };
    ws.onclose = () => {
      state.ws = null;
      setTimeout(() => { if (!PREVIEW_SCENE) connectWs(); }, 1500);
    };
  }

  function handleServerEvent(ev) {
    if (!ev || !ev.type) return;
    if (ev.type === "client_connected") {
      state.students.set(ev.student.client_id, ev.student);
      U.toast("Подключён ПК", `${ev.student.label} (${ev.student.ip})`, "success", 2800);
      renderRooms();
      renderGrid(true);
      updateCounts();
      populateTargetSelects();
    } else if (ev.type === "client_updated") {
      const prev = state.students.get(ev.student.client_id);
      state.students.set(ev.student.client_id, ev.student);
      if (!prev || cardVisualKey(prev) !== cardVisualKey(ev.student)) {
        renderCardInPlace(ev.student);
        updateCounts();
      } else {
        updateCardMeta(ev.student);
      }
      if (state.hud.open && state.hud.cid === ev.student.client_id) updateHudHeader();
    } else if (ev.type === "client_disconnected") {
      const prev = state.students.get(ev.client_id);
      if (prev) {
        state.students.set(ev.client_id, { ...prev, online: false, locked: false, active_window: "Нет подключения", last_ping_ms: null });
        U.toast("ПК отключился", prev.label, "warning", 2600);
        renderCardInPlace(state.students.get(ev.client_id));
      }
      if (state.hud.open && state.hud.cid === ev.client_id) {
        updateHudHeader();
        safeReleaseHudControls(true);
      }
      renderRooms();
      updateCounts();
      populateTargetSelects();
    } else if (ev.type === "log") {
      appendLog(ev.line);
    } else if (ev.type === "mcp_activity") {
      state.mcpLogs.unshift(ev.line);
      if (state.mcpLogs.length > 250) state.mcpLogs.pop();
      renderMcpLog();
    } else if (ev.type === "files_dropped") {
      if (Array.isArray(ev.paths) && ev.paths.length) handleNativeDroppedFiles(ev.paths);
    } else if (ev.type === "window_focus") {
      if (!ev.focused) {
        pauseHudKeysOnBlur();
      } else {
        resumeHudKeysOnFocus();
      }
    }
  }

  const decodingMap = new Set();
  const pendingFrames = new Map();
  const thumbPaintQueue = [];
  let thumbPaintRaf = 0;

  function cardThumbWrap(cid) {
    return document.querySelector(`.pc-card[data-flip-key="${CSS.escape(cid)}"] .pc-screen-wrap`);
  }

  function drawThumbCanvas(canvas, bmp) {
    if (!canvas) return;
    const ctx = canvas.getContext("2d", { alpha: false });
    if (canvas.width !== 480 || canvas.height !== 270) {
      canvas.width = 480;
      canvas.height = 270;
    }
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "medium";
    ctx.drawImage(bmp, 0, 0, 480, 270);
    canvas.dataset.painted = "1";
  }

  function paintThumbCrossfade(cid, bmp) {
    const wrap = cardThumbWrap(cid);
    if (!wrap) return;
    const front = qs("canvas.pc-thumb.is-front", wrap) || qs("canvas.pc-thumb", wrap);
    const back = qs("canvas.pc-thumb:not(.is-front)", wrap);
    if (!front) return;
    if (!back || front.dataset.painted !== "1") {
      drawThumbCanvas(front, bmp);
      front.classList.add("is-front");
      if (back) back.classList.remove("is-front");
      return;
    }
    drawThumbCanvas(back, bmp);
    back.classList.add("is-front");
    front.classList.remove("is-front");
  }

  function flushThumbPaints() {
    thumbPaintRaf = 0;
    const budget = state.hud.open ? 2 : 4;
    let painted = 0;
    while (thumbPaintQueue.length && painted < budget) {
      const job = thumbPaintQueue.shift();
      if (!job) break;
      try { paintThumbCrossfade(job.cid, job.bmp); } catch (_) {}
      try { job.bmp.close(); } catch (_) {}
      painted += 1;
    }
    if (thumbPaintQueue.length) thumbPaintRaf = requestAnimationFrame(flushThumbPaints);
  }

  function enqueueThumbPaint(cid, bmp) {
    const idx = thumbPaintQueue.findIndex((j) => j.cid === cid);
    if (idx >= 0) {
      try { thumbPaintQueue[idx].bmp.close(); } catch (_) {}
      thumbPaintQueue[idx] = { cid, bmp };
    } else {
      thumbPaintQueue.push({ cid, bmp });
    }
    if (!thumbPaintRaf) thumbPaintRaf = requestAnimationFrame(flushThumbPaints);
  }

  function renderFrameForClient(cid, jpegBytes) {
    if (decodingMap.has(cid)) {
      pendingFrames.set(cid, jpegBytes);
      return;
    }
    decodingMap.add(cid);
    const blob = new Blob([jpegBytes], { type: "image/jpeg" });
    createImageBitmap(blob).then((bmp) => {
      try {
        if (state.hud.open && state.hud.cid === cid) {
          const hv = $("hud-video");
          const sizeChanged = hv.width !== bmp.width || hv.height !== bmp.height;
          if (sizeChanged) {
            hv.width = bmp.width; hv.height = bmp.height;
          }
          fitHudCanvas();
          const hctx = hv.getContext("2d");
          hctx.imageSmoothingEnabled = true;
          hctx.imageSmoothingQuality = "high";
          hctx.drawImage(bmp, 0, 0);
          state.hud.resW = bmp.width;
          state.hud.resH = bmp.height;
          state.hud.frames++;
          const now = performance.now();
          if (now - state.hud.fpsTick >= 1000) {
            state.hud.fpsVal = Math.round((state.hud.frames * 1000) / (now - state.hud.fpsTick));
            state.hud.frames = 0;
            state.hud.fpsTick = now;
            updateHudHeader();
          }
        }
        enqueueThumbPaint(cid, bmp);
      } catch (_) {
        try { bmp.close(); } catch (__) {}
      } finally {
        decodingMap.delete(cid);
        const nxt = pendingFrames.get(cid);
        if (nxt) {
          pendingFrames.delete(cid);
          renderFrameForClient(cid, nxt);
        }
      }
    }).catch(() => {
      decodingMap.delete(cid);
      pendingFrames.delete(cid);
    });
  }

  // ================= BOOTSTRAP & AUTH =================
  function populateQualitySelects() {
    const hq = $("hud-quality");
    if (hq) {
      hq.innerHTML = STREAM_PRESETS.map((p) => `<option value="${p.id}">${U.escapeHtml(p.label)}</option>`).join("");
    }
    const hqr = $("hq-res");
    if (hqr) {
      hqr.innerHTML = RES_OPTIONS.map((o) => `<option value="${o.value}">${U.escapeHtml(o.label)}</option>`).join("");
    }
  }

  async function bootstrap() {
    populateQualitySelects();
    hydrateIcons();
    renderMcpTools();
    renderDrawSwatches();
    setupSidebarResizer();
    setupFloatingHeaderObserver();
    U.upgradeSelects(document);
    U.attachScrollMasks(document);

    if (PREVIEW_SCENE) {
      initPreviewScene(PREVIEW_SCENE);
      return;
    }

    try {
      const data = await rpc("get_bootstrap");
      state.version = data.version || "4.0.3";
      state.config = data.config_public || {};
      state.localIps = data.local_ips || [];
      state.certFp = data.cert_fingerprint || "";
      state.boundPort = data.bound_port || state.config.tcp_port || 45455;
      state.mcpPort = data.mcp_port || 0;
      state.demoActive = !!data.demo_active;
      state.demoTargets = data.demo_targets || null;
      state.students.clear();
      (data.students || []).forEach((s) => state.students.set(s.client_id, s));
      state.activeRoomFilter = state.config.classroom_id || (roomList()[0] && roomList()[0].id) || "";
      $("app-version-pill").textContent = `v${state.version}`;
      setTheme(state.config.theme || "dark", false);
      applySidebarState(state.config.sidebar_width || SIDEBAR_DEFAULT, !!state.config.sidebar_collapsed, false);

      applyGridScale(normalizeCardScale(state.config.card_scale ?? 35), false);
      $("grid-sort").value = state.config.sort_mode || "natural";
      U.syncSelect($("grid-sort"));

      if (!data.initialized) {
        $("setup-psk").value = genSecret();
        showAuth("setup");
      } else if (data.remember_login) {
        enterApp();
      } else {
        showAuth("login");
      }
      connectWs();
      if (state.config.auto_update_check) checkUpdatesSilent();
    } catch (e) {
      U.toast("Ошибка запуска", e.message, "error", 6000);
    }
  }

  function showAuth(kind) {
    $("app-shell").classList.add("hidden");
    $("auth-gate").classList.remove("hidden");
    $("setup-form").classList.toggle("hidden", kind !== "setup");
    $("login-form").classList.toggle("hidden", kind !== "login");
    $("auth-title").textContent = kind === "setup" ? "Первичная настройка" : "Вход преподавателя";
    $("auth-subtitle").textContent = `Classroom Manager v${state.version}, Liquid Glass Edition`;
    setTimeout(() => {
      const target = kind === "setup" ? $("setup-password") : $("login-password");
      if (target) target.focus();
    }, 80);
  }

  function enterApp() {
    $("auth-gate").classList.add("hidden");
    $("app-shell").classList.remove("hidden");
    applyGridScale((state.config && state.config.card_scale) ?? 35, false);
    renderAll();
    requestAnimationFrame(syncFloatingHeaderPadding);
  }

  document.addEventListener("keyup", (ev) => {
    const inp = ev.target;
    if (inp && inp.id && inp.type === "password" && ev.getModifierState) {
      const hint = qs(`[data-caps="${inp.id}"]`);
      if (hint) hint.classList.toggle("hidden", !ev.getModifierState("CapsLock"));
    }
  });
  qsa("[data-toggle-pw]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const inp = $(btn.dataset.togglePw);
      if (!inp) return;
      const show = inp.type === "password";
      inp.type = show ? "text" : "password";
      btn.innerHTML = U.icon(show ? "eyeOff" : "eye", 15);
    });
  });
  $("btn-gen-psk").addEventListener("click", () => { $("setup-psk").value = genSecret(); });

  $("setup-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const errEl = $("setup-error");
    errEl.classList.add("hidden");
    const pw = $("setup-password").value;
    const pw2 = $("setup-password2").value;
    const room = $("setup-room").value.trim();
    const psk = $("setup-psk").value.trim();
    if (pw.length < 4) return showFormErr(errEl, "Пароль должен быть не короче 4 символов.");
    if (pw !== pw2) return showFormErr(errEl, "Пароли не совпадают.");
    if (!room) return showFormErr(errEl, "Укажите ID кабинета.");
    if (psk.length < 4) return showFormErr(errEl, "Ключ класса должен быть не короче 4 символов.");

    const btn = $("setup-submit"); btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("setup_init", { password: pw, classroom_id: room, class_secret: psk, remember_login: $("setup-remember").checked });
      state.config = res.config_public;
      state.activeRoomFilter = room;
      enterApp();
      U.toast("Кабинет создан", `Готов к приёму ПК: ${room}`, "success");
    } catch (err) { showFormErr(errEl, err.message); }
    finally { btn.classList.remove("is-loading"); btn.disabled = false; }
  });

  $("login-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const errEl = $("login-error"); errEl.classList.add("hidden");
    const btn = $("login-submit"); btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("login", { password: $("login-password").value, remember_login: $("login-remember").checked });
      if (res.config_public) state.config = res.config_public;
      enterApp();
    } catch (err) {
      showFormErr(errEl, err.message || "Неверный пароль");
      const card = qs(".auth-card");
      card.classList.remove("shake"); void card.offsetWidth; card.classList.add("shake");
    } finally { btn.classList.remove("is-loading"); btn.disabled = false; }
  });

  function showFormErr(el, msg) { el.textContent = msg; el.classList.remove("hidden"); }

  // ================= RENDERING =================
  function renderAll() {
    renderRooms();
    renderConnPod();
    renderGrid(true);
    renderSavedCommands();
    updateCounts();
    populateTargetSelects();
    renderDiagCards();
    renderMcpInfo();
    renderDemoBtn();
    requestAnimationFrame(syncFloatingHeaderPadding);
  }

  function shortRoomCode(label) {
    const clean = String(label || "").trim();
    if (clean.length <= 4) return clean.toUpperCase();
    return clean.slice(0, 3).toUpperCase();
  }

  function buildRoomPillsHtml() {
    const rooms = roomList();
    const allStudents = Array.from(state.students.values());
    const allOnline = allStudents.filter((s) => s.online).length;

    const pillHtml = (id, label, online, total, active, canDel) => {
      const tip = `${label} (${online} онлайн из ${total})`;
      return `
        <div class="room-pill${active ? " active" : ""}${canDel ? " has-del" : ""}" data-room="${U.escapeHtml(id)}" role="button" tabindex="0" title="${U.escapeHtml(tip)}">
          <span class="room-pill-name">${U.escapeHtml(label)}</span>
          <span class="room-pill-count">${online}/${total}</span>
          ${canDel ? `<span class="room-del" data-del-room="${U.escapeHtml(id)}" title="Удалить кабинет">${U.icon("x", 13)}</span>` : ""}
        </div>
      `;
    };

    let html = "";
    if (rooms.length > 1) {
      html += pillHtml("__ALL_ROOMS__", "Все кабинеты", allOnline, allStudents.length, state.activeRoomFilter === "__ALL_ROOMS__", false);
    }
    for (const r of rooms) {
      const rs = allStudents.filter((s) => (s.classroom_id || "").toLowerCase() === r.id.toLowerCase());
      const on = rs.filter((s) => s.online).length;
      const isAct = state.activeRoomFilter.toLowerCase() === r.id.toLowerCase();
      html += pillHtml(r.id, r.name || r.id, on, rs.length, isAct, rooms.length > 1);
    }
    return html;
  }

  function bindRoomPillClicks(container, closeFlyoutAfter = false) {
    qsa(".room-pill", container).forEach((el) => {
      el.addEventListener("click", (e) => {
        const delBtn = e.target.closest("[data-del-room]");
        if (delBtn) {
          e.stopPropagation();
          if (closeFlyoutAfter) closeRoomsFlyout();
          onDeleteRoom(delBtn.dataset.delRoom);
          return;
        }
        const rid = el.dataset.room;
        state.activeRoomFilter = rid;
        if (closeFlyoutAfter) closeRoomsFlyout();
        if (rid !== "__ALL_ROOMS__") {
          rpc("switch_room", { classroom_id: rid }).then((res) => {
            if (res.config_public) state.config = res.config_public;
            renderAll();
          }).catch(() => renderAll());
        } else {
          renderAll();
        }
      });
      el.addEventListener("contextmenu", (e) => {
        const rid = el.dataset.room;
        if (rid === "__ALL_ROOMS__" || roomList().length <= 1) return;
        e.preventDefault();
        showCtxMenu(e.clientX, e.clientY, [
          { label: "Удалить кабинет", icon: "trash", danger: true, onClick: () => onDeleteRoom(rid) },
        ]);
      });
    });
  }

  function toggleRoomsFlyout(anchorEl) {
    const existing = $("rooms-flyout");
    if (existing) { existing.remove(); return; }
    const rect = anchorEl.getBoundingClientRect();
    const pop = document.createElement("div");
    pop.id = "rooms-flyout";
    pop.className = "rooms-flyout";
    pop.style.left = `${Math.round(rect.right + 14)}px`;
    pop.style.top = `${Math.max(14, Math.round(rect.top - 8))}px`;
    pop.innerHTML = `
      <div class="block-head">
        <span class="section-label">Кабинеты</span>
        <button id="flyout-add-room" class="mini-icon-btn" type="button" title="Добавить кабинет">${U.icon("plus", 14)}</button>
      </div>
      <div class="room-pills">${buildRoomPillsHtml()}</div>
    `;
    document.body.appendChild(pop);
    bindRoomPillClicks(pop, true);
    const addBtn = qs("#flyout-add-room", pop);
    if (addBtn) addBtn.onclick = () => { closeRoomsFlyout(); openAddRoomModal(); };
  }

  function renderRooms() {
    const wrap = $("room-pills");
    if (wrap) {
      wrap.innerHTML = buildRoomPillsHtml();
      bindRoomPillClicks(wrap, false);
    }

    // Update collapsed rail room switcher tile
    const codeEl = $("sb-rooms-code");
    const tileBtn = $("btn-rooms-flyout");
    if (codeEl && tileBtn) {
      const isAll = state.activeRoomFilter === "__ALL_ROOMS__";
      const curName = isAll ? "Все" : (activeRoomObj().name || activeRoomObj().id || "Все");
      codeEl.textContent = isAll ? "Все" : shortRoomCode(curName);
      tileBtn.title = isAll ? "Кабинет: Все кабинеты (нажмите для выбора)" : `Кабинет: ${curName} (нажмите для выбора)`;
    }

    const badge = $("room-heading-badge");
    if (state.activeRoomFilter === "__ALL_ROOMS__") {
      $("room-heading").textContent = "Экраны всех кабинетов";
      if (badge) badge.classList.add("hidden");
    } else {
      $("room-heading").textContent = "Экраны класса";
      if (badge) {
        badge.textContent = activeRoomObj().name || activeRoomObj().id;
        badge.classList.remove("hidden");
      }
    }
  }

  function renderConnPod() {
    const r = activeRoomObj();
    $("pod-room-id").textContent = r.id || "LAB-101";
    const ip = state.localIps[0] || "127.0.0.1";
    $("pod-endpoint").textContent = `${ip}:${state.boundPort}`;
    const sec = r.secret || "";
    $("pod-psk").textContent = state.pskVisible ? sec : "•".repeat(Math.min(12, Math.max(6, sec.length)));
    $("btn-psk-eye").innerHTML = U.icon(state.pskVisible ? "eyeOff" : "eye", 13);
  }

  function updateCounts() {
    const list = filteredStudents();
    const allInRoom = Array.from(state.students.values()).filter((s) =>
      state.activeRoomFilter === "__ALL_ROOMS__" || !state.activeRoomFilter ||
      (s.classroom_id || "").toLowerCase() === state.activeRoomFilter.toLowerCase()
    );
    const on = allInRoom.filter((s) => s.online).length;
    const lk = allInRoom.filter((s) => s.online && s.locked).length;
    const off = allInRoom.filter((s) => !s.online).length;
    $("stat-online").textContent = String(on);
    $("stat-locked").textContent = String(lk);
    $("stat-offline").textContent = String(off);
    $("nav-online-chip").textContent = String(on);
    $("grid-empty").classList.toggle("hidden", list.length > 0);
  }

  function cardVisualKey(s) {
    if (!s) return "";
    return [
      s.online ? 1 : 0,
      s.locked ? 1 : 0,
      s.label || "",
      s.username || "",
      s.ip || "",
      s.active_window || "",
      s.app_version || "",
      s.active_monitor || 1,
      Array.isArray(s.monitors) ? s.monitors.length : 0,
    ].join("|");
  }

  function normalizeCardScale(raw) {
    const n = Number(raw);
    if (!Number.isFinite(n)) return 35;
    if (n <= 3) return [8, 35, 68, 100][Math.max(0, Math.min(3, Math.round(n)))];
    return Math.max(0, Math.min(100, Math.round(n)));
  }

  function scaleToWidth(v) {
    const t = Math.max(0, Math.min(100, Number(v) || 0)) / 100;
    return Math.round(SCALE_MIN_W + (SCALE_MAX_W - SCALE_MIN_W) * t);
  }

  function scaleLabel(v) {
    if (v < 22) return SCALE_LABELS[0];
    if (v < 52) return SCALE_LABELS[1];
    if (v < 80) return SCALE_LABELS[2];
    return SCALE_LABELS[3];
  }

  let scaleVisual = 35;
  let scaleTarget = 35;
  let scaleRaf = 0;
  let scaleSaveTimer = 0;
  let lastScaleCols = 0;

  function applyGridScale(value, animateLabel) {
    const v = normalizeCardScale(value);
    scaleVisual = v;
    scaleTarget = v;
    const grid = $("student-grid");
    if (grid) grid.style.setProperty("--card-min", `${scaleToWidth(v)}px`);
    const slider = $("grid-scale");
    if (slider) slider.value = String(v);
    const lab = $("grid-scale-label");
    if (lab) {
      lab.textContent = scaleLabel(v);
      if (animateLabel) {
        lab.classList.remove("is-bump");
        void lab.offsetWidth;
        lab.classList.add("is-bump");
      }
    }
    if (state.config) state.config.card_scale = v;
  }

  function tickGridScale() {
    scaleRaf = 0;
    const grid = $("student-grid");
    if (!grid) return;
    const prevCols = lastScaleCols;
    scaleVisual += (scaleTarget - scaleVisual) * 0.28;
    if (Math.abs(scaleTarget - scaleVisual) < 0.2) scaleVisual = scaleTarget;
    grid.style.setProperty("--card-min", `${scaleToWidth(scaleVisual)}px`);
    const lab = $("grid-scale-label");
    if (lab) lab.textContent = scaleLabel(scaleVisual);
    const cols = getComputedStyle(grid).gridTemplateColumns.split(" ").filter(Boolean).length;
    if (prevCols && cols !== prevCols) {
      const prev = U.captureRects(grid, ".pc-card");
      U.animateFlip(grid, ".pc-card", prev);
    }
    lastScaleCols = cols;
    if (scaleVisual !== scaleTarget) scaleRaf = requestAnimationFrame(tickGridScale);
    else grid.classList.remove("is-resizing");
  }

  function queueGridScale(value) {
    scaleTarget = normalizeCardScale(value);
    const grid = $("student-grid");
    if (grid) {
      grid.classList.add("is-resizing");
      lastScaleCols = getComputedStyle(grid).gridTemplateColumns.split(" ").filter(Boolean).length;
    }
    if (!scaleRaf) scaleRaf = requestAnimationFrame(tickGridScale);
    if (state.config) state.config.card_scale = scaleTarget;
    clearTimeout(scaleSaveTimer);
    scaleSaveTimer = setTimeout(() => {
      rpc("save_settings", { patch: { card_scale: Math.round(scaleTarget) } }).catch(() => {});
    }, 180);
  }

  function cardBadgesHtml(s) {
    let b = "";
    if (!s.online) b += `<span class="badge badge-offline">OFFLINE</span>`;
    else if (s.locked) b += `<span class="badge badge-ban">БЛОК</span>`;
    else b += `<span class="badge badge-online">ONLINE</span>`;
    const monCount = Array.isArray(s.monitors) ? s.monitors.length : 0;
    if (s.online && monCount >= 2) {
      const idx = s.active_monitor > 0 ? s.active_monitor : 1;
      b += `<button type="button" class="badge badge-mon" data-cycle-mon="${U.escapeHtml(s.client_id)}" title="Переключить экран в миниатюре (сохранится)">Экран ${idx}/${monCount}</button>`;
    }
    return b;
  }

  function buildCardHtml(s) {
    const pingTxt = (s.online && s.last_ping_ms != null) ? `${s.last_ping_ms} мс` : "";
    const verTxt = s.app_version ? `v${s.app_version}` : "";
    return `
      <div class="pc-head">
        <div class="pc-name" title="${U.escapeHtml(s.label)}">${U.escapeHtml(s.label)}</div>
        <div class="pc-badges">${cardBadgesHtml(s)}</div>
      </div>
      <div class="pc-screen-wrap">
        <canvas class="pc-thumb is-front" data-cid="${U.escapeHtml(s.client_id)}" data-layer="a" width="480" height="270"></canvas>
        <canvas class="pc-thumb" data-cid="${U.escapeHtml(s.client_id)}" data-layer="b" width="480" height="270"></canvas>
        ${(!s.online) ? `<div class="pc-screen-lock-veil" style="color:var(--text-muted);background:rgba(8,12,24,0.82);">${U.icon("monitor", 24)}<span style="margin-top:4px;">Нет подключения</span></div>` : ""}
        ${(s.online && s.locked) ? `<div class="pc-screen-lock-veil">${U.icon("lock", 24)}<span>ЗАБЛОКИРОВАНО</span></div>` : ""}
      </div>
      <div class="pc-foot">
        <div class="pc-meta">
          <div class="pc-user">${U.escapeHtml(s.username || "user")} @ ${U.escapeHtml(s.ip || "нет IP")}</div>
          <div class="pc-win" title="${U.escapeHtml(s.active_window || "")}">${U.escapeHtml(s.active_window || (s.online ? "Рабочий стол" : "Офлайн"))}</div>
          ${(verTxt || pingTxt) ? `<div class="pc-ver-ping"><span>${U.escapeHtml(verTxt)}</span><span>${U.escapeHtml(pingTxt)}</span></div>` : ""}
        </div>
        <div class="pc-actions">
          ${s.online ? `
            <button type="button" class="btn btn-icon sm" data-card-open="${U.escapeHtml(s.client_id)}" title="Открыть экран">${U.icon("maximize", 14)}</button>
            <button type="button" class="btn btn-icon sm ${s.locked ? "btn-success" : "btn-danger"}" data-card-lock="${U.escapeHtml(s.client_id)}" title="${s.locked ? "Разбанить" : "Забанить"}">${U.icon(s.locked ? "unlock" : "lock", 14)}</button>
          ` : `
            <button type="button" class="btn btn-icon sm btn-danger" data-card-remove="${U.escapeHtml(s.client_id)}" title="Удалить из списка">${U.icon("trash", 14)}</button>
          `}
        </div>
      </div>
    `;
  }

  function updateCardMeta(s) {
    const card = qs(`.pc-card[data-flip-key="${CSS.escape(s.client_id)}"]`);
    if (!card) return;
    const pingTxt = (s.online && s.last_ping_ms != null) ? `${s.last_ping_ms} мс` : "";
    const verTxt = s.app_version ? `v${s.app_version}` : "";
    const meta = qs(".pc-ver-ping", card);
    if (meta) {
      const spans = meta.querySelectorAll("span");
      if (spans[0]) spans[0].textContent = verTxt;
      if (spans[1]) spans[1].textContent = pingTxt;
    }
  }

  function syncCardVeil(card, s) {
    const wrap = qs(".pc-screen-wrap", card);
    if (!wrap) return;
    qsa(".pc-screen-lock-veil", wrap).forEach((el) => el.remove());
    if (!s.online) {
      wrap.insertAdjacentHTML("beforeend", `<div class="pc-screen-lock-veil" style="color:var(--text-muted);background:rgba(8,12,24,0.82);">${U.icon("monitor", 24)}<span style="margin-top:4px;">Нет подключения</span></div>`);
    } else if (s.locked) {
      wrap.insertAdjacentHTML("beforeend", `<div class="pc-screen-lock-veil">${U.icon("lock", 24)}<span>ЗАБЛОКИРОВАНО</span></div>`);
    }
  }

  function syncCardActions(card, s) {
    const acts = qs(".pc-actions", card);
    if (!acts) return;
    const wantOnline = !!s.online;
    const hasOpen = !!qs("[data-card-open]", acts);
    if (wantOnline === hasOpen && (!wantOnline || qs("[data-card-lock]", acts))) {
      const lockBtn = qs("[data-card-lock]", acts);
      if (lockBtn && wantOnline) {
        lockBtn.classList.toggle("btn-success", !!s.locked);
        lockBtn.classList.toggle("btn-danger", !s.locked);
        lockBtn.title = s.locked ? "Разбанить" : "Забанить";
        lockBtn.innerHTML = U.icon(s.locked ? "unlock" : "lock", 14);
      }
      return;
    }
    acts.innerHTML = s.online ? `
        <button type="button" class="btn btn-icon sm" data-card-open="${U.escapeHtml(s.client_id)}" title="Открыть экран">${U.icon("maximize", 14)}</button>
        <button type="button" class="btn btn-icon sm ${s.locked ? "btn-success" : "btn-danger"}" data-card-lock="${U.escapeHtml(s.client_id)}" title="${s.locked ? "Разбанить" : "Забанить"}">${U.icon(s.locked ? "unlock" : "lock", 14)}</button>
      ` : `
        <button type="button" class="btn btn-icon sm btn-danger" data-card-remove="${U.escapeHtml(s.client_id)}" title="Удалить из списка">${U.icon("trash", 14)}</button>
      `;
    bindCardActionButtons(card, s.client_id);
  }

  function renderGrid(withFlip = false) {
    const grid = $("student-grid");
    const prev = withFlip ? U.captureRects(grid, ".pc-card") : null;
    const list = filteredStudents();

    const existing = new Map();
    qsa(".pc-card", grid).forEach((el) => existing.set(el.dataset.flipKey, el));
    const keepIds = new Set(list.map((s) => s.client_id));
    existing.forEach((el, id) => {
      if (keepIds.has(id)) {
        if (el._leaveTimer) { clearTimeout(el._leaveTimer); el._leaveTimer = 0; }
        el.classList.remove("is-leaving");
        return;
      }
      if (el.classList.contains("is-leaving")) return;
      el.classList.add("is-leaving");
      el._leaveTimer = setTimeout(() => { if (el.parentNode) el.remove(); }, 240);
    });

    list.forEach((s, idx) => {
      let card = existing.get(s.client_id);
      if (!card) {
        card = document.createElement("article");
        card.className = "pc-card is-entering";
        card.dataset.flipKey = s.client_id;
        card.draggable = true;
        card.style.animationDelay = `${Math.min(idx * 28, 240)}ms`;
        card.innerHTML = buildCardHtml(s);
        bindCardEvents(card, s.client_id);
        card.addEventListener("animationend", () => card.classList.remove("is-entering"), { once: true });
        grid.appendChild(card);
      } else {
        renderCardInPlace(s);
      }
      card.classList.toggle("is-locked", s.online && s.locked);
      card.classList.toggle("is-offline", !s.online);
    });

    const current = qsa(".pc-card:not(.is-leaving)", grid);
    const orderNow = current.map((el) => el.dataset.flipKey).join("|");
    const orderNext = list.map((s) => s.client_id).join("|");
    if (orderNow !== orderNext) {
      list.forEach((s) => {
        const card = existing.get(s.client_id) || qs(`.pc-card[data-flip-key="${CSS.escape(s.client_id)}"]`, grid);
        if (card) grid.appendChild(card);
      });
    }
    if (withFlip) U.animateFlip(grid, ".pc-card", prev);
    if (PREVIEW_SCENE) paintAllPreviewCanvases();
    updateCounts();
    U.updateScrollFeather($("grid-scroll"));
  }

  function renderCardInPlace(s) {
    const card = qs(`.pc-card[data-flip-key="${CSS.escape(s.client_id)}"]`);
    if (!card) { renderGrid(false); return; }
    card.classList.toggle("is-locked", s.online && s.locked);
    card.classList.toggle("is-offline", !s.online);
    const badges = qs(".pc-badges", card);
    const nextBadges = cardBadgesHtml(s);
    if (badges && badges.dataset.sig !== nextBadges) {
      badges.innerHTML = nextBadges;
      badges.dataset.sig = nextBadges;
    }
    const nm = qs(".pc-name", card);
    if (nm && nm.textContent !== s.label) nm.textContent = s.label;
    const winEl = qs(".pc-win", card);
    const winTxt = s.active_window || (s.online ? "Рабочий стол" : "Офлайн");
    if (winEl && winEl.textContent !== winTxt) {
      winEl.textContent = winTxt;
      winEl.title = s.active_window || "";
    }
    const userEl = qs(".pc-user", card);
    const userTxt = `${s.username || "user"} @ ${s.ip || "нет IP"}`;
    if (userEl && userEl.textContent !== userTxt) userEl.textContent = userTxt;
    updateCardMeta(s);
    syncCardActions(card, s);
    const veil = qs(".pc-screen-lock-veil", card);
    const needOfflineVeil = !s.online;
    const needLockVeil = s.online && s.locked;
    const hasOfflineVeil = !!(veil && veil.textContent.includes("Нет подключения"));
    const hasLockVeil = !!(veil && veil.textContent.includes("ЗАБЛОКИРОВАНО"));
    if ((needOfflineVeil !== hasOfflineVeil) || (needLockVeil !== hasLockVeil)) syncCardVeil(card, s);
    bindCycleBtn(card, s.client_id);
  }

  function bindCycleBtn(card, cid) {
    const monBtn = qs("[data-cycle-mon]", card);
    if (!monBtn) return;
    monBtn.onclick = async (e) => {
      e.stopPropagation();
      monBtn.disabled = true;
      try {
        const res = await rpc("cycle_monitor", { client_id: cid });
        const st = state.students.get(cid);
        if (st && res.active_monitor) {
          st.active_monitor = res.active_monitor;
          renderCardInPlace(st);
          U.toast("Экран переключён", `${st.label}: Экран ${res.active_monitor}`, "info", 1800);
        }
      } catch (err) { U.toast("Ошибка", err.message, "error"); }
      finally { monBtn.disabled = false; }
    };
  }

  function bindCardActionButtons(card, cid) {
    const openBtn = qs("[data-card-open]", card);
    if (openBtn) openBtn.onclick = (e) => { e.stopPropagation(); openRemoteHud(cid); };
    const lockBtn = qs("[data-card-lock]", card);
    if (lockBtn) lockBtn.onclick = (e) => {
      e.stopPropagation();
      const s = state.students.get(cid);
      if (s) toggleLock([cid], !s.locked);
    };
    const remBtn = qs("[data-card-remove]", card);
    if (remBtn) remBtn.onclick = (e) => { e.stopPropagation(); removeKnownStudent(cid); };
  }

  function bindCardEvents(card, cid) {
    bindCardActionButtons(card, cid);
    bindCycleBtn(card, cid);

    card.addEventListener("click", () => {
      const s = state.students.get(cid);
      if (s && s.online) openRemoteHud(cid);
      else U.toast("ПК офлайн", "Нажмите правой кнопкой мыши, чтобы удалить из списка.", "info", 2600);
    });
    card.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      openContextMenuForStudent(e.clientX, e.clientY, cid);
    });
    card.addEventListener("dragstart", (e) => {
      state.dragCid = cid;
      card.classList.add("dragging");
      try { e.dataTransfer.setData("text/plain", cid); e.dataTransfer.effectAllowed = "move"; } catch (_) {}
    });
    card.addEventListener("dragend", () => {
      state.dragCid = null;
      qsa(".pc-card").forEach((c) => c.classList.remove("dragging", "drag-over"));
    });
    card.addEventListener("dragover", (e) => {
      if (state.dragCid && state.dragCid !== cid) { e.preventDefault(); card.classList.add("drag-over"); }
    });
    card.addEventListener("dragleave", () => card.classList.remove("drag-over"));
    card.addEventListener("drop", (e) => {
      e.preventDefault();
      card.classList.remove("drag-over");
      const src = state.dragCid;
      if (!src || src === cid) return;
      const order = filteredStudents().map((s) => s.client_id);
      const fromIdx = order.indexOf(src);
      const toIdx = order.indexOf(cid);
      if (fromIdx < 0 || toIdx < 0) return;
      order.splice(fromIdx, 1);
      order.splice(toIdx, 0, src);
      if (state.config) { state.config.card_order = order; state.config.sort_mode = "custom"; }
      $("grid-sort").value = "custom";
      U.syncSelect($("grid-sort"));
      renderGrid(true);
      rpc("save_settings", { patch: { card_order: order, sort_mode: "custom" } }).catch(() => {});
    });
  }

  // ================= CONTEXT MENU & SAVED COMMANDS QUICK-RUN =================
  function hideCtxMenu() { $("ctx-menu").classList.add("hidden"); }
  document.addEventListener("click", (e) => {
    if (!e.target.closest("#ctx-menu") && !e.target.closest("#btn-protect-menu") && !e.target.closest("#btn-power-menu") && !e.target.closest("#btn-saved-cmds-menu") && !e.target.closest("#btn-ps-presets-menu")) {
      hideCtxMenu();
    }
    if (!e.target.closest("#hud-quality-pop") && !e.target.closest("#hud-quality-gear")) {
      const pop = $("hud-quality-pop");
      if (pop) pop.classList.add("hidden");
    }
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      hideCtxMenu();
      const pop = $("hud-quality-pop");
      if (pop) pop.classList.add("hidden");
    }
  });

  function showCtxMenu(x, y, items) {
    const menu = $("ctx-menu");
    menu.innerHTML = items.map((it, idx) => {
      if (it.sep) return '<div class="ctx-sep"></div>';
      if (it.heading) return `<div class="section-label" style="padding:5px 11px 2px;">${U.escapeHtml(it.heading)}</div>`;
      return `<button type="button" class="ctx-item${it.danger ? " danger" : ""}" data-ctx-idx="${idx}">${U.icon(it.icon || "info", 15)}<span>${U.escapeHtml(it.label)}</span></button>`;
    }).join("");
    menu.classList.remove("hidden");
    const rect = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - rect.width - 10))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, window.innerHeight - rect.height - 10))}px`;
    qsa(".ctx-item", menu).forEach((b) => {
      b.addEventListener("click", () => {
        hideCtxMenu();
        const item = items[Number(b.dataset.ctxIdx)];
        if (item && item.onClick) item.onClick();
      });
    });
  }

  function openContextMenuForStudent(x, y, cid) {
    const s = state.students.get(cid);
    if (!s) return;
    if (!s.online) {
      showCtxMenu(x, y, [
        { label: "Переименовать ПК", icon: "pen", onClick: () => promptRenameStudent(s) },
        { sep: true },
        { label: "Удалить из списка", icon: "trash", danger: true, onClick: () => removeKnownStudent(cid) },
      ]);
      return;
    }
    const cmds = savedCommands();
    const cmdItems = cmds.length
      ? [{ sep: true }, { heading: "Сохранённые команды" }, ...cmds.slice(0, 8).map((c) => ({
          label: c.name,
          icon: "zap",
          onClick: () => executeQuickCommand([cid], c, s.label),
        }))]
      : [];
    showCtxMenu(x, y, [
      { label: "Управление экраном", icon: "maximize", onClick: () => openRemoteHud(cid) },
      { label: s.locked ? "Разбанить экран" : "Забанить экран", icon: s.locked ? "unlock" : "lock", danger: !s.locked, onClick: () => toggleLock([cid], !s.locked) },
      { label: "Сообщение на экран", icon: "message", onClick: () => promptSendMessage([cid], s.label) },
      { label: "Отправить файл", icon: "upload", onClick: () => quickPickAndSend([cid]) },
      ...cmdItems,
      { sep: true },
      { label: "Переименовать ПК", icon: "pen", onClick: () => promptRenameStudent(s) },
      { label: "Инфо о системе и версия", icon: "info", onClick: () => showSystemInfoModal(s) },
      { label: "Измерить пинг", icon: "pulse", onClick: () => pingStudent(s) },
      { sep: true },
      { label: "Запретить параметры Windows", icon: "shield", onClick: () => setRestrictions([cid], true) },
      { label: "Разрешить параметры Windows", icon: "unlock", onClick: () => setRestrictions([cid], false) },
      { sep: true },
      { label: "Перезагрузить ПК", icon: "refresh", danger: true, onClick: () => confirmAndPower([cid], "reboot", s.label) },
      { label: "Выключить ПК", icon: "power", danger: true, onClick: () => confirmAndPower([cid], "shutdown", s.label) },
    ]);
  }

  async function executeQuickCommand(ids, cmd, scopeName) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "В выбранном кабинете нет активных компьютеров.", "warning");
    try {
      U.toast("Запуск команды", `${cmd.name} (${scopeName}, ${ids.length} ПК)`, "info", 2200);
      const res = await rpc("run_powershell", { client_ids: ids, script: cmd.script });
      renderPsResults(res.results || {});
      U.toast("Команда выполнена", `${cmd.name}: ответили ${Object.keys(res.results || {}).length} ПК`, "success", 3200);
    } catch (e) { U.toast("Ошибка команды", e.message, "error"); }
  }

  // ================= ACTIONS =================
  async function toggleLock(ids, lock) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "В выбранном кабинете нет активных компьютеров.", "warning");
    try {
      await rpc(lock ? "lock_students" : "unlock_students", { client_ids: ids });
      ids.forEach((id) => { const s = state.students.get(id); if (s) { s.locked = lock; renderCardInPlace(s); } });
      updateCounts();
      if (state.hud.open && ids.includes(state.hud.cid)) updateHudHeader();
      U.toast(lock ? "Экраны заблокированы" : "Блокировка снята", `Обработано ПК: ${ids.length}`, lock ? "warning" : "success", 2600);
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  async function setRestrictions(ids, enabled) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    try {
      await rpc("set_restrictions", { client_ids: ids, enabled });
      U.toast("Политика Windows обновлена", `${enabled ? "Запрещены" : "Разрешены"} Параметры и Диспетчер задач (${ids.length} ПК)`, "success");
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  async function confirmAndPower(ids, action, scopeName) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    const delay = Number((state.config && state.config.power_countdown_seconds) ?? 20);
    const actRu = action === "shutdown" ? "выключить" : "перезагрузить";
    const ok = await U.confirmModal({
      title: action === "shutdown" ? "Выключение ПК" : "Перезагрузка ПК",
      message: `Вы точно хотите ${actRu} (${ids.length} ПК, область: ${scopeName})?\nНа экранах учеников появится таймер отмены: ${delay} сек.`,
      confirmText: action === "shutdown" ? "Выключить" : "Перезагрузить",
      danger: true,
    });
    if (!ok) return;
    try {
      await rpc("power_action", { client_ids: ids, action, delay });
      U.toast("Команда отправлена", `${scopeName}: ${ids.length} ПК, таймер ${delay} сек`, "warning");
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  async function promptSendMessage(ids, scopeName) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    await U.openModal({
      title: `Сообщение: ${scopeName}`,
      iconName: "message",
      bodyHtml: `
        <div class="field-group"><label>Заголовок</label><input id="m-title" class="input" value="Сообщение от учителя" /></div>
        <div class="field-group"><label>Текст сообщения</label><textarea id="m-text" class="textarea" rows="4" placeholder="Например: Сохраните проекты в Blender!"></textarea></div>
      `,
      buttons: [
        { label: "Отмена", value: false },
        { label: "Отправить", cls: "btn-primary", icon: "send", onClick: async ({ card, close, btn }) => {
          const text = qs("#m-text", card).value.trim();
          const title = qs("#m-title", card).value.trim() || "Сообщение от учителя";
          if (!text) return U.toast("Пусто", "Введите текст сообщения", "warning");
          btn.classList.add("is-loading"); btn.disabled = true;
          try {
            await rpc("send_message", { client_ids: ids, title, text });
            U.toast("Сообщение отправлено", `Доставлено: ${ids.length} ПК`, "success");
            close(true);
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
          finally { btn.classList.remove("is-loading"); btn.disabled = false; }
        }},
      ],
    });
  }

  async function promptRenameStudent(s) {
    await U.openModal({
      title: `Переименовать ${s.label}`,
      iconName: "pen",
      bodyHtml: `<div class="field-group"><label>Отображаемое имя (например, PC1)</label><input id="rn-val" class="input" value="${U.escapeHtml(s.display_name || s.label)}" /></div>`,
      buttons: [
        { label: "Отмена" },
        { label: "Сохранить", cls: "btn-primary", onClick: async ({ card, close }) => {
          const val = qs("#rn-val", card).value.trim();
          try {
            await rpc("rename_student", { client_id: s.client_id, display_name: val });
            s.display_name = val; s.label = val || s.hostname;
            renderGrid(true);
            U.toast("Сохранено", `Новое имя: ${s.label}`, "success");
            close(true);
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
        }},
      ],
    });
  }

  async function removeKnownStudent(cid) {
    const s = state.students.get(cid);
    const ok = await U.confirmModal({
      title: "Удалить из списка",
      message: `Удалить «${s ? s.label : cid}» из списка известных ПК?\nЕсли программа ученика запустится снова, он появится автоматически.`,
      confirmText: "Удалить",
      danger: true,
    });
    if (!ok) return;
    try {
      await rpc("remove_known_student", { client_id: cid });
      state.students.delete(cid);
      renderGrid(true);
      renderRooms();
      U.toast("Удалено", s ? s.label : cid, "success");
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  async function pingStudent(s) {
    try {
      const res = await rpc("ping_student", { client_id: s.client_id });
      const rtt = res.result && res.result.data && res.result.data.rtt_ms;
      U.toast(`Пинг (${s.label})`, rtt != null ? `Задержка: ${rtt} мс` : "Ответ получен", "success", 2600);
    } catch (e) { U.toast("Ошибка пинга", e.message, "error"); }
  }

  async function showSystemInfoModal(s) {
    try {
      const res = await rpc("get_system_info", { client_id: s.client_id });
      const d = (res.result && res.result.data) || {};
      U.alertModal({
        title: `Система (${s.label})`,
        message:
          `Версия агента: v${d.app_version || s.app_version || "неизвестно"}\n` +
          `ОС: ${d.os_info || s.os_info}\n` +
          `Пользователь: ${d.username || s.username}\n` +
          `IP: ${s.ip}\n` +
          `Кабинет: ${s.classroom_id}\n` +
          `Активное окно: ${d.active_window || s.active_window || "нет данных"}`,
      });
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  async function quickPickAndSend(targetIds) {
    try {
      const picked = await rpc("pick_files");
      if (!picked.paths || !picked.paths.length) return;
      const res = await rpc("send_files", { paths: picked.paths, client_ids: targetIds, dest_dir: "@desktop", overwrite: true, open_after: false });
      U.toast("Файлы отправлены", `Доставка на ${targetIds.length} ПК завершена (${picked.paths.length} файл.)`, "success");
      renderFileResults(res.results || {});
    } catch (e) { U.toast("Ошибка передачи", e.message, "error"); }
  }

  function handleNativeDroppedFiles(paths) {
    state.queuedFiles = Array.from(new Set([...state.queuedFiles, ...paths]));
    renderQueuedFiles();
    switchTab("files");
    U.toast("Файлы добавлены", `Выбрано: ${state.queuedFiles.length}`, "info");
  }

  // ================= DEMO BROADCAST MODAL =================
  function renderDemoBtn() {
    const btn = $("btn-demo-toggle");
    const lbl = $("demo-btn-label");
    btn.classList.toggle("btn-danger", state.demoActive);
    btn.classList.toggle("btn-primary", !state.demoActive);
    lbl.textContent = state.demoActive ? "Стоп демо" : "Демонстрация";
    $("demo-active-badge").classList.toggle("hidden", !state.demoActive);
  }

  async function openDemoModal() {
    let mons = [{ index: 1, width: 1920, height: 1080, name: "Монитор 1" }];
    try {
      const r = await rpc("list_teacher_monitors");
      if (r.monitors && r.monitors.length) mons = r.monitors;
    } catch (_) {}
    const online = Array.from(state.students.values()).filter((s) => s.online);
    const cfg = state.config || {};
    const curSet = new Set(state.demoTargets || online.map((s) => s.client_id));
    const curW = String(snapWidth(cfg.demo_width ?? 1920));
    const curFps = String(Math.round(Number(cfg.demo_fps || 30)));
    const curQ = Number(cfg.demo_quality || 88);

    await U.openModal({
      title: "Настройка демонстрации экрана",
      subtitle: "Курсор преподавателя передаётся автоматически на все выбранные ПК",
      iconName: "cast",
      wide: true,
      bodyHtml: `
        <div class="field-row-2">
          <div class="field-group">
            <label>Экран учителя</label>
            <select id="dm-mon" class="select">${mons.map((m) => `<option value="${m.index}" ${Number(cfg.demo_monitor || 1) === m.index ? "selected" : ""}>Монитор ${m.index} (${m.width}×${m.height})</option>`).join("")}</select>
          </div>
          <div class="field-group">
            <label>Разрешение (Ширина × Высота)</label>
            <select id="dm-width" class="select">${RES_OPTIONS.map((o) => `<option value="${o.value}" ${curW === o.value ? "selected" : ""}>${U.escapeHtml(o.label)}</option>`).join("")}</select>
          </div>
        </div>
        <div class="field-row-2">
          <div class="field-group">
            <label>Частота кадров (FPS)</label>
            <select id="dm-fps" class="select">
              <option value="60" ${curFps === "60" ? "selected" : ""}>60 FPS (максимум)</option>
              <option value="45" ${curFps === "45" ? "selected" : ""}>45 FPS</option>
              <option value="30" ${curFps === "30" ? "selected" : ""}>30 FPS (плавно)</option>
              <option value="15" ${curFps === "15" ? "selected" : ""}>15 FPS (эконом)</option>
            </select>
          </div>
          <div class="field-group">
            <div class="row-between"><label>Чёткость JPEG</label><b id="dm-q-val" class="mono">${curQ}%</b></div>
            <input id="dm-q" class="slider" type="range" min="65" max="95" step="1" value="${curQ}" style="margin-top:8px;" />
          </div>
        </div>
        <label class="check-row"><input id="dm-fs" type="checkbox" ${cfg.demo_fullscreen !== false ? "checked" : ""} /><span>Открывать у учеников на весь экран</span></label>
        <div class="field-group">
          <div class="row-between"><label>Получатели (${online.length} онлайн)</label>
            <div class="row-gap"><button type="button" class="btn btn-ghost btn-sm" id="dm-all">Все</button><button type="button" class="btn btn-ghost btn-sm" id="dm-none">Никого</button></div>
          </div>
          <div class="demo-pc-list">
            ${online.length ? online.map((s) => `<label class="check-row demo-pc-item"><input type="checkbox" data-dm-pc="${U.escapeHtml(s.client_id)}" ${curSet.has(s.client_id) ? "checked" : ""} /><span>${U.escapeHtml(s.label)}</span></label>`).join("") : '<div class="muted">Нет онлайн ПК</div>'}
          </div>
        </div>
      `,
      onMount: ({ card }) => {
        qs("#dm-q", card).oninput = (e) => { qs("#dm-q-val", card).textContent = `${e.target.value}%`; };
        qs("#dm-all", card).onclick = () => qsa("[data-dm-pc]", card).forEach((c) => { c.checked = true; });
        qs("#dm-none", card).onclick = () => qsa("[data-dm-pc]", card).forEach((c) => { c.checked = false; });
      },
      buttons: [
        ...(state.demoActive ? [{ label: "Остановить", cls: "btn-danger", icon: "stop", onClick: async ({ close }) => {
          await rpc("stop_demo"); state.demoActive = false; state.demoTargets = null; renderDemoBtn(); close(false);
        }}] : []),
        { label: "Отмена" },
        { label: state.demoActive ? "Применить" : "Запустить демонстрацию", cls: "btn-primary", icon: "cast", onClick: async ({ card, close, btn }) => {
          const picked = qsa("[data-dm-pc]", card).filter((c) => c.checked).map((c) => c.dataset.dmPc);
          if (!picked.length && online.length) return U.toast("Выберите ПК", "Отметьте хотя бы один компьютер.", "warning");
          const allChecked = picked.length === online.length;
          const fps = Number(qs("#dm-fps", card).value);
          const width = Number(qs("#dm-width", card).value);
          const quality = Number(qs("#dm-q", card).value);
          btn.classList.add("is-loading"); btn.disabled = true;
          try {
            await rpc("start_demo", {
              monitor: Number(qs("#dm-mon", card).value),
              fps, width, quality,
              fullscreen: qs("#dm-fs", card).checked,
              target_ids: allChecked ? null : picked,
            });
            state.demoActive = true;
            state.demoTargets = allChecked ? null : picked;
            if (state.config) { state.config.demo_fps = fps; state.config.demo_width = width; state.config.demo_quality = quality; }
            renderDemoBtn();
            U.toast("Демонстрация активна", allChecked ? "Весь класс" : `Выбрано ПК: ${picked.length}`, "success");
            close(true);
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
          finally { btn.classList.remove("is-loading"); btn.disabled = false; }
        }},
      ],
    });
  }

  // ================= ADD / DELETE ROOM =================
  async function openAddRoomModal() {
    await U.openModal({
      title: "Добавить кабинет",
      subtitle: "Один учитель может одновременно управлять несколькими студиями",
      iconName: "plus",
      bodyHtml: `
        <div class="field-group"><label>ID кабинета</label><input id="ar-id" class="input" placeholder="LAB-102" /></div>
        <div class="field-group"><label>Ключ класса (PSK)</label>
          <div class="copy-row"><input id="ar-sec" class="input mono" value="${genSecret()}" /><button type="button" id="ar-gen" class="btn btn-sm">Новый</button></div>
        </div>
      `,
      onMount: ({ card }) => { qs("#ar-gen", card).onclick = () => { qs("#ar-sec", card).value = genSecret(); }; },
      buttons: [
        { label: "Отмена" },
        { label: "Добавить", cls: "btn-primary", icon: "plus", onClick: async ({ card, close }) => {
          const id = qs("#ar-id", card).value.trim();
          const secret = qs("#ar-sec", card).value.trim();
          if (!id || secret.length < 4) return U.toast("Проверьте поля", "Нужен ID и ключ от 4 символов.", "warning");
          try {
            const res = await rpc("add_room", { id, secret });
            state.config = res.config_public;
            state.activeRoomFilter = id;
            renderAll();
            U.toast("Кабинет добавлен", id, "success");
            close(true);
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
        }},
      ],
    });
  }

  async function onDeleteRoom(id) {
    const ok = await U.confirmModal({
      title: `Удалить кабинет ${id}?`,
      message: "Комната будет удалена из списка учителя. Компьютеры учеников, настроенные на этот ID, перестанут подключаться.",
      confirmText: "Удалить",
      danger: true,
    });
    if (!ok) return;
    try {
      const res = await rpc("remove_room", { classroom_id: id });
      state.config = res.config_public;
      state.activeRoomFilter = state.config.classroom_id;
      renderAll();
      U.toast("Кабинет удалён", id, "info");
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  }

  // ================= SETTINGS MODAL + PRESETS + LIVE BAN PREVIEW =================
  function hexToRgb(h) {
    const m = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(h || "");
    return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : null;
  }

  function updateBanPreview(card) {
    const title = (qs("#set-lock-title", card).value || "ЭКРАН ЗАБЛОКИРОВАН").trim();
    const msg = (qs("#set-lock-msg", card).value || "").trim();
    const color = qs("#set-lock-color", card).value || "#FF453A";
    const box = qs("#ban-preview-box", card);
    const ic = qs("#ban-preview-icon", card);
    const tEl = qs("#ban-preview-title", card);
    const mEl = qs("#ban-preview-msg", card);
    const rgb = hexToRgb(color) || [255, 69, 58];
    box.style.background = `radial-gradient(circle at 50% 42%, rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.28) 0%, #05070E 68%)`;
    ic.style.borderColor = color; ic.style.color = color;
    ic.style.background = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.18)`;
    ic.style.boxShadow = `0 0 28px rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.45)`;
    tEl.textContent = title;
    const len = title.length;
    tEl.style.fontSize = `${len <= 16 ? 26 : len <= 26 ? 21 : len <= 42 ? 17 : len <= 68 ? 14 : 12}px`;
    mEl.textContent = msg;
    mEl.style.display = msg ? "inline-block" : "none";
    mEl.style.borderColor = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.50)`;
    mEl.style.background = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.14)`;
    mEl.style.color = color;
  }

  async function openSettingsModal() {
    const c = state.config || {};
    const ptrCol = c.pointer_color || "#FF2E93";
    const drawCol = c.draw_color || "#FF2E93";
    const lockCol = c.lock_color || "#FF453A";
    const curW = snapWidth(c.live_width ?? 1920);
    const curFps = Math.round(Number(c.live_fps ?? 60));
    const curQ = Number(c.live_quality ?? 86);
    const curDemoW = snapWidth(c.demo_width ?? 1920);
    const curDemoFps = Math.round(Number(c.demo_fps ?? 30));
    const curDemoQ = Number(c.demo_quality ?? 88);

    await U.openModal({
      title: "Настройки Classroom Manager",
      subtitle: `Версия v${state.version}, все изменения применяются мгновенно`,
      iconName: "settings",
      wide: true,
      bodyHtml: `
        <div class="settings-sec">
          <div class="section-label">Курсор препода, рисование и экран бана</div>
          <div class="field-row-2">
            <div class="field-group">
              <label>Цвет и подпись курсора</label>
              <div class="row-gap">
                <input id="set-ptr-color" type="color" class="color-dot-input" value="${ptrCol}" />
                <div class="swatches" id="set-ptr-swatches">${SWATCHES.map((sw) => `<button type="button" class="swatch${sw.toLowerCase() === ptrCol.toLowerCase() ? " active" : ""}" style="background:${sw}" data-ptr-sw="${sw}"></button>`).join("")}</div>
              </div>
              <input id="set-ptr-label" class="input mt-8" value="${U.escapeHtml(c.pointer_label || "Препод")}" placeholder="Препод" />
            </div>
            <div class="field-group">
              <label>Рисование на экране (по умолчанию)</label>
              <div class="row-gap">
                <input id="set-draw-color" type="color" class="color-dot-input" value="${drawCol}" />
                <label class="hud-mini-field"><span>Шлейф (с)</span><input id="set-draw-fade" class="input mono toolbar-input" type="number" step="0.5" min="0.5" max="10" style="width:74px;" value="${c.draw_fade_seconds ?? 2.0}" /></label>
                <label class="hud-mini-field"><span>Толщ.</span><input id="set-draw-w" class="input mono toolbar-input" type="number" min="2" max="16" style="width:62px;" value="${c.draw_width ?? 5}" /></label>
              </div>
            </div>
          </div>

          <div class="field-row-2 mt-8">
            <div style="display:flex;flex-direction:column;gap:8px;">
              <div class="field-group"><label>Заголовок экрана бана</label><input id="set-lock-title" class="input" value="${U.escapeHtml(c.lock_title || "ЭКРАН ЗАБЛОКИРОВАН")}" /></div>
              <div class="field-group"><label>Текст / причина бана</label><input id="set-lock-msg" class="input" value="${U.escapeHtml(c.lock_message || "Экран заблокирован преподавателем")}" /></div>
              <div class="field-group"><label>Акцентный цвет бана</label><input id="set-lock-color" type="color" class="color-dot-input" value="${lockCol}" /></div>
            </div>
            <div class="field-group">
              <label>Живой предпросмотр экрана бана (автоподгонка текста)</label>
              <div id="ban-preview-box" class="ban-preview-box">
                <div id="ban-preview-icon" class="ban-preview-icon">✕</div>
                <div id="ban-preview-title" class="ban-preview-title"></div>
                <div id="ban-preview-msg" class="ban-preview-msg"></div>
              </div>
            </div>
          </div>
        </div>

        <div class="settings-sec">
          <div class="section-label">Готовые пресеты качества и 60 FPS</div>
          <div class="preset-grid" id="set-preset-grid">
            ${STREAM_PRESETS.map((p) => `<button type="button" class="preset-card${p.width === curW && p.fps === curFps ? " active" : ""}" data-preset-id="${p.id}"><b>${U.escapeHtml(p.title)}</b><span>${U.escapeHtml(p.res)}, ${p.fps} FPS</span></button>`).join("")}
          </div>
          <div class="field-row-2 mt-8">
            <div class="field-group">
              <label>Просмотр ученика (Ширина × Высота)</label>
              <select id="set-live-w" class="select">${RES_OPTIONS.map((o) => `<option value="${o.value}" ${String(curW) === o.value ? "selected" : ""}>${U.escapeHtml(o.label)}</option>`).join("")}</select>
            </div>
            <div class="field-group">
              <label>Частота кадров (просмотр)</label>
              <select id="set-live-fps" class="select">
                <option value="60" ${curFps === 60 ? "selected" : ""}>60 FPS (максимум)</option>
                <option value="45" ${curFps === 45 ? "selected" : ""}>45 FPS</option>
                <option value="30" ${curFps === 30 ? "selected" : ""}>30 FPS</option>
                <option value="20" ${curFps === 20 ? "selected" : ""}>20 FPS</option>
                <option value="15" ${curFps === 15 ? "selected" : ""}>15 FPS (эконом)</option>
              </select>
            </div>
          </div>
          <div class="field-group">
            <div class="row-between"><label>Чёткость JPEG (просмотр)</label><b id="set-live-q-val" class="mono">${curQ}%</b></div>
            <input id="set-live-q" class="slider" type="range" min="60" max="96" step="2" value="${curQ}" />
          </div>
          <div class="field-row-2">
            <div class="field-group">
              <label>Демонстрация учителя (Ширина × Высота)</label>
              <select id="set-demo-w" class="select">${RES_OPTIONS.map((o) => `<option value="${o.value}" ${String(curDemoW) === o.value ? "selected" : ""}>${U.escapeHtml(o.label)}</option>`).join("")}</select>
            </div>
            <div class="field-group">
              <label>FPS демонстрации</label>
              <select id="set-demo-fps" class="select">
                <option value="60" ${curDemoFps === 60 ? "selected" : ""}>60 FPS (максимум)</option>
                <option value="45" ${curDemoFps === 45 ? "selected" : ""}>45 FPS</option>
                <option value="30" ${curDemoFps === 30 ? "selected" : ""}>30 FPS (плавно)</option>
                <option value="15" ${curDemoFps === 15 ? "selected" : ""}>15 FPS (эконом)</option>
              </select>
            </div>
          </div>
          <div class="field-group">
            <div class="row-between"><label>Чёткость демонстрации</label><b id="set-demo-q-val" class="mono">${curDemoQ}%</b></div>
            <input id="set-demo-q" class="slider" type="range" min="65" max="95" step="1" value="${curDemoQ}" />
          </div>
        </div>

        <div class="settings-sec">
          <div class="section-label">Сеть, питание, вход и автообновление</div>
          <div class="field-row-2">
            <div class="field-group"><label>TCP-порт сервера</label><input id="set-tcp" class="input mono" type="number" value="${c.tcp_port ?? 45455}" /></div>
            <div class="field-group"><label>UDP-порт автопоиска</label><input id="set-udp" class="input mono" type="number" value="${c.discovery_port ?? 45454}" /></div>
          </div>
          <div class="field-group"><label>Таймер перед выключением / ребутом (сек)</label><input id="set-power-cd" class="input mono" type="number" min="0" max="120" value="${c.power_countdown_seconds ?? 20}" /></div>
          <label class="check-row"><input id="set-remember" type="checkbox" ${c.remember_login ? "checked" : ""} /><span>Запомнить вход учителя на этом ПК</span></label>
          <label class="check-row"><input id="set-autoupd" type="checkbox" ${c.auto_update_check !== false ? "checked" : ""} /><span>Автоматически проверять обновления на GitHub</span></label>
          <div class="field-group"><label>Сменить пароль учителя (оставьте пустым, чтобы не менять)</label><input id="set-new-pw" class="input" type="password" placeholder="Новый пароль..." /></div>
        </div>
      `,
      onMount: ({ card }) => {
        updateBanPreview(card);
        ["#set-lock-title", "#set-lock-msg", "#set-lock-color"].forEach((s) => qs(s, card).addEventListener("input", () => updateBanPreview(card)));
        qsa("[data-ptr-sw]", card).forEach((sw) => sw.addEventListener("click", () => {
          qs("#set-ptr-color", card).value = sw.dataset.ptrSw;
          qsa("[data-ptr-sw]", card).forEach((x) => x.classList.toggle("active", x === sw));
        }));
        qs("#set-live-q", card).oninput = (e) => { qs("#set-live-q-val", card).textContent = `${e.target.value}%`; };
        qs("#set-demo-q", card).oninput = (e) => { qs("#set-demo-q-val", card).textContent = `${e.target.value}%`; };
        qsa("[data-preset-id]", card).forEach((btn) => btn.addEventListener("click", () => {
          const p = STREAM_PRESETS.find((x) => x.id === btn.dataset.presetId);
          if (!p) return;
          qsa("[data-preset-id]", card).forEach((x) => x.classList.toggle("active", x === btn));
          qs("#set-live-w", card).value = String(p.width);
          qs("#set-live-fps", card).value = String(p.fps);
          qs("#set-live-q", card).value = String(p.quality);
          qs("#set-live-q-val", card).textContent = `${p.quality}%`;
          U.syncSelect(qs("#set-live-w", card));
          U.syncSelect(qs("#set-live-fps", card));
        }));
      },
      buttons: [
        { label: "Проверить обновления", icon: "download", onClick: () => openUpdatesModal() },
        { label: "Отмена" },
        { label: "Сохранить", cls: "btn-primary", icon: "check", onClick: async ({ card, close, btn }) => {
          const patch = {
            pointer_color: qs("#set-ptr-color", card).value,
            pointer_label: qs("#set-ptr-label", card).value.trim() || "Препод",
            draw_color: qs("#set-draw-color", card).value,
            draw_fade_seconds: Math.max(0.5, Math.min(10, Number(qs("#set-draw-fade", card).value) || 2)),
            draw_width: Math.max(2, Math.min(16, Number(qs("#set-draw-w", card).value) || 5)),
            lock_title: qs("#set-lock-title", card).value.trim() || "ЭКРАН ЗАБЛОКИРОВАН",
            lock_message: qs("#set-lock-msg", card).value.trim(),
            lock_color: qs("#set-lock-color", card).value,
            live_width: Number(qs("#set-live-w", card).value),
            live_fps: Number(qs("#set-live-fps", card).value),
            live_quality: Number(qs("#set-live-q", card).value),
            demo_width: Number(qs("#set-demo-w", card).value),
            demo_fps: Number(qs("#set-demo-fps", card).value),
            demo_quality: Number(qs("#set-demo-q", card).value),
            power_countdown_seconds: Math.max(0, Math.min(120, Number(qs("#set-power-cd", card).value) || 20)),
            tcp_port: Number(qs("#set-tcp", card).value) || 45455,
            discovery_port: Number(qs("#set-udp", card).value) || 45454,
            remember_login: qs("#set-remember", card).checked,
            auto_update_check: qs("#set-autoupd", card).checked,
          };
          const newPw = qs("#set-new-pw", card).value;
          btn.classList.add("is-loading"); btn.disabled = true;
          try {
            const res = await rpc("save_settings", { patch });
            state.config = res.config_public;
            state.hud.drawColor = patch.draw_color;
            state.hud.drawFade = patch.draw_fade_seconds;
            state.hud.drawWidth = patch.draw_width;
            if (newPw) {
              if (newPw.length < 4) throw new Error("Новый пароль должен быть не короче 4 символов");
              await rpc("change_password", { new_password: newPw });
            }
            U.toast("Настройки сохранены", "Все изменения применены.", "success");
            close(true);
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
          finally { btn.classList.remove("is-loading"); btn.disabled = false; }
        }},
      ],
    });
  }

  // ================= UPDATES MODAL =================
  async function checkUpdatesSilent() {
    try {
      const r = await rpc("check_updates");
      if (r.release && r.has_update) {
        state.latestRelease = r.release;
        $("update-pill").classList.remove("hidden");
        $("update-pill-text").textContent = r.release.tag_name || "Обновить";
      }
    } catch (_) {}
  }

  async function openUpdatesModal() {
    let rel = state.latestRelease;
    let errTxt = "";
    try {
      const r = await rpc("check_updates");
      rel = r.release || null;
      state.latestRelease = rel;
      if (r.has_update && rel) {
        $("update-pill").classList.remove("hidden");
        $("update-pill-text").textContent = rel.tag_name || "Обновить";
      }
    } catch (e) { errTxt = e.message; }

    const online = Array.from(state.students.values()).filter((s) => s.online);
    const hasNew = rel && rel.tag_name && rel.tag_name.replace(/^v/i, "") !== state.version;

    await U.openModal({
      title: "Центр обновлений",
      subtitle: `Текущая версия учителя: v${state.version}`,
      iconName: "download",
      wide: true,
      bodyHtml: `
        <div class="settings-sec">
          <div class="row-between">
            <div>
              <div style="font-weight:800;font-size:15px;">${rel ? `Последний релиз на GitHub: ${U.escapeHtml(rel.tag_name)}` : "Проверка релизов GitHub"}</div>
              <div class="muted">${errTxt ? U.escapeHtml(errTxt) : (hasNew ? "Доступно обновление! Атомарная замена файла без консоли и ошибок." : "У вас установлена актуальная версия.")}</div>
            </div>
            ${rel && rel.teacher_url ? `<button id="upd-teacher-btn" class="btn btn-primary btn-sm" type="button">Обновить ПК учителя</button>` : ""}
          </div>
        </div>
        <div class="settings-sec">
          <div class="row-between">
            <div class="section-label">Версии агентов на ПК учеников (${online.length} онлайн)</div>
            ${rel && rel.student_url && online.length ? `<button id="upd-all-students" class="btn btn-success btn-sm" type="button">Обновить всех учеников</button>` : ""}
          </div>
          <table class="update-table">
            <thead><tr><th>Компьютер</th><th>IP</th><th>Версия</th><th>Статус</th></tr></thead>
            <tbody id="upd-tbody">
              ${online.length ? online.map((s) => `
                <tr data-upd-row="${U.escapeHtml(s.client_id)}">
                  <td><b>${U.escapeHtml(s.label)}</b></td>
                  <td class="mono muted">${U.escapeHtml(s.ip)}</td>
                  <td class="mono">v${U.escapeHtml(s.app_version || "нет")}</td>
                  <td data-upd-st>${rel && s.app_version === rel.tag_name.replace(/^v/i, "") ? '<span class="badge badge-online">Актуальна</span>' : '<span class="badge badge-accent">Готово</span>'}</td>
                </tr>`).join("") : '<tr><td colspan="4" class="muted">Нет подключённых ПК</td></tr>'}
            </tbody>
          </table>
        </div>
      `,
      onMount: ({ card }) => {
        const tb = qs("#upd-teacher-btn", card);
        if (tb) tb.onclick = async () => {
          tb.classList.add("is-loading"); tb.disabled = true;
          try {
            await rpc("apply_teacher_update", { url: rel.teacher_url });
            U.toast("Обновление скачано", "Приложение учителя перезапустится автоматически.", "success", 6000);
          } catch (e) { U.toast("Ошибка обновления", e.message, "error"); tb.classList.remove("is-loading"); tb.disabled = false; }
        };
        const sb = qs("#upd-all-students", card);
        if (sb) sb.onclick = async () => {
          sb.classList.add("is-loading"); sb.disabled = true;
          try {
            const res = await rpc("update_students", { url: rel.student_url, client_ids: online.map((s) => s.client_id) });
            const results = res.results || {};
            Object.keys(results).forEach((cid) => {
              const cell = qs(`[data-upd-row="${CSS.escape(cid)}"] [data-upd-st]`, card);
              if (!cell) return;
              const ok = results[cid] && results[cid].ok;
              cell.innerHTML = ok ? '<span class="badge badge-online">Перезапуск</span>' : `<span class="badge badge-ban">${U.escapeHtml((results[cid] && results[cid].error) || "Ошибка")}</span>`;
            });
            U.toast("Рассылка обновлений завершена", "Ученики автоматически перезапустятся.", "success");
          } catch (e) { U.toast("Ошибка", e.message, "error"); }
          finally { sb.classList.remove("is-loading"); sb.disabled = false; }
        };
      },
      buttons: [{ label: "Закрыть" }],
    });
  }

  // ================= FULL-SCREEN REMOTE CONTROL HUD =================
  function openRemoteHud(cid) {
    const s = state.students.get(cid);
    if (!s || !s.online) return;
    const cfg = state.config || {};
    state.hud.open = true;
    state.hud.cid = cid;
    state.hud.mode = "view";
    state.hud.drawOn = false;
    state.hud.sysKey = false;
    state.hud.monitor = s.active_monitor > 0 ? s.active_monitor : 1;
    state.hud.width = snapWidth(cfg.live_width ?? 1920);
    state.hud.fps = Math.max(5, Math.min(60, Math.round(Number(cfg.live_fps ?? 60))));
    state.hud.quality = Math.max(40, Math.min(96, Math.round(Number(cfg.live_quality ?? 86))));
    state.hud.drawColor = cfg.draw_color || "#FF2E93";
    state.hud.drawWidth = Number(cfg.draw_width || 5);
    state.hud.drawFade = Number(cfg.draw_fade_seconds || 2.0);
    state.hud.strokes = [];
    state.hud.frames = 0;
    state.hud.fpsTick = performance.now();

    $("remote-hud").classList.remove("hidden", "is-leaving");
    $("hud-draw-bar").classList.add("hidden");
    $("hud-quality-pop").classList.add("hidden");
    $("hud-draw-toggle").classList.remove("btn-primary");
    $("hud-syskey-btn").classList.remove("btn-warning");
    $("draw-color").value = state.hud.drawColor;
    $("draw-width").value = String(state.hud.drawWidth);
    $("draw-width-val").textContent = `${state.hud.drawWidth}px`;
    $("draw-fade").value = String(state.hud.drawFade);
    $("draw-fade-val").textContent = `${state.hud.drawFade.toFixed(1)}с`;

    const mons = Array.isArray(s.monitors) && s.monitors.length ? s.monitors : [{ index: 1, width: 1920, height: 1080 }];
    const monSel = $("hud-monitor");
    monSel.innerHTML = mons.map((m) => `<option value="${m.index}">Монитор ${m.index} (${m.width}×${m.height})</option>`).join("")
      + (mons.length > 1 ? `<option value="0">Все экраны</option>` : "");
    monSel.value = String(state.hud.monitor);
    U.syncSelect(monSel);

    const matched = findMatchingPreset(state.hud.width, state.hud.fps);
    $("hud-quality").value = matched.id;
    U.syncSelect($("hud-quality"));
    $("hq-res").value = String(state.hud.width);
    $("hq-fps").value = String(state.hud.fps);
    $("hq-q").value = String(state.hud.quality);
    $("hq-q-val").textContent = `${state.hud.quality}%`;
    U.syncSelect($("hq-res"));
    U.syncSelect($("hq-fps"));

    updateHudModeButtons();
    updateHudHeader();
    pushHudScreenControl();
    startHudOverlayLoop();
    if (PREVIEW_SCENE) paintPreviewHudFrame();
    requestAnimationFrame(() => fitHudCanvas());
    setTimeout(() => { fitHudCanvas(); $("hud-video").focus(); }, 60);
  }

  function closeRemoteHud() {
    if (!state.hud.open) return;
    safeReleaseHudControls(true);
    state.hud.open = false;
    state.hud.cid = null;
    $("hud-quality-pop").classList.add("hidden");
    if (state.hud.rafId) { cancelAnimationFrame(state.hud.rafId); state.hud.rafId = 0; }
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    const hud = $("remote-hud");
    hud.classList.add("is-leaving");
    setTimeout(() => {
      hud.classList.add("hidden");
      hud.classList.remove("is-leaving");
    }, 220);
  }

  // Pause ONLY keyboard/syskey forwarding when Teacher window loses OS focus
  // (keeps takeover mouse/keyboard lock intact until Teacher switches mode or closes HUD).
  function pauseHudKeysOnBlur() {
    if (!state.hud.open) return;
    const cid = state.hud.cid;
    wsSend({ type: "sys_key_hook", enabled: false, client_id: cid || "" });
    if (cid) {
      wsSend({ type: "remote_input", client_id: cid, payload: { event: "release_keys" } });
    }
  }

  function resumeHudKeysOnFocus() {
    if (!state.hud.open || !state.hud.cid) return;
    if (state.hud.sysKey && (state.hud.mode === "takeover" || state.hud.mode === "pointer")) {
      wsSend({ type: "sys_key_hook", enabled: true, client_id: state.hud.cid });
    }
  }

  function safeReleaseHudControls(hidePointer) {
    const cid = state.hud.cid;
    if (state.hud.sysKey) { state.hud.sysKey = false; $("hud-syskey-btn").classList.remove("btn-warning"); }
    wsSend({ type: "sys_key_hook", enabled: false, client_id: cid || "" });
    if (cid) {
      wsSend({ type: "remote_input", client_id: cid, payload: { event: "release_keys" } });
      wsSend({ type: "remote_input", client_id: cid, payload: { event: "input_block", enabled: false } });
      if (hidePointer) {
        wsSend({ type: "remote_input", client_id: cid, payload: { event: "pointer_hide" } });
        wsSend({ type: "screen_control", client_id: cid, mode: 1, fps: Number((state.config && state.config.thumb_fps) || 1.0), width: Number((state.config && state.config.thumb_width) || 480), quality: 72, monitor: state.hud.monitor, fast: false });
      }
    }
  }

  function updateHudHeader() {
    const s = state.students.get(state.hud.cid);
    if (!s) return;
    $("hud-student-name").textContent = s.label;
    const tags = [`<span class="hud-tag">${U.escapeHtml(s.ip)}</span>`, `<span class="hud-tag">${state.hud.fpsVal || state.hud.fps} FPS</span>`];
    if (state.hud.resW && state.hud.resH) tags.push(`<span class="hud-tag">${state.hud.resW}×${state.hud.resH}</span>`);
    $("hud-student-tags").innerHTML = tags.join("");
    $("hud-status-dot").classList.toggle("online", s.online);
    const lb = $("hud-lock-btn");
    lb.textContent = s.locked ? "Разбанить" : "Забанить";
    lb.classList.toggle("btn-danger", !s.locked);
    lb.classList.toggle("btn-success", s.locked);
  }

  function updateHudModeButtons() {
    qsa("[data-hud-mode]").forEach((b) => b.classList.toggle("active", b.dataset.hudMode === state.hud.mode));
    const hints = {
      view: "Режим наблюдения. Выберите «Взять на себя» или «Показать на ПК».",
      takeover: "Взять на себя: физическая мышь и клавиатура ученика заблокированы, горячие клавиши активны.",
      pointer: "Показать на ПК: два независимых курсора — курсор ученика свободен, клики и горячие клавиши работают.",
    };
    $("hud-hint").textContent = state.hud.drawOn
      ? "Рисование активно: проведите по экрану, линия плавно исчезнет с конца."
      : (hints[state.hud.mode] || "");
    $("hud-video").style.cursor = state.hud.drawOn ? "crosshair" : (state.hud.mode === "view" ? "default" : "pointer");
  }

  function setHudMode(newMode) {
    const cid = state.hud.cid;
    if (!cid) return;
    const mode = (newMode === "takeover" || newMode === "pointer") ? newMode : "view";
    state.hud.mode = mode;
    wsSend({ type: "remote_input", client_id: cid, payload: { event: "release_keys" } });
    wsSend({ type: "remote_input", client_id: cid, payload: { event: "input_block", enabled: mode === "takeover" } });
    if (mode !== "pointer") {
      wsSend({ type: "remote_input", client_id: cid, payload: { event: "pointer_hide" } });
    }
    // Automatically enable OS hotkey forwarding (Win, Alt+Tab, Alt+F4, Ctrl+Esc) in active control modes
    const wantSysKeys = mode === "takeover" || mode === "pointer";
    state.hud.sysKey = wantSysKeys;
    $("hud-syskey-btn").classList.toggle("btn-warning", wantSysKeys);
    wsSend({ type: "sys_key_hook", enabled: wantSysKeys, client_id: cid });

    updateHudModeButtons();
    if (document.activeElement && document.activeElement !== $("hud-video")) {
      document.activeElement.blur();
    }
    $("hud-video").focus();
  }

  function pushHudScreenControl() {
    if (!state.hud.open || !state.hud.cid) return;
    wsSend({
      type: "screen_control",
      client_id: state.hud.cid,
      mode: 2,
      fps: state.hud.fps,
      width: state.hud.width,
      quality: state.hud.quality,
      monitor: Number($("hud-monitor").value) || 1,
      fast: state.hud.fps >= 25,
    });
  }

  function hudNormalizedCoords(ev) {
    const r = $("hud-video").getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return null;
    return { x: Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)), y: Math.max(0, Math.min(1, (ev.clientY - r.top) / r.height)) };
  }

  function fitHudCanvas() {
    const stage = qs(".hud-stage");
    const v = $("hud-video");
    const o = $("hud-overlay");
    if (!stage || !v || !o) return;
    const sw = stage.clientWidth;
    const sh = stage.clientHeight;
    const vw = v.width || 1920;
    const vh = v.height || 1080;
    if (sw <= 0 || sh <= 0 || vw <= 0 || vh <= 0) return;
    // Scale proportionally to fill the entire HUD stage cleanly (including upscaling 720p/900p/1080p)
    const scale = Math.min(sw / vw, sh / vh);
    const dw = Math.max(1, Math.round(vw * scale));
    const dh = Math.max(1, Math.round(vh * scale));
    if (v.style.width !== `${dw}px`) v.style.width = `${dw}px`;
    if (v.style.height !== `${dh}px`) v.style.height = `${dh}px`;
    if (o.style.width !== `${dw}px`) o.style.width = `${dw}px`;
    if (o.style.height !== `${dh}px`) o.style.height = `${dh}px`;
    if (o.width !== dw || o.height !== dh) {
      o.width = dw;
      o.height = dh;
    }
  }
  function syncHudOverlaySize() { fitHudCanvas(); }
  window.addEventListener("resize", () => { if (state.hud.open) fitHudCanvas(); });
  if (typeof ResizeObserver === "function") {
    const hudStageEl = qs(".hud-stage");
    if (hudStageEl) new ResizeObserver(() => { if (state.hud.open) fitHudCanvas(); }).observe(hudStageEl);
  }

  function renderDrawSwatches() {
    $("draw-swatches").innerHTML = SWATCHES.map((c) => `<button type="button" class="swatch${c === "#FF2E93" ? " active" : ""}" style="background:${c}" data-draw-sw="${c}"></button>`).join("");
    qsa("[data-draw-sw]").forEach((b) => b.addEventListener("click", () => {
      state.hud.drawColor = b.dataset.drawSw;
      $("draw-color").value = state.hud.drawColor;
      qsa("[data-draw-sw]").forEach((x) => x.classList.toggle("active", x === b));
    }));
  }

  function startHudOverlayLoop() {
    const loop = () => {
      if (!state.hud.open) return;
      const o = $("hud-overlay");
      const r = $("hud-video").getBoundingClientRect();
      if (Math.round(r.width) !== o.width || Math.round(r.height) !== o.height) syncHudOverlaySize();
      const ctx = o.getContext("2d");
      ctx.clearRect(0, 0, o.width, o.height);
      const now = performance.now() / 1000;
      const alive = [];
      for (const st of state.hud.strokes) {
        const fade = st.fade || 2.0;
        ctx.save(); ctx.lineCap = "round"; ctx.lineJoin = "round"; ctx.strokeStyle = st.color; ctx.lineWidth = st.width;
        if (st.tool === "freehand") {
          const pts = st.pts.filter((p) => (now - p.t) < fade);
          if (pts.length >= 2) {
            st.pts = pts;
            for (let i = 1; i < pts.length; i++) {
              ctx.globalAlpha = Math.max(0, 1 - (now - pts[i].t) / fade);
              ctx.beginPath(); ctx.moveTo(pts[i - 1].x * o.width, pts[i - 1].y * o.height); ctx.lineTo(pts[i].x * o.width, pts[i].y * o.height); ctx.stroke();
            }
            alive.push(st);
          } else if (st.active) alive.push(st);
        } else {
          const age = st.doneAt ? (now - st.doneAt) : 0;
          if (age < fade) {
            ctx.globalAlpha = Math.max(0, 1 - age / fade);
            const sx = st.start.x * o.width, sy = st.start.y * o.height;
            const ex = st.end.x * o.width, ey = st.end.y * o.height;
            ctx.beginPath();
            if (st.tool === "line") { ctx.moveTo(sx, sy); ctx.lineTo(ex, ey); ctx.stroke(); }
            else if (st.tool === "rect") ctx.strokeRect(Math.min(sx, ex), Math.min(sy, ey), Math.abs(ex - sx), Math.abs(ey - sy));
            else if (st.tool === "ellipse") { ctx.ellipse((sx + ex) / 2, (sy + ey) / 2, Math.abs(ex - sx) / 2, Math.abs(ey - sy) / 2, 0, 0, Math.PI * 2); ctx.stroke(); }
            else if (st.tool === "arrow") {
              const ang = Math.atan2(ey - sy, ex - sx); const hl = 16 + st.width;
              ctx.moveTo(sx, sy); ctx.lineTo(ex, ey);
              ctx.moveTo(ex, ey); ctx.lineTo(ex - hl * Math.cos(ang - 0.45), ey - hl * Math.sin(ang - 0.45));
              ctx.moveTo(ex, ey); ctx.lineTo(ex - hl * Math.cos(ang + 0.45), ey - hl * Math.sin(ang + 0.45));
              ctx.stroke();
            }
            alive.push(st);
          }
        }
        ctx.restore();
      }
      state.hud.strokes = alive;
      if (PREVIEW_SCENE === "remote_hud") paintPreviewPointerOverlay(ctx, o.width, o.height);
      state.hud.rafId = requestAnimationFrame(loop);
    };
    state.hud.rafId = requestAnimationFrame(loop);
  }

  function bindHudEvents() {
    $("hud-back-btn").addEventListener("click", closeRemoteHud);
    qsa("[data-hud-mode]").forEach((b) => b.addEventListener("click", () => setHudMode(b.dataset.hudMode)));
    $("hud-monitor").addEventListener("change", () => { state.hud.monitor = Number($("hud-monitor").value) || 1; pushHudScreenControl(); });
    $("hud-quality").addEventListener("change", () => {
      const p = STREAM_PRESETS.find((x) => x.id === $("hud-quality").value);
      if (!p) return;
      state.hud.width = p.width; state.hud.fps = p.fps; state.hud.quality = p.quality;
      $("hq-res").value = String(p.width); $("hq-fps").value = String(p.fps); $("hq-q").value = String(p.quality); $("hq-q-val").textContent = `${p.quality}%`;
      U.syncSelect($("hq-res")); U.syncSelect($("hq-fps"));
      pushHudScreenControl();
      updateHudHeader();
    });
    $("hud-quality-gear").addEventListener("click", (e) => {
      e.stopPropagation();
      $("hud-quality-pop").classList.toggle("hidden");
    });
    $("hq-q").addEventListener("input", (e) => { $("hq-q-val").textContent = `${e.target.value}%`; });
    $("hq-apply").addEventListener("click", () => {
      state.hud.width = Number($("hq-res").value);
      state.hud.fps = Number($("hq-fps").value);
      state.hud.quality = Number($("hq-q").value);
      const matched = findMatchingPreset(state.hud.width, state.hud.fps);
      $("hud-quality").value = matched.id;
      U.syncSelect($("hud-quality"));
      pushHudScreenControl();
      updateHudHeader();
      $("hud-quality-pop").classList.add("hidden");
      if (state.config) {
        state.config.live_width = state.hud.width; state.config.live_fps = state.hud.fps; state.config.live_quality = state.hud.quality;
        rpc("save_settings", { patch: { live_width: state.hud.width, live_fps: state.hud.fps, live_quality: state.hud.quality } }).catch(() => {});
      }
      U.toast("Качество обновлено", `${state.hud.width === 0 ? "Оригинал 1:1" : state.hud.width + "px"}, ${state.hud.fps} FPS, ${state.hud.quality}%`, "success", 2200);
    });
    $("hud-draw-toggle").addEventListener("click", () => {
      state.hud.drawOn = !state.hud.drawOn;
      $("hud-draw-bar").classList.toggle("hidden", !state.hud.drawOn);
      $("hud-draw-toggle").classList.toggle("btn-primary", state.hud.drawOn);
      updateHudModeButtons();
    });
    qsa("[data-draw-tool]").forEach((b) => b.addEventListener("click", () => {
      state.hud.drawTool = b.dataset.drawTool;
      qsa("[data-draw-tool]").forEach((x) => x.classList.toggle("active", x === b));
    }));
    $("draw-color").addEventListener("input", (e) => { state.hud.drawColor = e.target.value; });
    $("draw-width").addEventListener("input", (e) => { state.hud.drawWidth = Number(e.target.value); $("draw-width-val").textContent = `${state.hud.drawWidth}px`; });
    $("draw-fade").addEventListener("input", (e) => { state.hud.drawFade = Number(e.target.value); $("draw-fade-val").textContent = `${state.hud.drawFade.toFixed(1)}с`; });
    $("draw-clear-btn").addEventListener("click", () => {
      state.hud.strokes = [];
      if (state.hud.cid) wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "draw_clear" } });
    });
    $("hud-syskey-btn").addEventListener("click", () => {
      state.hud.sysKey = !state.hud.sysKey;
      $("hud-syskey-btn").classList.toggle("btn-warning", state.hud.sysKey);
      wsSend({ type: "sys_key_hook", enabled: state.hud.sysKey, client_id: state.hud.cid || "" });
      U.toast("Системные клавиши", state.hud.sysKey ? "Win, Alt+Tab и Alt+F4 передаются ученику, пока окно активно." : "Перехват отключён.", "info", 2400);
    });
    $("hud-lock-btn").addEventListener("click", () => { const s = state.students.get(state.hud.cid); if (s) toggleLock([s.client_id], !s.locked); });
    $("hud-power-btn").addEventListener("click", () => { const s = state.students.get(state.hud.cid); if (s) confirmAndPower([s.client_id], "reboot", s.label); });
    $("hud-fs-btn").addEventListener("click", () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else $("remote-hud").requestFullscreen().catch(() => {});
    });
    document.addEventListener("fullscreenchange", () => {
      $("hud-fs-btn").innerHTML = U.icon(document.fullscreenElement ? "minimize" : "maximize", 15);
    });

    const hv = $("hud-video");
    const btnName = (b) => (b === 2 ? "right" : b === 1 ? "middle" : "left");
    hv.addEventListener("contextmenu", (e) => e.preventDefault());
    hv.addEventListener("pointerdown", (e) => {
      hv.focus();
      const pt = hudNormalizedCoords(e);
      if (!pt || !state.hud.cid) return;
      if (state.hud.drawOn) {
        const now = performance.now() / 1000;
        const st = { tool: state.hud.drawTool, color: state.hud.drawColor, width: state.hud.drawWidth, fade: state.hud.drawFade, pts: [{ x: pt.x, y: pt.y, t: now }], start: pt, end: pt, active: true, doneAt: 0 };
        state.hud.drawingShape = st; state.hud.strokes.push(st);
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "draw_start", tool: st.tool, x: pt.x, y: pt.y, color: st.color, width: st.width, fade: st.fade, monitor: state.hud.monitor } });
        return;
      }
      if (state.hud.mode === "view") return;
      if (state.hud.mode === "pointer") {
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "pointer_click", x: pt.x, y: pt.y, button: btnName(e.button), color: (state.config && state.config.pointer_color) || "#FF2E93", label: (state.config && state.config.pointer_label) || "Препод", monitor: state.hud.monitor } });
      }
      wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "mouse_down", x: pt.x, y: pt.y, button: btnName(e.button), monitor: state.hud.monitor, restore_cursor: state.hud.mode === "pointer" } });
    });
    hv.addEventListener("pointermove", (e) => {
      const pt = hudNormalizedCoords(e);
      if (!pt || !state.hud.cid) return;
      const nowMs = performance.now();
      if (state.hud.drawOn && state.hud.drawingShape) {
        const st = state.hud.drawingShape;
        if (st.tool === "freehand") st.pts.push({ x: pt.x, y: pt.y, t: nowMs / 1000 });
        else st.end = pt;
        if (nowMs - state.hud.lastMoveSend > 14) {
          state.hud.lastMoveSend = nowMs;
          wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "draw_move", x: pt.x, y: pt.y, monitor: state.hud.monitor } });
        }
        return;
      }
      if (state.hud.mode === "view") return;
      if (state.hud.mode === "pointer") {
        if (nowMs - state.hud.lastPointerSend > 14) {
          state.hud.lastPointerSend = nowMs;
          wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "pointer_move", x: pt.x, y: pt.y, color: (state.config && state.config.pointer_color) || "#FF2E93", label: (state.config && state.config.pointer_label) || "Препод", monitor: state.hud.monitor } });
          // Keep student's physical Windows cursor completely independent when hovering;
          // only drag when teacher is actively holding a mouse button.
          if (e.buttons !== 0) {
            wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "mouse_move", x: pt.x, y: pt.y, monitor: state.hud.monitor } });
          }
        }
      } else if (nowMs - state.hud.lastMoveSend > 12) {
        state.hud.lastMoveSend = nowMs;
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "mouse_move", x: pt.x, y: pt.y, monitor: state.hud.monitor } });
      }
    });
    hv.addEventListener("pointerup", (e) => {
      const pt = hudNormalizedCoords(e);
      if (!pt || !state.hud.cid) return;
      if (state.hud.drawOn && state.hud.drawingShape) {
        state.hud.drawingShape.active = false;
        state.hud.drawingShape.doneAt = performance.now() / 1000;
        state.hud.drawingShape = null;
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "draw_end", x: pt.x, y: pt.y, monitor: state.hud.monitor } });
        return;
      }
      if (state.hud.mode === "view") return;
      wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "mouse_up", x: pt.x, y: pt.y, button: btnName(e.button), monitor: state.hud.monitor, restore_cursor: state.hud.mode === "pointer" } });
    });
    hv.addEventListener("wheel", (e) => {
      if (state.hud.mode === "view" || !state.hud.cid) return;
      e.preventDefault();
      const pt = hudNormalizedCoords(e);
      const payload = { event: "mouse_wheel", delta: e.deltaY < 0 ? 120 : -120, monitor: state.hud.monitor };
      if (state.hud.mode === "pointer" && pt) {
        payload.x = pt.x;
        payload.y = pt.y;
        payload.restore_cursor = true;
      }
      wsSend({ type: "remote_input", client_id: state.hud.cid, payload });
    }, { passive: false });

    window.addEventListener("keydown", (e) => {
      if (!state.hud.open || !state.hud.cid) return;
      if (e.key === "Escape" && state.hud.mode === "view") { closeRemoteHud(); return; }
      if (e.key === "F11") { e.preventDefault(); $("hud-fs-btn").click(); return; }
      if (state.hud.mode === "view") return;
      const ae = document.activeElement;
      if (ae && (ae.tagName === "INPUT" || ae.tagName === "TEXTAREA")) return;
      e.preventDefault();
      e.stopPropagation();
      // Cyrillic / non-ASCII typing without Ctrl/Alt/Meta -> inject Unicode via key_text
      if (!e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && e.key.charCodeAt(0) > 127) {
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "key_text", text: e.key } });
        return;
      }
      // Physical key code (works identically for Ctrl+C/V/Z/A/S, Alt+..., Shift+..., F1..F12 regardless of RU/EN layout!)
      const mapped = CODE_TO_WIN32[e.code];
      if (mapped) wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "key_down", vk: mapped[0], scan: mapped[1], extended: mapped[2] } });
    }, true);
    window.addEventListener("keyup", (e) => {
      if (!state.hud.open || !state.hud.cid || state.hud.mode === "view") return;
      const ae = document.activeElement;
      if (ae && (ae.tagName === "INPUT" || ae.tagName === "TEXTAREA")) return;
      const mapped = CODE_TO_WIN32[e.code];
      if (mapped) wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "key_up", vk: mapped[0], scan: mapped[1], extended: mapped[2] } });
    }, true);
    window.addEventListener("blur", () => { pauseHudKeysOnBlur(); });
    window.addEventListener("focus", () => { resumeHudKeysOnFocus(); });
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) pauseHudKeysOnBlur();
      else resumeHudKeysOnFocus();
    });
  }

  // ================= POWERSHELL STUDIO & SAVED COMMANDS =================
  function switchTab(tab) {
    state.activeTab = tab;
    qsa(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
    qsa(".tab-panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${tab}`));
    populateTargetSelects();
    if (tab === "powershell") renderSavedCommands();
    if (tab === "mcp") renderMcpInfo();
    if (tab === "logs") renderDiagCards();
    requestAnimationFrame(syncFloatingHeaderPadding);
  }

  function renderSavedCommands() {
    const box = $("ps-saved-list");
    if (!box) return;
    const cmds = savedCommands();
    if (!cmds.length) {
      box.innerHTML = `<div class="muted" style="padding:10px;text-align:center;">Список пуст. Нажмите «Новая» и сохраните команду.</div>`;
      return;
    }
    box.innerHTML = cmds.map((c, idx) => `
      <div class="ps-cmd-item${state.editingCmdName && state.editingCmdName.toLowerCase() === (c.name || "").toLowerCase() ? " active" : ""}" data-cmd-idx="${idx}">
        <div class="ps-cmd-title" title="${U.escapeHtml(c.name)}">${U.escapeHtml(c.name)}</div>
        <div class="ps-cmd-code" title="${U.escapeHtml(c.script)}">${U.escapeHtml(c.script)}</div>
        <div class="ps-cmd-actions">
          <button type="button" class="btn btn-icon sm btn-primary" data-cmd-run="${idx}" title="Выполнить на выбранном ПК">${U.icon("play", 13)}</button>
          <button type="button" class="btn btn-icon sm" data-cmd-edit="${idx}" title="Редактировать">${U.icon("edit", 13)}</button>
          <button type="button" class="btn btn-icon sm btn-danger" data-cmd-del="${idx}" title="Удалить команду">${U.icon("trash", 13)}</button>
        </div>
      </div>
    `).join("");

    qsa("[data-cmd-run]", box).forEach((b) => b.addEventListener("click", (e) => {
      e.stopPropagation();
      const cmd = cmds[Number(b.dataset.cmdRun)];
      if (!cmd) return;
      $("ps-cmd-name").value = cmd.name;
      $("ps-script").value = cmd.script;
      state.editingCmdName = cmd.name;
      executeQuickCommand(resolveSelectTargets("ps-target"), cmd, $("ps-target").options[$("ps-target").selectedIndex]?.textContent || "кабинет");
    }));
    qsa("[data-cmd-edit]", box).forEach((b) => b.addEventListener("click", (e) => {
      e.stopPropagation();
      const cmd = cmds[Number(b.dataset.cmdEdit)];
      if (!cmd) return;
      $("ps-cmd-name").value = cmd.name;
      $("ps-script").value = cmd.script;
      state.editingCmdName = cmd.name;
      renderSavedCommands();
      $("ps-cmd-name").focus();
    }));
    qsa("[data-cmd-del]", box).forEach((b) => b.addEventListener("click", async (e) => {
      e.stopPropagation();
      const cmd = cmds[Number(b.dataset.cmdDel)];
      if (!cmd) return;
      const ok = await U.confirmModal({
        title: "Удалить команду",
        message: `Удалить сохранённую команду «${cmd.name}»?`,
        confirmText: "Удалить",
        danger: true,
      });
      if (!ok) return;
      try {
        const res = await rpc("delete_command", { name: cmd.name });
        state.config = res.config_public;
        if (state.editingCmdName === cmd.name) state.editingCmdName = "";
        renderSavedCommands();
        U.toast("Команда удалена", cmd.name, "info");
      } catch (err) { U.toast("Ошибка", err.message, "error"); }
    }));
    qsa(".ps-cmd-item", box).forEach((el) => el.addEventListener("click", () => {
      const cmd = cmds[Number(el.dataset.cmdIdx)];
      if (!cmd) return;
      $("ps-cmd-name").value = cmd.name;
      $("ps-script").value = cmd.script;
      state.editingCmdName = cmd.name;
      renderSavedCommands();
    }));
    U.updateScrollFeather(box);
  }

  function renderPsResults(results) {
    const box = $("ps-results");
    if (!box) return;
    box.innerHTML = Object.entries(results).map(([cid, r]) => {
      const s = state.students.get(cid);
      const data = (r && r.data) || {};
      const ok = r && r.ok;
      const out = ((data.stdout || "") + (data.stderr ? `\n[STDERR]\n${data.stderr}` : "") + (!ok ? `\n${r.error || ""}` : "")).trim() || "(пустой вывод)";
      return `
        <div class="glass glass-card ps-res-card">
          <div class="row-between">
            <b>${U.escapeHtml(s ? s.label : cid)} <span class="muted mono">${U.escapeHtml(s ? s.ip : "")}</span></b>
            <span class="badge ${ok ? "badge-online" : "badge-ban"}">код ${data.returncode ?? (ok ? 0 : -1)}</span>
          </div>
          <pre class="ps-res-pre mono selectable">${U.escapeHtml(out)}</pre>
        </div>`;
    }).join("");
    U.attachScrollMasks(box);
  }

  async function saveCurrentCommand() {
    const name = $("ps-cmd-name").value.trim();
    const script = $("ps-script").value.trim();
    if (!name) return U.toast("Нет названия", "Введите название команды.", "warning");
    if (!script) return U.toast("Пусто", "Введите текст PowerShell-команды.", "warning");
    const btn = $("btn-ps-save"); btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("save_command", { name, script, prev_name: state.editingCmdName });
      state.config = res.config_public;
      state.editingCmdName = name;
      renderSavedCommands();
      U.toast("Сохранено", `Команда «${name}» добавлена в библиотеку.`, "success");
    } catch (e) { U.toast("Ошибка сохранения", e.message, "error"); }
    finally { btn.classList.remove("is-loading"); btn.disabled = false; }
  }

  function populateTargetSelects() {
    const online = Array.from(state.students.values()).filter((s) => s.online);
    const opts = `<option value="__ROOM__">Текущий кабинет (${scopedRoomLabel()})</option><option value="__ALL__">Все подключённые ПК (${online.length})</option>`
      + online.map((s) => `<option value="${U.escapeHtml(s.client_id)}">${U.escapeHtml(s.label)} (${U.escapeHtml(s.ip)})</option>`).join("");
    ["ps-target", "file-target"].forEach((id) => {
      const sel = $(id);
      if (!sel) return;
      const cur = sel.value;
      sel.innerHTML = opts;
      if (cur && qs(`option[value="${CSS.escape(cur)}"]`, sel)) sel.value = cur;
      U.syncSelect(sel);
    });
  }

  function resolveSelectTargets(selId) {
    const val = $(selId).value;
    if (val === "__ALL__") return Array.from(state.students.values()).filter((s) => s.online).map((s) => s.client_id);
    if (val === "__ROOM__") return roomTargetIds(true);
    return val ? [val] : [];
  }

  async function runPowerShell() {
    const script = $("ps-script").value.trim();
    const ids = resolveSelectTargets("ps-target");
    if (!script) return U.toast("Введите команду", "Поле PowerShell пусто.", "warning");
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    const btn = $("btn-ps-run"); btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("run_powershell", { client_ids: ids, script });
      renderPsResults(res.results || {});
      U.toast("Команда выполнена", `Ответили: ${Object.keys(res.results || {}).length} ПК`, "success");
    } catch (e) { U.toast("Ошибка PowerShell", e.message, "error"); }
    finally { btn.classList.remove("is-loading"); btn.disabled = false; }
  }

  function renderQueuedFiles() {
    const wrap = $("queued-files");
    wrap.innerHTML = state.queuedFiles.map((p, i) => {
      const name = p.split(/[\\/]/).pop();
      return `<span class="file-chip">${U.escapeHtml(name)} <button type="button" class="mini-icon-btn" data-rm-file="${i}">${U.icon("x", 12)}</button></span>`;
    }).join("");
    qsa("[data-rm-file]").forEach((b) => { b.onclick = () => { state.queuedFiles.splice(Number(b.dataset.rmFile), 1); renderQueuedFiles(); }; });
    $("btn-files-send").disabled = state.queuedFiles.length === 0;
  }

  function renderFileResults(results) {
    $("file-results").innerHTML = Object.entries(results).map(([cid, r]) => {
      const s = state.students.get(cid);
      const ok = r && r.ok;
      return `<div class="glass glass-card diag-card"><div class="row-between"><b>${U.escapeHtml(s ? s.label : cid)}</b><span class="badge ${ok ? "badge-online" : "badge-ban"}">${ok ? "Доставлено" : "Ошибка"}</span></div><div class="muted">${U.escapeHtml(ok ? (r.path || "OK") : (r.error || "Не удалось"))}</div></div>`;
    }).join("");
  }

  function renderMcpTools() {
    $("mcp-tools-list").innerHTML = MCP_TOOLS.map(([n, d]) => `<div class="mcp-tool-item"><div class="mcp-tool-name">${U.escapeHtml(n)}</div><div class="mcp-tool-desc">${U.escapeHtml(d)}</div></div>`).join("");
  }

  function renderMcpInfo() {
    const enabled = !!(state.config && state.config.mcp_enabled && state.mcpPort);
    const badge = $("mcp-status-badge");
    badge.className = `badge ${enabled ? "badge-online" : "badge-offline"}`;
    badge.textContent = enabled ? `Активен :${state.mcpPort}` : "Отключён";
    const tBtn = $("btn-mcp-toggle");
    if (tBtn) {
      tBtn.textContent = enabled ? "Выключить" : "Включить";
      tBtn.classList.toggle("btn-danger", enabled);
      tBtn.classList.toggle("btn-primary", !enabled);
    }
    $("nav-mcp-dot").classList.toggle("online", enabled);
    const url = `http://127.0.0.1:${state.mcpPort || (state.config && state.config.mcp_port) || 45460}/mcp`;
    const tok = (state.config && state.config.mcp_token) || "";
    $("mcp-url").value = url;
    $("mcp-token").value = tok;
    $("mcp-token").type = state.mcpTokenVisible ? "text" : "password";
    $("mcp-json").textContent = JSON.stringify({ mcpServers: { "classroom-manager": { url, headers: { Authorization: `Bearer ${tok}` } } } }, null, 2);
  }

  function renderMcpLog() {
    $("mcp-activity-log").textContent = state.mcpLogs.length ? state.mcpLogs.join("\n") : "Пока нет обращений от ИИ-ассистентов.";
  }

  function appendLog(line) {
    state.logs.unshift(line);
    if (state.logs.length > 400) state.logs.pop();
    renderServerLog();
  }

  function renderServerLog() {
    const flt = ($("log-filter").value || "").trim().toLowerCase();
    const lines = flt ? state.logs.filter((l) => l.toLowerCase().includes(flt)) : state.logs;
    $("server-log-box").textContent = lines.length ? lines.join("\n") : "События появятся здесь.";
  }

  function renderDiagCards() {
    $("diag-cards").innerHTML = `
      <div class="glass glass-card diag-card"><span class="section-label">Версия</span><span class="diag-val">v${U.escapeHtml(state.version)} (Rust)</span></div>
      <div class="glass glass-card diag-card"><span class="section-label">Локальный IP</span><span class="diag-val">${U.escapeHtml(state.localIps.join(", ") || "нет")}</span></div>
      <div class="glass glass-card diag-card"><span class="section-label">TLS / UDP порты</span><span class="diag-val">TCP ${state.boundPort} / UDP ${(state.config && state.config.discovery_port) || 45454}</span></div>
      <div class="glass glass-card diag-card"><span class="section-label">Отпечаток TLS (SHA-256)</span><span class="diag-val" style="font-size:11px;">${U.escapeHtml((state.certFp || "нет").slice(0, 32))}...</span></div>
    `;
  }

  // ================= EVENT BINDINGS =================
  qsa(".nav-item").forEach((b) => b.addEventListener("click", () => switchTab(b.dataset.tab)));
  $("btn-sidebar-collapse").addEventListener("click", () => applySidebarState(state.sidebarWidth, !state.sidebarCollapsed, true));
  $("btn-sidebar-edge-toggle").addEventListener("click", () => applySidebarState(state.sidebarWidth, !state.sidebarCollapsed, true));
  $("brand-orb-btn").addEventListener("click", () => {
    if (state.sidebarCollapsed) applySidebarState(state.sidebarWidth, false, true);
  });
  $("btn-rooms-flyout").addEventListener("click", (e) => {
    e.stopPropagation();
    toggleRoomsFlyout(e.currentTarget);
  });
  document.addEventListener("click", (e) => {
    const fly = $("rooms-flyout");
    if (fly && !fly.contains(e.target) && e.target !== $("btn-rooms-flyout") && !$("btn-rooms-flyout").contains(e.target)) {
      fly.remove();
    }
  });
  $("btn-add-room").addEventListener("click", openAddRoomModal);
  $("btn-demo-config").addEventListener("click", openDemoModal);
  $("btn-demo-toggle").addEventListener("click", async () => {
    if (state.demoActive) {
      await rpc("stop_demo"); state.demoActive = false; state.demoTargets = null; renderDemoBtn();
      U.toast("Демонстрация остановлена", "", "info");
    } else openDemoModal();
  });
  $("btn-saved-cmds-menu").addEventListener("click", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    const cmds = savedCommands();
    const items = cmds.length
      ? [{ heading: `Запуск для: ${scopedRoomLabel()}` }, ...cmds.map((c) => ({
          label: c.name,
          icon: "zap",
          onClick: () => executeQuickCommand(roomTargetIds(true), c, scopedRoomLabel()),
        })), { sep: true }, { label: "Открыть библиотеку команд", icon: "terminal", onClick: () => switchTab("powershell") }]
      : [{ label: "Добавить первую команду", icon: "plus", onClick: () => switchTab("powershell") }];
    showCtxMenu(r.right + 8, Math.max(12, r.top - 40), items);
  });
  $("btn-quick-send-file").addEventListener("click", () => quickPickAndSend(roomTargetIds(true)));
  $("btn-quick-msg").addEventListener("click", () => promptSendMessage(roomTargetIds(true), scopedRoomLabel()));
  $("btn-lock-all").addEventListener("click", () => toggleLock(roomTargetIds(true), true));
  $("btn-unlock-all").addEventListener("click", () => toggleLock(roomTargetIds(true), false));
  $("btn-protect-menu").addEventListener("click", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    showCtxMenu(r.left, r.top - 90, [
      { label: "Запретить Параметры и Диспетчер", icon: "shield", onClick: () => setRestrictions(roomTargetIds(true), true) },
      { label: "Разрешить всё обратно", icon: "unlock", onClick: () => setRestrictions(roomTargetIds(true), false) },
    ]);
  });
  $("btn-power-menu").addEventListener("click", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    const ids = roomTargetIds(true);
    const scope = scopedRoomLabel();
    showCtxMenu(r.left, r.top - 100, [
      { label: `Перезагрузить (${scope}: ${ids.length})`, icon: "refresh", danger: true, onClick: () => confirmAndPower(ids, "reboot", scope) },
      { label: `Выключить (${scope}: ${ids.length})`, icon: "power", danger: true, onClick: () => confirmAndPower(ids, "shutdown", scope) },
    ]);
  });

  $("btn-psk-eye").addEventListener("click", () => { state.pskVisible = !state.pskVisible; renderConnPod(); });
  $("btn-psk-copy").addEventListener("click", () => U.copyText(activeRoomObj().secret || "", "Ключ класса"));
  $("btn-open-settings").addEventListener("click", openSettingsModal);
  $("btn-theme-toggle").addEventListener("click", () => setTheme(document.documentElement.getAttribute("data-theme") === "light" ? "dark" : "light", true));
  $("btn-logout").addEventListener("click", async () => { await rpc("logout").catch(() => {}); $("login-password").value = ""; showAuth("login"); });

  $("grid-search").addEventListener("input", () => renderGrid(true));
  $("grid-sort").addEventListener("change", (e) => {
    if (state.config) state.config.sort_mode = e.target.value;
    renderGrid(true);
    rpc("save_settings", { patch: { sort_mode: e.target.value } }).catch(() => {});
  });
  $("grid-scale").addEventListener("pointerdown", () => $("grid-scale").closest(".size-control").classList.add("is-dragging"));
  $("grid-scale").addEventListener("pointerup", () => $("grid-scale").closest(".size-control").classList.remove("is-dragging"));
  $("grid-scale").addEventListener("input", (e) => {
    queueGridScale(Number(e.target.value));
  });
  $("btn-check-updates").addEventListener("click", openUpdatesModal);
  $("update-pill").addEventListener("click", openUpdatesModal);
  $("btn-refresh-grid").addEventListener("click", async () => {
    const d = await rpc("get_bootstrap").catch(() => null);
    if (d && d.students) {
      const nextIds = new Set(d.students.map((s) => s.client_id));
      Array.from(state.students.keys()).forEach((id) => { if (!nextIds.has(id)) state.students.delete(id); });
      d.students.forEach((s) => state.students.set(s.client_id, s));
      renderRooms();
      renderGrid(true);
      updateCounts();
      populateTargetSelects();
      U.toast("Обновлено", `ПК в списке: ${d.students.length}`, "info", 1800);
    }
  });

  $("btn-ps-run").addEventListener("click", runPowerShell);
  $("btn-ps-save").addEventListener("click", saveCurrentCommand);
  $("btn-ps-new").addEventListener("click", () => {
    state.editingCmdName = "";
    $("ps-cmd-name").value = "";
    $("ps-script").value = "";
    renderSavedCommands();
    $("ps-cmd-name").focus();
  });
  $("btn-ps-presets-menu").addEventListener("click", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    showCtxMenu(r.left, r.bottom + 6, STARTER_TEMPLATES.map((t) => ({
      label: t.name,
      icon: "terminal",
      onClick: () => {
        state.editingCmdName = "";
        $("ps-cmd-name").value = t.name;
        $("ps-script").value = t.script;
        renderSavedCommands();
      },
    })));
  });
  $("ps-script").addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); runPowerShell(); } });
  $("btn-ps-clear").addEventListener("click", () => { $("ps-results").innerHTML = ""; });

  $("btn-files-pick").addEventListener("click", async () => {
    try {
      const r = await rpc("pick_files");
      if (r.paths && r.paths.length) { state.queuedFiles = Array.from(new Set([...state.queuedFiles, ...r.paths])); renderQueuedFiles(); }
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  });
  $("file-dest-preset").addEventListener("change", (e) => { $("file-dest-custom").classList.toggle("hidden", e.target.value !== "custom"); });
  $("btn-files-send").addEventListener("click", async () => {
    const ids = resolveSelectTargets("file-target");
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    const preset = $("file-dest-preset").value;
    const dest_dir = preset === "custom" ? ($("file-dest-custom").value.trim() || "@desktop") : preset;
    const btn = $("btn-files-send"); btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("send_files", { paths: state.queuedFiles, client_ids: ids, dest_dir, overwrite: $("file-overwrite").checked, open_after: $("file-open-after").checked });
      renderFileResults(res.results || {});
      U.toast("Доставка завершена", `Отправлено файлов: ${state.queuedFiles.length} на ${ids.length} ПК`, "success");
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
    finally { btn.classList.remove("is-loading"); btn.disabled = state.queuedFiles.length === 0; }
  });

  $("btn-mcp-copy-url").addEventListener("click", () => U.copyText($("mcp-url").value, "MCP URL"));
  $("btn-mcp-eye").addEventListener("click", () => { state.mcpTokenVisible = !state.mcpTokenVisible; renderMcpInfo(); });
  $("btn-mcp-copy-token").addEventListener("click", () => U.copyText($("mcp-token").value, "Bearer Token"));
  $("btn-mcp-copy-json").addEventListener("click", () => U.copyText($("mcp-json").textContent, "JSON-конфиг MCP"));
  $("btn-mcp-toggle").addEventListener("click", async () => {
    const enable = !(state.config && state.config.mcp_enabled && state.mcpPort);
    try {
      const r = await rpc("set_mcp_enabled", { enabled: enable });
      state.config = r.config_public;
      state.mcpPort = r.mcp_port || 0;
      renderMcpInfo();
      U.toast("MCP-сервер", enable ? `Запущен на порту ${state.mcpPort}` : "Остановлен", enable ? "success" : "info");
    } catch (e) { U.toast("Ошибка MCP", e.message, "error"); }
  });
  $("btn-mcp-regen").addEventListener("click", async () => {
    try { const r = await rpc("regenerate_mcp_token"); state.config = r.config_public; renderMcpInfo(); U.toast("Токен обновлён", "Переподключите ИИ-клиент.", "success"); } catch (e) { U.toast("Ошибка", e.message, "error"); }
  });
  $("btn-mcp-clear-log").addEventListener("click", () => { state.mcpLogs = []; renderMcpLog(); });

  $("log-filter").addEventListener("input", renderServerLog);
  $("btn-log-copy").addEventListener("click", () => U.copyText(state.logs.join("\n"), "Журнал"));
  $("btn-log-clear").addEventListener("click", () => { state.logs = []; renderServerLog(); });

  bindHudEvents();

  // ================= RICH PREVIEW MODE =================
  function paintDesktopThumb(canvas, kind, label) {
    const ctx = canvas.getContext("2d");
    const w = canvas.width, h = canvas.height;
    if (kind === "sunset") {
      const g = ctx.createLinearGradient(0, 0, w, h);
      g.addColorStop(0, "#10205C"); g.addColorStop(0.55, "#8E2DE2"); g.addColorStop(1, "#FF4E9B");
      ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
      const glow = ctx.createRadialGradient(w * 0.72, h * 0.34, 8, w * 0.72, h * 0.34, 140);
      glow.addColorStop(0, "rgba(255,235,255,0.95)"); glow.addColorStop(1, "transparent");
      ctx.fillStyle = glow; ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = "rgba(9,11,26,0.9)";
      ctx.beginPath(); ctx.moveTo(0, h); ctx.quadraticCurveTo(w * 0.45, h * 0.62, w, h * 0.85); ctx.lineTo(w, h); ctx.fill();
      ctx.fillStyle = "rgba(255,255,255,0.85)"; ctx.font = "italic 700 28px Segoe UI"; ctx.textAlign = "center";
      ctx.fillText("Юность", w * 0.52, h * 0.81);
    } else if (kind === "blender") {
      ctx.fillStyle = "#26282E"; ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = "#1D1E22"; ctx.fillRect(0, 0, w, 24); ctx.fillRect(w - 92, 24, 92, h - 24);
      ctx.strokeStyle = "rgba(255,255,255,0.06)";
      for (let x = 20; x < w - 92; x += 28) { ctx.beginPath(); ctx.moveTo(x, 24); ctx.lineTo(x, h); ctx.stroke(); }
      for (let y = 24; y < h; y += 28) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w - 92, y); ctx.stroke(); }
      ctx.fillStyle = "#7D8591"; ctx.beginPath(); ctx.moveTo(w * 0.4, h * 0.25); ctx.lineTo(w * 0.46, h * 0.40); ctx.lineTo(w * 0.46, h * 0.68); ctx.lineTo(w * 0.34, h * 0.68); ctx.lineTo(w * 0.34, h * 0.40); ctx.closePath(); ctx.fill();
      ctx.strokeStyle = "#FF8C3B"; ctx.lineWidth = 2; ctx.stroke();
      ctx.fillStyle = "#E06D2F"; ctx.fillRect(w * 0.32, h * 0.68, w * 0.16, h * 0.10);
      ctx.fillStyle = "rgba(255,255,255,0.12)"; ctx.fillRect(w - 82, 42, 72, 12); ctx.fillRect(w - 82, 62, 58, 8); ctx.fillRect(w - 82, 82, 68, 8);
    } else if (kind === "vscode") {
      ctx.fillStyle = "#0F1420"; ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = "#161D2E"; ctx.fillRect(0, 0, 96, h); ctx.fillRect(0, 0, w, 24);
      const colors = ["#5AC8FA", "#FF79C6", "#50FA7B", "#F1FA8C", "#BD93F9"];
      for (let i = 0; i < 11; i++) {
        ctx.fillStyle = colors[i % colors.length]; ctx.globalAlpha = 0.78;
        ctx.fillRect(114 + (i % 3) * 18, 42 + i * 17, 65 + ((i * 53) % 150), 8);
      }
      ctx.globalAlpha = 1;
    } else {
      const g = ctx.createLinearGradient(0, 0, w, h);
      g.addColorStop(0, "#0A3A6E"); g.addColorStop(1, "#12B0A2");
      ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = "rgba(255,255,255,0.14)"; ctx.beginPath(); ctx.roundRect(42, 32, w - 84, h - 78, 12); ctx.fill();
      ctx.fillStyle = "#fff"; ctx.font = "700 18px Segoe UI"; ctx.textAlign = "left";
      ctx.fillText(label || "Unity Editor", 62, 68);
    }
    ctx.fillStyle = "rgba(12,16,28,0.82)"; ctx.fillRect(0, h - 22, w, 22);
    for (let i = 0; i < 5; i++) {
      ctx.fillStyle = ["#38BDF8", "#60A5FA", "#F472B6", "#34D399", "#FBBF24"][i];
      ctx.fillRect(w / 2 - 42 + i * 18, h - 16, 10, 10);
    }
  }

  function paintAllPreviewCanvases() {
    const kinds = { "pc-1": "blender", "pc-2": "sunset", "pc-3": "vscode", "pc-4": "blender", "pc-5": "sunset", "pc-6": "unity", "pc-7": "vscode", "pc-8": "sunset" };
    state.students.forEach((s) => {
      if (!s.online) return;
      const wrap = cardThumbWrap(s.client_id);
      const cv = wrap ? (qs("canvas.pc-thumb.is-front", wrap) || qs("canvas", wrap)) : document.querySelector(`canvas[data-cid="${CSS.escape(s.client_id)}"]`);
      if (cv) {
        paintDesktopThumb(cv, kinds[s.client_id] || "sunset", s.active_window);
        cv.dataset.painted = "1";
        cv.classList.add("is-front");
      }
    });
  }

  function paintPreviewHudFrame() {
    const hv = $("hud-video");
    hv.width = 1280; hv.height = 720;
    paintDesktopThumb(hv, "sunset", "Blender 5.0");
    state.hud.resW = 1920; state.hud.resH = 1080; state.hud.fpsVal = 60;
    updateHudHeader();
    const now = performance.now() / 1000;
    const pts = [];
    for (let i = 0; i <= 40; i++) {
      const t = i / 40;
      pts.push({ x: 0.22 + t * 0.28, y: 0.56 - Math.sin(t * Math.PI * 1.4) * 0.14, t: now - (1 - t) * 1.1 });
    }
    state.hud.strokes = [
      { tool: "freehand", color: "#FF2E93", width: 6, fade: 99, pts, active: false },
      { tool: "arrow", color: "#5AC8FA", width: 5, fade: 99, start: { x: 0.62, y: 0.30 }, end: { x: 0.52, y: 0.48 }, doneAt: now },
    ];
  }

  function paintPreviewPointerOverlay(ctx, w, h) {
    const px = w * 0.51, py = h * 0.49;
    ctx.save();
    ctx.fillStyle = "#FF2E93"; ctx.strokeStyle = "#FFFFFF"; ctx.lineWidth = 2.5;
    ctx.beginPath(); ctx.moveTo(px, py); ctx.lineTo(px, py + 30); ctx.lineTo(px + 9, py + 23); ctx.lineTo(px + 22, py + 23);
    ctx.closePath(); ctx.fill(); ctx.stroke();
    ctx.fillStyle = "rgba(18,12,26,0.88)"; ctx.strokeStyle = "#FF2E93"; ctx.lineWidth = 1.6;
    ctx.beginPath(); ctx.roundRect(px + 6, py + 34, 78, 24, 12); ctx.fill(); ctx.stroke();
    ctx.fillStyle = "#FF6AB5"; ctx.font = "700 12px Segoe UI"; ctx.textAlign = "center";
    ctx.fillText("Препод", px + 45, py + 50);
    ctx.restore();
  }

  function handlePreviewRpc(method) {
    if (method === "check_updates") return Promise.resolve({ ok: true, has_update: false, release: { tag_name: "v4.0.3", teacher_url: "https://example.com", student_url: "https://example.com" } });
    if (method === "list_teacher_monitors") return Promise.resolve({ ok: true, monitors: [{ index: 1, width: 2560, height: 1440 }] });
    if (method === "cycle_monitor") return Promise.resolve({ ok: true, active_monitor: 2 });
    return Promise.resolve({ ok: true, config_public: state.config, mcp_port: 45460, results: {} });
  }

  function initPreviewScene(scene) {
    state.version = "4.0.3";
    state.localIps = ["192.168.0.10"];
    state.boundPort = 45455;
    state.mcpPort = 45460;
    state.certFp = "A8F3:92C1:44DE:0B71:8829:F1C2:334D:91E4";
    state.config = {
      classroom_id: "VR",
      class_secret: "CR9X-K4M2-7QPL",
      classrooms: [
        { id: "VR", name: "VR", secret: "CR9X-K4M2-7QPL" },
        { id: "DS", name: "DS", secret: "3D88-PL21-WQ9Z" },
      ],
      sort_mode: "natural",
      card_scale: 35,
      sidebar_width: 276,
      sidebar_collapsed: scene === "dashboard_collapsed",
      theme: scene === "dashboard_light" ? "light" : "dark",
      mcp_enabled: true,
      mcp_port: 45460,
      mcp_token: "cm_demo_preview_token",
      pointer_color: "#FF2E93",
      pointer_label: "Препод",
      draw_color: "#FF2E93",
      draw_fade_seconds: 2.0,
      draw_width: 5,
      lock_title: "САМЫЙ УМНЫЙ ЧИ ШО!?",
      lock_message: "причина бана: помидор, ждите преподавателя",
      lock_color: "#FF453A",
      live_fps: 60,
      live_width: 1920,
      live_quality: 86,
      demo_fps: 30,
      demo_width: 1920,
      demo_quality: 88,
      power_countdown_seconds: 20,
      tcp_port: 45455,
      discovery_port: 45454,
      remember_login: true,
      auto_update_check: true,
      saved_commands: [
        { name: "ВЫКЛ", script: "Stop-Computer -Force" },
        { name: "ВКЛ", script: "Write-Output 'Включение'" },
        { name: "Все браузеры офф", script: "Stop-Process -Name browser,chrome,msedge -Force -ErrorAction SilentlyContinue" },
        { name: "яндекс офф", script: "Stop-Process -Name browser -Force -ErrorAction SilentlyContinue" },
        { name: "ВКЛ РОСКОМНАДЗОР", script: "Write-Output 'Фильтр включён'" },
        { name: "ВЫКЛ РОСКОМНАДЗОР", script: "Write-Output 'Фильтр выключен'" },
      ],
    };
    const demoStudents = [
      { client_id: "pc-1", hostname: "PC1", display_name: "VR1", label: "VR1", username: "VR.AR", ip: "192.168.0.5", classroom_id: "VR", app_version: "4.0.3", online: true, locked: false, active_window: "заготовка.blend (Blender 5.0)", last_ping_ms: 1.4, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }, { index: 2, width: 1920, height: 1080 }] },
      { client_id: "pc-2", hostname: "PC2", display_name: "VR2", label: "VR2", username: "VR.AR", ip: "192.168.0.27", classroom_id: "VR", app_version: "4.0.3", online: true, locked: false, active_window: "Рабочий стол", last_ping_ms: 2.1, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-3", hostname: "PC3", display_name: "VR3", label: "VR3", username: "VR.AR", ip: "192.168.0.61", classroom_id: "VR", app_version: "4.0.3", online: true, locked: false, active_window: "main.rs (Visual Studio Code)", last_ping_ms: 1.8, active_monitor: 2, monitors: [{ index: 1, width: 1920, height: 1080 }, { index: 2, width: 1920, height: 1080 }] },
      { client_id: "pc-4", hostname: "PC4", display_name: "VR4", label: "VR4", username: "VR.AR", ip: "192.168.0.29", classroom_id: "VR", app_version: "4.0.3", online: true, locked: false, active_window: "ракета_12_группа.blend", last_ping_ms: 1.2, active_monitor: 1, monitors: [{ index: 1, width: 2560, height: 1440 }] },
      { client_id: "pc-5", hostname: "PC5", display_name: "VR5", label: "VR5", username: "VR.AR", ip: "192.168.0.46", classroom_id: "VR", app_version: "4.0.3", online: true, locked: true, active_window: "Roblox Player", last_ping_ms: 2.5, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-6", hostname: "PC6", display_name: "VR6", label: "VR6", username: "VR.AR", ip: "192.168.0.49", classroom_id: "VR", app_version: "4.0.3", online: true, locked: false, active_window: "Unity 6 (VRScene.unity)", last_ping_ms: 1.7, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-7", hostname: "PC7", display_name: "VR7", label: "VR7", username: "VR.AR", ip: "192.168.0.52", classroom_id: "VR", app_version: "3.5.5", online: true, locked: false, active_window: "index.html (VS Code)", last_ping_ms: 3.0, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-8", hostname: "PC8", display_name: "VR8", label: "VR8", username: "VR.AR", ip: "192.168.0.58", classroom_id: "VR", app_version: "4.0.3", online: false, locked: false, active_window: "Нет подключения", last_ping_ms: null, active_monitor: 1, monitors: [] },
    ];
    demoStudents.forEach((s) => state.students.set(s.client_id, s));
    state.activeRoomFilter = "VR";
    setTheme(state.config.theme, false);
    applySidebarState(state.config.sidebar_width, state.config.sidebar_collapsed, false);
    $("update-pill").classList.remove("hidden");
    $("update-pill-text").textContent = "1 агент";
    enterApp();
    if (scene === "remote_hud") {
      openRemoteHud("pc-2");
      setHudMode("pointer");
      state.hud.drawOn = true;
      $("hud-draw-bar").classList.remove("hidden");
      $("hud-draw-toggle").classList.add("btn-primary");
      updateHudModeButtons();
    } else if (scene === "settings_ban") {
      openSettingsModal();
    } else if (scene === "powershell") {
      switchTab("powershell");
      $("ps-cmd-name").value = "ВКЛ РОСКОМНАДЗОР";
      $("ps-script").value = "Write-Output 'Фильтр включён'";
    } else if (scene === "dashboard_dark") {
      U.toast("Обновлено", "ПК в списке: 8", "info", 60000);
    }
  }

  bootstrap();
})();
