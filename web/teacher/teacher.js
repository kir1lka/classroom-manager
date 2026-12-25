/* Classroom Manager v4.0 — Teacher Liquid Glass SPA
 * Zero external CDNs · Binary WebSocket 60 FPS · FLIP choreography · Full remote HUD + comet tail draw
 */
(function () {
  "use strict";

  const U = window.CMUI;
  const SWATCHES = ["#FF2E93", "#0A84FF", "#30D158", "#FF9F0A", "#BF5AF2", "#FF453A"];
  const SCALE_MAP = ["size-s", "size-m", "size-l", "size-xl"];
  const SCALE_LABELS = ["S", "M", "L", "XL"];
  const PS_PRESETS = [
    { label: "Закрыть браузеры", code: "Stop-Process -Name chrome,msedge,browser -Force -ErrorAction SilentlyContinue; 'Браузеры закрыты'" },
    { label: "Топ процессов", code: "Get-Process | Sort-Object CPU -Descending | Select-Object -First 10 Name, CPU, @{N='RAM_MB';E={[math]::Round($_.WS/1MB,1)}} | Format-Table -AutoSize" },
    { label: "Диски", code: "Get-PSDrive -PSProvider FileSystem | Select-Object Name, @{N='Free_GB';E={[math]::Round($_.Free/1GB,1)}}, @{N='Used_GB';E={[math]::Round($_.Used/1GB,1)}}" },
    { label: "IP-адреса", code: "Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.InterfaceAlias -notlike '*Loopback*' } | Select-Object InterfaceAlias, IPAddress" },
    { label: "Очистить Temp", code: "Remove-Item -Path \"$env:TEMP\\*\" -Recurse -Force -ErrorAction SilentlyContinue; 'Temp очищен'" },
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
    ["write_remote_file", "Создать файл из текста/base64 и отправить ученикам."],
    ["browse_local_files", "Просмотр локальных папок учителя (@desktop/@downloads)."],
  ];

  // Layout-independent KeyboardEvent.code -> [Win32 VK, ScanCode, Extended]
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
  for (let i = 0; i < 26; i++) {
    const ch = String.fromCharCode(65 + i);
    CODE_TO_WIN32["Key" + ch] = [65 + i, 0, false];
  }
  for (let i = 0; i < 10; i++) {
    CODE_TO_WIN32["Digit" + i] = [48 + i, 0, false];
  }
  for (let i = 1; i <= 12; i++) {
    CODE_TO_WIN32["F" + i] = [0x70 + i - 1, 0, false];
  }

  const params = new URLSearchParams(location.search);
  const PREVIEW_SCENE = params.get("preview") || "";
  const SESSION_TOKEN = params.get("token") || window.__CM_TOKEN__ || "";

  const state = {
    version: "4.0.0",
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
    logs: [],
    mcpLogs: [],
    queuedFiles: [],
    latestRelease: null,
    ws: null,
    dragCid: null,
    hud: {
      open: false,
      cid: null,
      mode: "view", // view | control | takeover | pointer
      drawOn: false,
      drawTool: "freehand",
      drawColor: "#FF2E93",
      drawWidth: 5,
      drawFade: 2.0,
      sysKey: false,
      monitor: 1,
      qualityFps: 60,
      frames: 0,
      fpsTick: performance.now(),
      fpsVal: 0,
      resW: 0,
      resH: 0,
      drawingShape: null,
      lastPointerSend: 0,
      lastMoveSend: 0,
      strokes: [], // { tool, color, width, fade, pts:[{x,y,t}], start, end, doneAt }
      rafId: 0,
    },
  };

  // ================= HELPERS =================
  const $ = (id) => document.getElementById(id);
  const qs = (sel, root = document) => root.querySelector(sel);
  const qsa = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  function hydrateIcons() {
    qsa("[data-icon]").forEach((el) => {
      el.innerHTML = U.icon(el.dataset.icon, el.closest(".empty-icon") ? 28 : el.closest(".dropzone-ic") ? 24 : 16);
    });
    const setBtnIc = (id, name, size = 15) => { const el = $(id); if (el) el.innerHTML = U.icon(name, size); };
    setBtnIc("btn-add-room", "plus", 14);
    setBtnIc("btn-psk-eye", state.pskVisible ? "eyeOff" : "eye", 13);
    setBtnIc("btn-psk-copy", "copy", 13);
    setBtnIc("btn-logout", "power", 15);
    setBtnIc("btn-mcp-eye", state.mcpTokenVisible ? "eyeOff" : "eye", 15);
    setBtnIc("hud-power-btn", "power", 15);
    setBtnIc("hud-fs-btn", document.fullscreenElement ? "minimize" : "maximize", 15);
    setBtnIc("hud-close-btn", "x", 16);
    qsa("[data-toggle-pw]").forEach((b) => { b.innerHTML = U.icon("eye", 15); });
    const gen = $("btn-gen-psk");
    if (gen) gen.innerHTML = U.icon("refresh", 14);
    updateThemeIcon();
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
      if (sortMode === "ip") {
        return U.naturalCompare(a.ip, b.ip) || U.naturalCompare(a.label, b.label);
      }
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
    if (state.activeRoomFilter === "__ALL_ROOMS__") return "ВСЕ КАБИНЕТЫ";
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
    if (PREVIEW_SCENE) {
      return handlePreviewRpc(method, payload);
    }
    const resp = await fetch("/api/rpc", {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-CM-Token": SESSION_TOKEN },
      body: JSON.stringify({ method, ...payload }),
    });
    const data = await resp.json().catch(() => ({ ok: false, error: "Ошибка ответа сервера" }));
    if (!resp.ok || data.ok === false) {
      throw new Error(data.error || `HTTP ${resp.status}`);
    }
    return data;
  }

  function wsSend(obj) {
    if (PREVIEW_SCENE) return;
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      state.ws.send(JSON.stringify(obj));
    }
  }

  // ================= WEBSOCKET BINARY STREAM =================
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
      // Binary frame: [0x01][cid_len][cid_utf8][jpeg]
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
      renderAll();
    } else if (ev.type === "client_updated") {
      state.students.set(ev.student.client_id, ev.student);
      renderCardInPlace(ev.student);
      updateCounts();
      if (state.hud.open && state.hud.cid === ev.student.client_id) updateHudHeader();
    } else if (ev.type === "client_disconnected") {
      const prev = state.students.get(ev.client_id);
      if (prev) {
        state.students.set(ev.client_id, { ...prev, online: false, locked: false, active_window: "Нет подключения", last_ping_ms: null });
        U.toast("ПК отключился", prev.label, "warning", 2600);
      }
      if (state.hud.open && state.hud.cid === ev.client_id) {
        updateHudHeader();
        safeReleaseHudControls(true);
      }
      renderAll();
    } else if (ev.type === "log") {
      appendLog(ev.line);
    } else if (ev.type === "mcp_activity") {
      state.mcpLogs.unshift(ev.line);
      if (state.mcpLogs.length > 250) state.mcpLogs.pop();
      renderMcpLog();
    } else if (ev.type === "files_dropped") {
      if (Array.isArray(ev.paths) && ev.paths.length) {
        handleNativeDroppedFiles(ev.paths);
      }
    } else if (ev.type === "window_focus" && !ev.focused) {
      safeReleaseHudControls(false);
    }
  }

  const decodingMap = new Set();
  function renderFrameForClient(cid, jpegBytes) {
    if (decodingMap.has(cid)) return;
    decodingMap.add(cid);
    const blob = new Blob([jpegBytes], { type: "image/jpeg" });
    createImageBitmap(blob).then((bmp) => {
      try {
        const cardCanvas = document.querySelector(`canvas[data-cid="${CSS.escape(cid)}"]`);
        if (cardCanvas) {
          const ctx = cardCanvas.getContext("2d");
          if (cardCanvas.width !== 480 || cardCanvas.height !== 270) {
            cardCanvas.width = 480; cardCanvas.height = 270;
          }
          ctx.drawImage(bmp, 0, 0, cardCanvas.width, cardCanvas.height);
        }
        if (state.hud.open && state.hud.cid === cid) {
          const hv = $("hud-video");
          if (hv.width !== bmp.width || hv.height !== bmp.height) {
            hv.width = bmp.width; hv.height = bmp.height;
            syncHudOverlaySize();
          }
          hv.getContext("2d").drawImage(bmp, 0, 0);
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
      } finally {
        bmp.close();
        decodingMap.delete(cid);
      }
    }).catch(() => decodingMap.delete(cid));
  }

  // ================= AUTH / BOOTSTRAP =================
  async function bootstrap() {
    hydrateIcons();
    renderPsPresets();
    renderMcpTools();
    renderDrawSwatches();

    if (PREVIEW_SCENE) {
      initPreviewScene(PREVIEW_SCENE);
      return;
    }

    try {
      const data = await rpc("get_bootstrap");
      state.version = data.version || "4.0.0";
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

      const scaleIdx = Math.max(0, Math.min(3, Number(state.config.card_scale ?? 1)));
      $("grid-scale").value = String(scaleIdx);
      $("grid-scale-label").textContent = SCALE_LABELS[scaleIdx];
      $("student-grid").className = `student-grid ${SCALE_MAP[scaleIdx]}`;
      $("grid-sort").value = state.config.sort_mode || "natural";

      if (!data.initialized) {
        $("setup-psk").value = genSecret();
        showAuth("setup");
      } else if (data.remember_login) {
        enterApp();
      } else {
        showAuth("login");
      }
      connectWs();
      if (state.config.auto_update_check) {
        checkUpdatesSilent();
      }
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
    $("auth-subtitle").textContent = `Classroom Manager v${state.version} · Liquid Glass Edition`;
    setTimeout(() => {
      const target = kind === "setup" ? $("setup-password") : $("login-password");
      if (target) target.focus();
    }, 80);
  }

  function enterApp() {
    $("auth-gate").classList.add("hidden");
    $("app-shell").classList.remove("hidden");
    renderAll();
  }

  // CapsLock & password eye handlers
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

    const btn = $("setup-submit");
    btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("setup_init", {
        password: pw,
        classroom_id: room,
        class_secret: psk,
        remember_login: $("setup-remember").checked,
      });
      state.config = res.config_public;
      state.activeRoomFilter = room;
      enterApp();
      U.toast("Кабинет создан", `Готов к приёму ПК: ${room}`, "success");
    } catch (err) {
      showFormErr(errEl, err.message);
    } finally {
      btn.classList.remove("is-loading"); btn.disabled = false;
    }
  });

  $("login-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const errEl = $("login-error");
    errEl.classList.add("hidden");
    const btn = $("login-submit");
    btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("login", {
        password: $("login-password").value,
        remember_login: $("login-remember").checked,
      });
      if (res.config_public) state.config = res.config_public;
      enterApp();
    } catch (err) {
      showFormErr(errEl, err.message || "Неверный пароль");
      const card = qs(".auth-card");
      card.classList.remove("shake"); void card.offsetWidth; card.classList.add("shake");
    } finally {
      btn.classList.remove("is-loading"); btn.disabled = false;
    }
  });

  function showFormErr(el, msg) {
    el.textContent = msg;
    el.classList.remove("hidden");
  }

  // ================= RENDERING =================
  function renderAll() {
    renderRooms();
    renderConnPod();
    renderGrid(true);
    updateCounts();
    populateTargetSelects();
    renderDiagCards();
    renderMcpInfo();
    renderDemoBtn();
  }

  function renderRooms() {
    const wrap = $("room-pills");
    const rooms = roomList();
    const allStudents = Array.from(state.students.values());
    const allOnline = allStudents.filter((s) => s.online).length;

    const pillHtml = (id, label, online, total, active, canDel) => `
      <div class="room-pill${active ? " active" : ""}" data-room="${U.escapeHtml(id)}" role="button" tabindex="0">
        <span class="room-pill-name">${U.escapeHtml(label)}</span>
        <span class="room-pill-count">${online}/${total}</span>
        ${canDel ? `<span class="room-del" data-del-room="${U.escapeHtml(id)}" title="Удалить кабинет">${U.icon("x", 12)}</span>` : ""}
      </div>
    `;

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
    wrap.innerHTML = html;

    qsa(".room-pill", wrap).forEach((el) => {
      el.addEventListener("click", (e) => {
        const delBtn = e.target.closest("[data-del-room]");
        if (delBtn) {
          e.stopPropagation();
          onDeleteRoom(delBtn.dataset.delRoom);
          return;
        }
        const rid = el.dataset.room;
        state.activeRoomFilter = rid;
        if (rid !== "__ALL_ROOMS__") {
          rpc("switch_room", { classroom_id: rid }).then((res) => {
            if (res.config_public) state.config = res.config_public;
            renderAll();
          }).catch(() => renderAll());
        } else {
          renderAll();
        }
      });
    });

    $("room-heading").textContent = state.activeRoomFilter === "__ALL_ROOMS__"
      ? "Экраны всех кабинетов"
      : `Экраны класса · ${activeRoomObj().name || activeRoomObj().id}`;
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

  function cardBadgesHtml(s) {
    let b = "";
    if (!s.online) {
      b += `<span class="badge badge-offline">OFFLINE</span>`;
    } else if (s.locked) {
      b += `<span class="badge badge-ban">БЛОК</span>`;
    } else {
      b += `<span class="badge badge-online">ONLINE</span>`;
    }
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
        <canvas data-cid="${U.escapeHtml(s.client_id)}" width="480" height="270"></canvas>
        ${(!s.online) ? `<div class="pc-screen-lock-veil" style="color:var(--text-muted);background:rgba(8,12,24,0.82);">${U.icon("monitor", 24)}<span style="margin-top:4px;">Нет подключения</span></div>` : ""}
        ${(s.online && s.locked) ? `<div class="pc-screen-lock-veil">${U.icon("lock", 24)}<span>ЗАБЛОКИРОВАНО</span></div>` : ""}
        ${s.online ? `<div class="pc-hover-open">Открыть экран ↗</div>` : ""}
      </div>
      <div class="pc-foot">
        <div class="pc-meta">
          <div class="pc-user">${U.escapeHtml(s.username || "user")} @ ${U.escapeHtml(s.ip || "—")}</div>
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

  function renderGrid(withFlip = false) {
    const grid = $("student-grid");
    const prev = withFlip ? U.captureRects(grid, ".pc-card") : null;
    const list = filteredStudents();

    const existing = new Map();
    qsa(".pc-card", grid).forEach((el) => existing.set(el.dataset.flipKey, el));
    const keepIds = new Set(list.map((s) => s.client_id));
    existing.forEach((el, id) => { if (!keepIds.has(id)) el.remove(); });

    const frag = document.createDocumentFragment();
    list.forEach((s, idx) => {
      let card = existing.get(s.client_id);
      if (!card) {
        card = document.createElement("article");
        card.className = "pc-card";
        card.dataset.flipKey = s.client_id;
        card.draggable = true;
        card.style.animationDelay = `${Math.min(idx * 28, 260)}ms`;
        card.innerHTML = buildCardHtml(s);
        bindCardEvents(card, s.client_id);
      } else {
        // Keep canvas intact if online frame already rendered — update only metadata/badges
        card.classList.toggle("is-locked", s.online && s.locked);
        card.classList.toggle("is-offline", !s.online);
        const badges = qs(".pc-badges", card);
        if (badges) badges.innerHTML = cardBadgesHtml(s);
        const winEl = qs(".pc-win", card);
        if (winEl) winEl.textContent = s.active_window || (s.online ? "Рабочий стол" : "Офлайн");
        const nm = qs(".pc-name", card);
        if (nm) nm.textContent = s.label;
        bindCycleBtn(card, s.client_id);
      }
      card.classList.toggle("is-locked", s.online && s.locked);
      card.classList.toggle("is-offline", !s.online);
      frag.appendChild(card);
    });
    grid.appendChild(frag);
    if (withFlip) U.animateFlip(grid, ".pc-card", prev);
    if (PREVIEW_SCENE) paintAllPreviewCanvases();
    updateCounts();
  }

  function renderCardInPlace(s) {
    const card = qs(`.pc-card[data-flip-key="${CSS.escape(s.client_id)}"]`);
    if (!card) { renderGrid(false); return; }
    card.classList.toggle("is-locked", s.online && s.locked);
    card.classList.toggle("is-offline", !s.online);
    const badges = qs(".pc-badges", card);
    if (badges) badges.innerHTML = cardBadgesHtml(s);
    const nm = qs(".pc-name", card);
    if (nm) nm.textContent = s.label;
    const winEl = qs(".pc-win", card);
    if (winEl) winEl.textContent = s.active_window || (s.online ? "Рабочий стол" : "Офлайн");
    const acts = qs(".pc-actions", card);
    if (acts && s.online) {
      acts.innerHTML = `
        <button type="button" class="btn btn-icon sm" data-card-open="${U.escapeHtml(s.client_id)}" title="Открыть экран">${U.icon("maximize", 14)}</button>
        <button type="button" class="btn btn-icon sm ${s.locked ? "btn-success" : "btn-danger"}" data-card-lock="${U.escapeHtml(s.client_id)}" title="${s.locked ? "Разбанить" : "Забанить"}">${U.icon(s.locked ? "unlock" : "lock", 14)}</button>
      `;
    }
    const existingVeil = qs(".pc-screen-lock-veil", card);
    if (s.online && s.locked && !existingVeil) {
      const wrap = qs(".pc-screen-wrap", card);
      if (wrap) wrap.insertAdjacentHTML("beforeend", `<div class="pc-screen-lock-veil">${U.icon("lock", 24)}<span>ЗАБЛОКИРОВАНО</span></div>`);
    } else if ((!s.locked) && existingVeil && s.online) {
      existingVeil.remove();
    }
    bindCardActionButtons(card, s.client_id);
    bindCycleBtn(card, s.client_id);
  }

  function bindCycleBtn(card, cid) {
    const monBtn = qs(`[data-cycle-mon]`, card);
    if (monBtn) {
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
        } catch (err) {
          U.toast("Ошибка", err.message, "error");
        } finally {
          monBtn.disabled = false;
        }
      };
    }
  }

  function bindCardActionButtons(card, cid) {
    const openBtn = qs(`[data-card-open]`, card);
    if (openBtn) openBtn.onclick = (e) => { e.stopPropagation(); openRemoteHud(cid); };
    const lockBtn = qs(`[data-card-lock]`, card);
    if (lockBtn) lockBtn.onclick = (e) => {
      e.stopPropagation();
      const s = state.students.get(cid);
      if (!s) return;
      toggleLock([cid], !s.locked);
    };
    const remBtn = qs(`[data-card-remove]`, card);
    if (remBtn) remBtn.onclick = (e) => { e.stopPropagation(); removeKnownStudent(cid); };
  }

  function bindCardEvents(card, cid) {
    bindCardActionButtons(card, cid);
    bindCycleBtn(card, cid);

    card.addEventListener("click", () => {
      const s = state.students.get(cid);
      if (s && s.online) openRemoteHud(cid);
      else U.toast("ПК офлайн", "Компьютер сейчас не в сети. ПКМ → Удалить из списка.", "info", 2600);
    });

    card.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      openContextMenuForStudent(e.clientX, e.clientY, cid);
    });

    // HTML5 Drag-and-Drop Reordering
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
      if (state.dragCid && state.dragCid !== cid) {
        e.preventDefault();
        card.classList.add("drag-over");
      }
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
      if (state.config) {
        state.config.card_order = order;
        state.config.sort_mode = "custom";
      }
      $("grid-sort").value = "custom";
      renderGrid(true);
      rpc("save_settings", { patch: { card_order: order, sort_mode: "custom" } }).catch(() => {});
    });
  }

  // ================= CONTEXT MENU =================
  function hideCtxMenu() {
    $("ctx-menu").classList.add("hidden");
  }
  document.addEventListener("click", (e) => { if (!e.target.closest("#ctx-menu") && !e.target.closest("#btn-protect-menu") && !e.target.closest("#btn-power-menu")) hideCtxMenu(); });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") hideCtxMenu(); });

  function showCtxMenu(x, y, items) {
    const menu = $("ctx-menu");
    menu.innerHTML = items.map((it) => {
      if (it.sep) return '<div class="ctx-sep"></div>';
      return `<button type="button" class="ctx-item${it.danger ? " danger" : ""}" data-ctx-idx="${items.indexOf(it)}">${U.icon(it.icon || "info", 15)}<span>${U.escapeHtml(it.label)}</span></button>`;
    }).join("");
    menu.classList.remove("hidden");
    const rect = menu.getBoundingClientRect();
    menu.style.left = `${Math.min(x, window.innerWidth - rect.width - 10)}px`;
    menu.style.top = `${Math.min(y, window.innerHeight - rect.height - 10)}px`;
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
    showCtxMenu(x, y, [
      { label: "Управление экраном", icon: "maximize", onClick: () => openRemoteHud(cid) },
      { label: s.locked ? "Разбанить экран" : "Забанить экран", icon: s.locked ? "unlock" : "lock", danger: !s.locked, onClick: () => toggleLock([cid], !s.locked) },
      { label: "Сообщение на экран", icon: "message", onClick: () => promptSendMessage([cid], s.label) },
      { label: "Отправить файл...", icon: "upload", onClick: () => quickPickAndSend([cid]) },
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

  // ================= ACTIONS =================
  async function toggleLock(ids, lock) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "В выбранном кабинете нет активных компьютеров.", "warning");
    try {
      await rpc(lock ? "lock_students" : "unlock_students", { client_ids: ids });
      ids.forEach((id) => {
        const s = state.students.get(id);
        if (s) { s.locked = lock; renderCardInPlace(s); }
      });
      updateCounts();
      if (state.hud.open && ids.includes(state.hud.cid)) updateHudHeader();
      U.toast(lock ? "Экраны заблокированы" : "Блокировка снята", `Обработано ПК: ${ids.length}`, lock ? "warning" : "success", 2600);
    } catch (e) {
      U.toast("Ошибка", e.message, "error");
    }
  }

  async function setRestrictions(ids, enabled) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    try {
      await rpc("set_restrictions", { client_ids: ids, enabled });
      U.toast("Политика Windows обновлена", `${enabled ? "Запрещены" : "Разрешены"} Параметры и Диспетчер задач (${ids.length} ПК)`, "success");
    } catch (e) {
      U.toast("Ошибка", e.message, "error");
    }
  }

  async function confirmAndPower(ids, action, scopeName) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    const delay = Number((state.config && state.config.power_countdown_seconds) ?? 20);
    const actRu = action === "shutdown" ? "выключить" : action === "reboot" ? "перезагрузить" : "заблокировать сеанс";
    const ok = await U.confirmModal({
      title: action === "shutdown" ? "Выключение ПК" : "Перезагрузка ПК",
      message: `Вы точно хотите ${actRu} (${ids.length} ПК, область: ${scopeName})?\nНа экранах учеников появится таймер отмены: ${delay} сек.`,
      confirmText: action === "shutdown" ? "Выключить" : "Перезагрузить",
      danger: true,
    });
    if (!ok) return;
    try {
      await rpc("power_action", { client_ids: ids, action, delay });
      U.toast("Команда отправлена", `${scopeName}: ${ids.length} ПК · таймер ${delay} сек`, "warning");
    } catch (e) {
      U.toast("Ошибка", e.message, "error");
    }
  }

  async function promptSendMessage(ids, scopeName) {
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    await U.openModal({
      title: `Сообщение · ${scopeName}`,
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
          if (!text) { U.toast("Пусто", "Введите текст сообщения", "warning"); return; }
          btn.classList.add("is-loading"); btn.disabled = true;
          try {
            await rpc("send_message", { client_ids: ids, title, text });
            U.toast("Сообщение отправлено", `Доставлено: ${ids.length} ПК`, "success");
            close(true);
          } catch (e) {
            U.toast("Ошибка", e.message, "error");
          } finally { btn.classList.remove("is-loading"); btn.disabled = false; }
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
      U.toast(`Пинг · ${s.label}`, rtt != null ? `Задержка: ${rtt} мс` : "Ответ получен", "success", 2600);
    } catch (e) { U.toast("Ошибка пинга", e.message, "error"); }
  }

  async function showSystemInfoModal(s) {
    try {
      const res = await rpc("get_system_info", { client_id: s.client_id });
      const d = (res.result && res.result.data) || {};
      U.alertModal({
        title: `Система · ${s.label}`,
        message:
          `Версия агента: v${d.app_version || s.app_version || "неизвестно"}\n` +
          `ОС: ${d.os_info || s.os_info}\n` +
          `Пользователь: ${d.username || s.username}\n` +
          `IP: ${s.ip}\n` +
          `Кабинет: ${s.classroom_id}\n` +
          `Активное окно: ${d.active_window || s.active_window || "—"}`,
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

  // ================= DEMO BROADCAST =================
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

    await U.openModal({
      title: "Настройка демонстрации экрана",
      subtitle: "Трансляция экрана учителя на весь класс или выбранные ПК",
      iconName: "cast",
      wide: true,
      bodyHtml: `
        <div class="field-row-2">
          <div class="field-group">
            <label>Экран учителя</label>
            <select id="dm-mon" class="select">${mons.map((m) => `<option value="${m.index}" ${Number(cfg.demo_monitor || 1) === m.index ? "selected" : ""}>Монитор ${m.index} (${m.width}×${m.height})</option>`).join("")}</select>
          </div>
          <div class="field-group">
            <label>Плавность (FPS)</label>
            <select id="dm-fps" class="select">
              <option value="15">15 FPS (эконом)</option>
              <option value="30" ${Number(cfg.demo_fps || 15) === 30 ? "selected" : ""}>30 FPS (плавно)</option>
              <option value="60" ${Number(cfg.demo_fps || 15) === 60 ? "selected" : ""}>60 FPS (ультра)</option>
            </select>
          </div>
        </div>
        <div class="field-row-2">
          <div class="field-group">
            <label>Разрешение</label>
            <select id="dm-width" class="select">
              <option value="1280" ${Number(cfg.demo_width || 1920) === 1280 ? "selected" : ""}>1280 px (HD)</option>
              <option value="1920" ${Number(cfg.demo_width || 1920) === 1920 ? "selected" : ""}>1920 px (Full HD)</option>
            </select>
          </div>
          <div class="field-group" style="justify-content:flex-end;">
            <label class="check-row"><input id="dm-fs" type="checkbox" ${cfg.demo_fullscreen !== false ? "checked" : ""} /><span>Открывать у учеников на весь экран</span></label>
          </div>
        </div>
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
        qs("#dm-all", card).onclick = () => qsa("[data-dm-pc]", card).forEach((c) => c.checked = true);
        qs("#dm-none", card).onclick = () => qsa("[data-dm-pc]", card).forEach((c) => c.checked = false);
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
          btn.classList.add("is-loading"); btn.disabled = true;
          try {
            await rpc("start_demo", {
              monitor: Number(qs("#dm-mon", card).value),
              fps: Number(qs("#dm-fps", card).value),
              width: Number(qs("#dm-width", card).value),
              fullscreen: qs("#dm-fs", card).checked,
              target_ids: allChecked ? null : picked,
            });
            state.demoActive = true;
            state.demoTargets = allChecked ? null : picked;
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
        <div class="field-group"><label>Название (необязательно)</label><input id="ar-name" class="input" placeholder="VR-студия №2" /></div>
        <div class="field-group"><label>Ключ класса (PSK)</label>
          <div class="copy-row"><input id="ar-sec" class="input mono" value="${genSecret()}" /><button type="button" id="ar-gen" class="btn btn-sm">Новый</button></div>
        </div>
      `,
      onMount: ({ card }) => { qs("#ar-gen", card).onclick = () => { qs("#ar-sec", card).value = genSecret(); }; },
      buttons: [
        { label: "Отмена" },
        { label: "Добавить", cls: "btn-primary", icon: "plus", onClick: async ({ card, close }) => {
          const id = qs("#ar-id", card).value.trim();
          const name = qs("#ar-name", card).value.trim() || id;
          const secret = qs("#ar-sec", card).value.trim();
          if (!id || secret.length < 4) return U.toast("Проверьте поля", "Нужен ID и ключ от 4 символов.", "warning");
          try {
            const res = await rpc("add_room", { id, name, secret });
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

  // ================= SETTINGS MODAL + LIVE BAN PREVIEW =================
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
    ic.style.borderColor = color;
    ic.style.color = color;
    ic.style.background = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.18)`;
    ic.style.boxShadow = `0 0 28px rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.45)`;

    tEl.textContent = title;
    // Adaptive font sizing so arbitrarily long ban titles always fit cleanly
    const len = title.length;
    const fz = len <= 16 ? 26 : len <= 26 ? 21 : len <= 42 ? 17 : len <= 68 ? 14 : 12;
    tEl.style.fontSize = `${fz}px`;

    mEl.textContent = msg;
    mEl.style.display = msg ? "inline-block" : "none";
    mEl.style.borderColor = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.50)`;
    mEl.style.background = `rgba(${rgb[0]},${rgb[1]},${rgb[2]},0.14)`;
    mEl.style.color = color;
  }

  function hexToRgb(h) {
    const m = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(h || "");
    return m ? [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)] : null;
  }

  async function openSettingsModal() {
    const c = state.config || {};
    const ptrCol = c.pointer_color || "#FF2E93";
    const drawCol = c.draw_color || "#FF2E93";
    const lockCol = c.lock_color || "#FF453A";

    await U.openModal({
      title: "Настройки Classroom Manager",
      subtitle: `Версия v${state.version} · Настройки применяются мгновенно`,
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
                <label class="hud-mini-field"><span>Шлейф (с)</span><input id="set-draw-fade" class="input mono" type="number" step="0.5" min="0.5" max="10" style="width:74px;min-height:32px;" value="${c.draw_fade_seconds ?? 2.0}" /></label>
                <label class="hud-mini-field"><span>Толщ.</span><input id="set-draw-w" class="input mono" type="number" min="2" max="16" style="width:62px;min-height:32px;" value="${c.draw_width ?? 5}" /></label>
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
          <div class="section-label">Видеопоток (до 60 FPS) и питание</div>
          <div class="field-row-2">
            <div class="field-group"><label>Live FPS при управлении (5–60)</label><input id="set-live-fps" class="input mono" type="number" min="5" max="60" value="${c.live_fps ?? 30}" /></div>
            <div class="field-group"><label>Таймер перед выключением / ребутом (с)</label><input id="set-power-cd" class="input mono" type="number" min="0" max="120" value="${c.power_countdown_seconds ?? 20}" /></div>
          </div>
          <div class="field-row-2">
            <div class="field-group"><label>Ширина Live-кадра (px)</label><input id="set-live-w" class="input mono" type="number" min="640" max="3840" value="${c.live_width ?? 1920}" /></div>
            <div class="field-group"><label>Качество JPEG (40–95%)</label><input id="set-live-q" class="input mono" type="number" min="40" max="95" value="${c.live_quality ?? 85}" /></div>
          </div>
        </div>

        <div class="settings-sec">
          <div class="section-label">Сеть, вход и автообновление</div>
          <div class="field-row-2">
            <div class="field-group"><label>TCP-порт сервера</label><input id="set-tcp" class="input mono" type="number" value="${c.tcp_port ?? 45455}" /></div>
            <div class="field-group"><label>UDP-порт автопоиска</label><input id="set-udp" class="input mono" type="number" value="${c.discovery_port ?? 45454}" /></div>
          </div>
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
            live_fps: Math.max(5, Math.min(60, Number(qs("#set-live-fps", card).value) || 30)),
            live_width: Math.max(640, Math.min(3840, Number(qs("#set-live-w", card).value) || 1920)),
            live_quality: Math.max(40, Math.min(95, Number(qs("#set-live-q", card).value) || 85)),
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
      subtitle: `Текущая версия учителя: v${state.version} (нативный Rust, без ошибок PyInstaller)`,
      iconName: "download",
      wide: true,
      bodyHtml: `
        <div class="settings-sec">
          <div class="row-between">
            <div>
              <div style="font-weight:800;font-size:15px;">${rel ? `Последний релиз на GitHub: ${U.escapeHtml(rel.tag_name)}` : "Проверка релизов GitHub"}</div>
              <div class="muted">${errTxt ? U.escapeHtml(errTxt) : (hasNew ? "Доступно обновление! Атомарная замена .exe без консоли и ошибок." : "У вас установлена актуальная версия.")}</div>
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
                  <td class="mono">v${U.escapeHtml(s.app_version || "—")}</td>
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
            U.toast("Обновление скачано", "Приложение учителя перезапустится автоматически...", "success", 6000);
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
              cell.innerHTML = ok ? '<span class="badge badge-online">Перезапуск...</span>' : `<span class="badge badge-ban">${U.escapeHtml((results[cid] && results[cid].error) || "Ошибка")}</span>`;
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
    state.hud.open = true;
    state.hud.cid = cid;
    state.hud.mode = "view";
    state.hud.drawOn = false;
    state.hud.sysKey = false;
    state.hud.monitor = s.active_monitor > 0 ? s.active_monitor : 1;
    state.hud.drawColor = (state.config && state.config.draw_color) || "#FF2E93";
    state.hud.drawWidth = Number((state.config && state.config.draw_width) || 5);
    state.hud.drawFade = Number((state.config && state.config.draw_fade_seconds) || 2.0);
    state.hud.strokes = [];
    state.hud.frames = 0;
    state.hud.fpsTick = performance.now();

    $("remote-hud").classList.remove("hidden");
    $("hud-draw-bar").classList.add("hidden");
    $("hud-draw-toggle").classList.remove("btn-primary");
    $("hud-syskey-btn").classList.remove("btn-warning");
    $("draw-color").value = state.hud.drawColor;
    $("draw-width").value = String(state.hud.drawWidth);
    $("draw-width-val").textContent = `${state.hud.drawWidth}px`;
    $("draw-fade").value = String(state.hud.drawFade);
    $("draw-fade-val").textContent = `${state.hud.drawFade.toFixed(1)}с`;

    // Monitors dropdown
    const mons = Array.isArray(s.monitors) && s.monitors.length ? s.monitors : [{ index: 1, width: 1920, height: 1080 }];
    const monSel = $("hud-monitor");
    monSel.innerHTML = mons.map((m) => `<option value="${m.index}">Монитор ${m.index} (${m.width}×${m.height})</option>`).join("")
      + (mons.length > 1 ? `<option value="0">Все экраны</option>` : "");
    monSel.value = String(state.hud.monitor);

    updateHudModeButtons();
    updateHudHeader();
    pushHudScreenControl();
    startHudOverlayLoop();
    if (PREVIEW_SCENE) paintPreviewHudFrame();
    setTimeout(() => $("hud-video").focus(), 60);
  }

  function closeRemoteHud() {
    if (!state.hud.open) return;
    safeReleaseHudControls(true);
    state.hud.open = false;
    state.hud.cid = null;
    if (state.hud.rafId) { cancelAnimationFrame(state.hud.rafId); state.hud.rafId = 0; }
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    $("remote-hud").classList.add("hidden");
  }

  // Ironclad release guarantee: NEVER leave keyboard, mouse, input_block, pointer, or OS hook stuck!
  function safeReleaseHudControls(hidePointer) {
    const cid = state.hud.cid;
    if (state.hud.sysKey) {
      state.hud.sysKey = false;
      $("hud-syskey-btn").classList.remove("btn-warning");
    }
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
    const resTxt = state.hud.resW ? ` · ${state.hud.resW}×${state.hud.resH}` : "";
    $("hud-student-meta").textContent = `${s.ip} · ${state.hud.fpsVal || state.hud.qualityFps} FPS${resTxt}`;
    $("hud-status-dot").classList.toggle("online", s.online);
    const lb = $("hud-lock-btn");
    lb.textContent = s.locked ? "Разбанить" : "Забанить";
    lb.classList.toggle("btn-danger", !s.locked);
    lb.classList.toggle("btn-success", s.locked);
  }

  function updateHudModeButtons() {
    qsa("[data-hud-mode]").forEach((b) => b.classList.toggle("active", b.dataset.hudMode === state.hud.mode));
    const hints = {
      view: "Режим наблюдения · Выберите «Управление», «Взять на себя» или «Показать на ПК»",
      control: "Управление активно · Мышь и клавиатура передаются ученику",
      takeover: "ВЗЯТО НА СЕБЯ · Физическая мышь и клавиатура ученика заблокированы",
      pointer: "Показать на ПК · Розовый курсор препода виден ученику + клики и ввод работают!",
    };
    $("hud-hint").textContent = state.hud.drawOn
      ? "Рисование активно · Проведите по экрану — линия плавно исчезнет с конца"
      : (hints[state.hud.mode] || "");
    $("hud-video").style.cursor = state.hud.drawOn ? "crosshair" : (state.hud.mode === "view" ? "default" : "pointer");
  }

  function setHudMode(newMode) {
    const cid = state.hud.cid;
    if (!cid) return;
    state.hud.mode = newMode;
    wsSend({ type: "remote_input", client_id: cid, payload: { event: "release_keys" } });
    wsSend({ type: "remote_input", client_id: cid, payload: { event: "input_block", enabled: newMode === "takeover" } });
    if (newMode !== "pointer") {
      wsSend({ type: "remote_input", client_id: cid, payload: { event: "pointer_hide" } });
    }
    updateHudModeButtons();
    $("hud-video").focus();
  }

  function pushHudScreenControl() {
    if (!state.hud.open || !state.hud.cid) return;
    const fps = Number($("hud-quality").value) || 60;
    state.hud.qualityFps = fps;
    const cfg = fps === 60
      ? { width: 1440, quality: 78, fast: true }
      : fps === 30
      ? { width: 1920, quality: 82, fast: true }
      : fps === 20
      ? { width: 1920, quality: 88, fast: false }
      : { width: 1280, quality: 75, fast: false };
    wsSend({
      type: "screen_control",
      client_id: state.hud.cid,
      mode: 2,
      fps,
      width: cfg.width,
      quality: cfg.quality,
      monitor: Number($("hud-monitor").value) || 1,
      fast: cfg.fast,
    });
  }

  function hudNormalizedCoords(ev) {
    const r = $("hud-video").getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return null;
    const nx = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width));
    const ny = Math.max(0, Math.min(1, (ev.clientY - r.top) / r.height));
    return { x: nx, y: ny };
  }

  function syncHudOverlaySize() {
    const v = $("hud-video");
    const o = $("hud-overlay");
    const r = v.getBoundingClientRect();
    o.style.width = `${r.width}px`;
    o.style.height = `${r.height}px`;
    o.width = Math.max(1, Math.round(r.width));
    o.height = Math.max(1, Math.round(r.height));
  }
  window.addEventListener("resize", () => { if (state.hud.open) syncHudOverlaySize(); });

  function renderDrawSwatches() {
    $("draw-swatches").innerHTML = SWATCHES.map((c) => `<button type="button" class="swatch${c === "#FF2E93" ? " active" : ""}" style="background:${c}" data-draw-sw="${c}"></button>`).join("");
    qsa("[data-draw-sw]").forEach((b) => b.addEventListener("click", () => {
      state.hud.drawColor = b.dataset.drawSw;
      $("draw-color").value = state.hud.drawColor;
      qsa("[data-draw-sw]").forEach((x) => x.classList.toggle("active", x === b));
    }));
  }

  // Comet tail-fade local mirror renderer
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
        ctx.save();
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.strokeStyle = st.color;
        ctx.lineWidth = st.width;
        if (st.tool === "freehand") {
          const pts = st.pts.filter((p) => (now - p.t) < fade);
          if (pts.length >= 2) {
            st.pts = pts;
            for (let i = 1; i < pts.length; i++) {
              const alpha = Math.max(0, 1 - (now - pts[i].t) / fade);
              ctx.globalAlpha = alpha;
              ctx.beginPath();
              ctx.moveTo(pts[i - 1].x * o.width, pts[i - 1].y * o.height);
              ctx.lineTo(pts[i].x * o.width, pts[i].y * o.height);
              ctx.stroke();
            }
            alive.push(st);
          } else if (st.active) {
            alive.push(st);
          }
        } else {
          const age = st.doneAt ? (now - st.doneAt) : 0;
          if (age < fade) {
            ctx.globalAlpha = Math.max(0, 1 - age / fade);
            const sx = st.start.x * o.width, sy = st.start.y * o.height;
            const ex = st.end.x * o.width, ey = st.end.y * o.height;
            ctx.beginPath();
            if (st.tool === "line") {
              ctx.moveTo(sx, sy); ctx.lineTo(ex, ey); ctx.stroke();
            } else if (st.tool === "rect") {
              ctx.strokeRect(Math.min(sx, ex), Math.min(sy, ey), Math.abs(ex - sx), Math.abs(ey - sy));
            } else if (st.tool === "ellipse") {
              ctx.ellipse((sx + ex) / 2, (sy + ey) / 2, Math.abs(ex - sx) / 2, Math.abs(ey - sy) / 2, 0, 0, Math.PI * 2);
              ctx.stroke();
            } else if (st.tool === "arrow") {
              const ang = Math.atan2(ey - sy, ex - sx);
              const hl = 16 + st.width;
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
    qsa("[data-hud-mode]").forEach((b) => b.addEventListener("click", () => setHudMode(b.dataset.hudMode)));
    $("hud-monitor").addEventListener("change", () => {
      state.hud.monitor = Number($("hud-monitor").value) || 1;
      pushHudScreenControl();
    });
    $("hud-quality").addEventListener("change", pushHudScreenControl);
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
    $("draw-width").addEventListener("input", (e) => {
      state.hud.drawWidth = Number(e.target.value);
      $("draw-width-val").textContent = `${state.hud.drawWidth}px`;
    });
    $("draw-fade").addEventListener("input", (e) => {
      state.hud.drawFade = Number(e.target.value);
      $("draw-fade-val").textContent = `${state.hud.drawFade.toFixed(1)}с`;
    });
    $("draw-clear-btn").addEventListener("click", () => {
      state.hud.strokes = [];
      if (state.hud.cid) wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "draw_clear" } });
    });
    $("hud-syskey-btn").addEventListener("click", () => {
      state.hud.sysKey = !state.hud.sysKey;
      $("hud-syskey-btn").classList.toggle("btn-warning", state.hud.sysKey);
      wsSend({ type: "sys_key_hook", enabled: state.hud.sysKey, client_id: state.hud.cid || "" });
      U.toast("Системные клавиши", state.hud.sysKey ? "Win, Alt+Tab, Alt+F4 передаются ученику (только пока окно активно)." : "Перехват отключён.", "info", 2400);
    });
    $("hud-lock-btn").addEventListener("click", () => {
      const s = state.students.get(state.hud.cid);
      if (s) toggleLock([s.client_id], !s.locked);
    });
    $("hud-power-btn").addEventListener("click", () => {
      const s = state.students.get(state.hud.cid);
      if (s) confirmAndPower([s.client_id], "reboot", s.label);
    });
    $("hud-fs-btn").addEventListener("click", () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else $("remote-hud").requestFullscreen().catch(() => {});
    });
    document.addEventListener("fullscreenchange", () => {
      $("hud-fs-btn").innerHTML = U.icon(document.fullscreenElement ? "minimize" : "maximize", 15);
    });
    $("hud-close-btn").addEventListener("click", closeRemoteHud);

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
        state.hud.drawingShape = st;
        state.hud.strokes.push(st);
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
      wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "mouse_wheel", delta: e.deltaY < 0 ? 120 : -120 } });
    }, { passive: false });

    // Layout-independent keyboard engine
    window.addEventListener("keydown", (e) => {
      if (!state.hud.open || !state.hud.cid) return;
      if (e.key === "Escape" && state.hud.mode === "view") { closeRemoteHud(); return; }
      if (e.key === "F11") { e.preventDefault(); $("hud-fs-btn").click(); return; }
      if (state.hud.mode === "view") return;
      if (document.activeElement && document.activeElement.tagName === "INPUT") return;
      e.preventDefault();
      if (!e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && e.key.charCodeAt(0) > 127) {
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "text", text: e.key } });
        return;
      }
      const mapped = CODE_TO_WIN32[e.code];
      if (mapped) {
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "key_down", vk: mapped[0], scan: mapped[1], extended: mapped[2] } });
      }
    });
    window.addEventListener("keyup", (e) => {
      if (!state.hud.open || !state.hud.cid || state.hud.mode === "view") return;
      const mapped = CODE_TO_WIN32[e.code];
      if (mapped) {
        wsSend({ type: "remote_input", client_id: state.hud.cid, payload: { event: "key_up", vk: mapped[0], scan: mapped[1], extended: mapped[2] } });
      }
    });
    window.addEventListener("blur", () => { if (state.hud.open) safeReleaseHudControls(false); });
    document.addEventListener("visibilitychange", () => { if (document.hidden && state.hud.open) safeReleaseHudControls(false); });
  }

  // ================= SUB-TABS (POWERSHELL, FILES, MCP, LOGS) =================
  function switchTab(tab) {
    state.activeTab = tab;
    qsa(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
    qsa(".tab-panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${tab}`));
    populateTargetSelects();
    if (tab === "mcp") renderMcpInfo();
    if (tab === "logs") renderDiagCards();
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
    });
  }

  function resolveSelectTargets(selId) {
    const val = $(selId).value;
    if (val === "__ALL__") return Array.from(state.students.values()).filter((s) => s.online).map((s) => s.client_id);
    if (val === "__ROOM__") return roomTargetIds(true);
    return val ? [val] : [];
  }

  function renderPsPresets() {
    $("ps-presets").innerHTML = PS_PRESETS.map((p, i) => `<button type="button" class="chip" data-preset="${i}">${U.escapeHtml(p.label)}</button>`).join("");
    qsa("[data-preset]").forEach((b) => b.addEventListener("click", () => {
      $("ps-script").value = PS_PRESETS[Number(b.dataset.preset)].code;
      $("ps-script").focus();
    }));
  }

  async function runPowerShell() {
    const script = $("ps-script").value.trim();
    const ids = resolveSelectTargets("ps-target");
    if (!script) return U.toast("Введите команду", "Поле PowerShell пусто.", "warning");
    if (!ids.length) return U.toast("Нет ПК онлайн", "", "warning");
    const btn = $("btn-ps-run");
    btn.classList.add("is-loading"); btn.disabled = true;
    try {
      const res = await rpc("run_powershell", { client_ids: ids, script });
      const results = res.results || {};
      const box = $("ps-results");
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
      U.toast("Команда выполнена", `Ответили: ${Object.keys(results).length} ПК`, "success");
    } catch (e) { U.toast("Ошибка PowerShell", e.message, "error"); }
    finally { btn.classList.remove("is-loading"); btn.disabled = false; }
  }

  function renderQueuedFiles() {
    const wrap = $("queued-files");
    wrap.innerHTML = state.queuedFiles.map((p, i) => {
      const name = p.split(/[\\/]/).pop();
      return `<span class="file-chip">${U.escapeHtml(name)} <button type="button" class="mini-icon-btn" data-rm-file="${i}">${U.icon("x", 12)}</button></span>`;
    }).join("");
    qsa("[data-rm-file]").forEach((b) => b.onclick = () => { state.queuedFiles.splice(Number(b.dataset.rmFile), 1); renderQueuedFiles(); });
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
    $("nav-mcp-dot").classList.toggle("online", enabled);
    const url = `http://127.0.0.1:${state.mcpPort || (state.config && state.config.mcp_port) || 45458}/mcp`;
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
      <div class="glass glass-card diag-card"><span class="section-label">Локальный IP</span><span class="diag-val">${U.escapeHtml(state.localIps.join(", ") || "—")}</span></div>
      <div class="glass glass-card diag-card"><span class="section-label">TLS / UDP порты</span><span class="diag-val">TCP ${state.boundPort} / UDP ${(state.config && state.config.discovery_port) || 45454}</span></div>
      <div class="glass glass-card diag-card"><span class="section-label">Отпечаток TLS (SHA-256)</span><span class="diag-val" style="font-size:11px;">${U.escapeHtml((state.certFp || "—").slice(0, 32))}...</span></div>
    `;
  }

  // ================= EVENT BINDINGS =================
  qsa(".nav-item").forEach((b) => b.addEventListener("click", () => switchTab(b.dataset.tab)));
  $("btn-add-room").addEventListener("click", openAddRoomModal);
  $("btn-demo-config").addEventListener("click", openDemoModal);
  $("btn-demo-toggle").addEventListener("click", async () => {
    if (state.demoActive) {
      await rpc("stop_demo"); state.demoActive = false; state.demoTargets = null; renderDemoBtn();
      U.toast("Демонстрация остановлена", "", "info");
    } else {
      openDemoModal();
    }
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
  $("btn-theme-toggle").addEventListener("click", () => {
    setTheme(document.documentElement.getAttribute("data-theme") === "light" ? "dark" : "light", true);
  });
  $("btn-logout").addEventListener("click", async () => {
    await rpc("logout").catch(() => {});
    $("login-password").value = "";
    showAuth("login");
  });

  $("grid-search").addEventListener("input", () => renderGrid(true));
  $("grid-sort").addEventListener("change", (e) => {
    if (state.config) state.config.sort_mode = e.target.value;
    renderGrid(true);
    rpc("save_settings", { patch: { sort_mode: e.target.value } }).catch(() => {});
  });
  $("grid-scale").addEventListener("input", (e) => {
    const idx = Number(e.target.value);
    $("grid-scale-label").textContent = SCALE_LABELS[idx];
    const grid = $("student-grid");
    const prev = U.captureRects(grid, ".pc-card");
    grid.className = `student-grid ${SCALE_MAP[idx]}`;
    U.animateFlip(grid, ".pc-card", prev);
    if (state.config) state.config.card_scale = idx;
    rpc("save_settings", { patch: { card_scale: idx } }).catch(() => {});
  });
  $("btn-check-updates").addEventListener("click", openUpdatesModal);
  $("update-pill").addEventListener("click", openUpdatesModal);
  $("btn-refresh-grid").addEventListener("click", async () => {
    const d = await rpc("get_bootstrap").catch(() => null);
    if (d && d.students) {
      state.students.clear();
      d.students.forEach((s) => state.students.set(s.client_id, s));
      renderAll();
      U.toast("Обновлено", `ПК в списке: ${d.students.length}`, "info", 1600);
    }
  });

  $("btn-ps-run").addEventListener("click", runPowerShell);
  $("ps-script").addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); runPowerShell(); } });
  $("btn-ps-clear").addEventListener("click", () => { $("ps-results").innerHTML = ""; });

  $("btn-files-pick").addEventListener("click", async () => {
    try {
      const r = await rpc("pick_files");
      if (r.paths && r.paths.length) { state.queuedFiles = Array.from(new Set([...state.queuedFiles, ...r.paths])); renderQueuedFiles(); }
    } catch (e) { U.toast("Ошибка", e.message, "error"); }
  });
  $("file-dest-preset").addEventListener("change", (e) => {
    $("file-dest-custom").classList.toggle("hidden", e.target.value !== "custom");
  });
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
  $("btn-mcp-regen").addEventListener("click", async () => {
    try { const r = await rpc("regenerate_mcp_token"); state.config = r.config_public; renderMcpInfo(); U.toast("Токен обновлён", "Переподключите ИИ-клиент.", "success"); } catch (e) { U.toast("Ошибка", e.message, "error"); }
  });
  $("btn-mcp-clear-log").addEventListener("click", () => { state.mcpLogs = []; renderMcpLog(); });

  $("log-filter").addEventListener("input", renderServerLog);
  $("btn-log-copy").addEventListener("click", () => U.copyText(state.logs.join("\n"), "Журнал"));
  $("btn-log-clear").addEventListener("click", () => { state.logs = []; renderServerLog(); });

  bindHudEvents();

  // ================= RICH PREVIEW MODE (Screenshots) =================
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
      // Rocket wireframe mesh
      ctx.fillStyle = "#7D8591"; ctx.beginPath(); ctx.moveTo(w * 0.4, h * 0.25); ctx.lineTo(w * 0.46, h * 0.40); ctx.lineTo(w * 0.46, h * 0.68); ctx.lineTo(w * 0.34, h * 0.68); ctx.lineTo(w * 0.34, h * 0.40); ctx.closePath(); ctx.fill();
      ctx.strokeStyle = "#FF8C3B"; ctx.lineWidth = 2; ctx.stroke();
      ctx.fillStyle = "#E06D2F"; ctx.fillRect(w * 0.32, h * 0.68, w * 0.16, h * 0.10);
      ctx.fillStyle = "rgba(255,255,255,0.12)"; ctx.fillRect(w - 82, 42, 72, 12); ctx.fillRect(w - 82, 62, 58, 8); ctx.fillRect(w - 82, 82, 68, 8);
    } else if (kind === "vscode") {
      ctx.fillStyle = "#0F1420"; ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = "#161D2E"; ctx.fillRect(0, 0, 96, h); ctx.fillRect(0, 0, w, 24);
      const colors = ["#5AC8FA", "#FF79C6", "#50FA7B", "#F1FA8C", "#BD93F9"];
      for (let i = 0; i < 11; i++) {
        ctx.fillStyle = colors[i % colors.length];
        ctx.globalAlpha = 0.78;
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
    // Windows 11 taskbar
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
      const cv = document.querySelector(`canvas[data-cid="${CSS.escape(s.client_id)}"]`);
      if (cv) paintDesktopThumb(cv, kinds[s.client_id] || "sunset", s.active_window);
    });
  }

  function paintPreviewHudFrame() {
    const hv = $("hud-video");
    hv.width = 1280; hv.height = 720;
    paintDesktopThumb(hv, "sunset", "Blender 5.0");
    state.hud.resW = 1920; state.hud.resH = 1080; state.hud.fpsVal = 60;
    updateHudHeader();
    // Seed a vivid comet stroke preview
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
    ctx.fillStyle = "#FF2E93";
    ctx.strokeStyle = "#FFFFFF";
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.moveTo(px, py); ctx.lineTo(px, py + 30); ctx.lineTo(px + 9, py + 23); ctx.lineTo(px + 22, py + 23);
    ctx.closePath(); ctx.fill(); ctx.stroke();
    ctx.fillStyle = "rgba(18,12,26,0.88)";
    ctx.strokeStyle = "#FF2E93";
    ctx.lineWidth = 1.6;
    ctx.beginPath(); ctx.roundRect(px + 6, py + 34, 78, 24, 12); ctx.fill(); ctx.stroke();
    ctx.fillStyle = "#FF6AB5"; ctx.font = "700 12px Segoe UI"; ctx.textAlign = "center";
    ctx.fillText("Препод", px + 45, py + 50);
    ctx.restore();
  }

  function handlePreviewRpc(method) {
    if (method === "check_updates") return Promise.resolve({ ok: true, has_update: false, release: { tag_name: "v4.0.0", teacher_url: "https://example.com", student_url: "https://example.com" } });
    if (method === "list_teacher_monitors") return Promise.resolve({ ok: true, monitors: [{ index: 1, width: 2560, height: 1440 }] });
    if (method === "cycle_monitor") return Promise.resolve({ ok: true, active_monitor: 2 });
    return Promise.resolve({ ok: true, config_public: state.config, results: {} });
  }

  function initPreviewScene(scene) {
    state.version = "4.0.0";
    state.localIps = ["192.168.0.10"];
    state.boundPort = 45455;
    state.mcpPort = 45458;
    state.certFp = "A8F3:92C1:44DE:0B71:8829:F1C2:334D:91E4";
    state.config = {
      classroom_id: "LAB-VR-01",
      class_secret: "CR9X-K4M2-7QPL",
      classrooms: [
        { id: "LAB-VR-01", name: "VR-студия №1", secret: "CR9X-K4M2-7QPL" },
        { id: "LAB-3D-02", name: "3D-класс №2", secret: "3D88-PL21-WQ9Z" },
      ],
      sort_mode: "natural",
      card_scale: 1,
      theme: scene === "dashboard_light" ? "light" : "dark",
      mcp_enabled: true,
      mcp_port: 45458,
      mcp_token: "cm_live_demo_token_8a91c34f",
      pointer_color: "#FF2E93",
      pointer_label: "Препод",
      draw_color: "#FF2E93",
      draw_fade_seconds: 2.0,
      draw_width: 5,
      lock_title: "САМЫЙ УМНЫЙ ЧИ ШО!?",
      lock_message: "причина бана: помидор · ждите преподавателя",
      lock_color: "#FF453A",
      live_fps: 60,
      live_width: 1920,
      live_quality: 85,
      power_countdown_seconds: 20,
      tcp_port: 45455,
      discovery_port: 45454,
      remember_login: true,
      auto_update_check: true,
    };
    const demoStudents = [
      { client_id: "pc-1", hostname: "PC1", display_name: "PC1", label: "PC1", username: "VR.AR", ip: "192.168.0.5", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: false, active_window: "заготовка.blend — Blender 5.0.1", last_ping_ms: 1.4, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }, { index: 2, width: 1920, height: 1080 }] },
      { client_id: "pc-2", hostname: "PC2", display_name: "PC2", label: "PC2", username: "VR.AR", ip: "192.168.0.27", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: false, active_window: "Рабочий стол", last_ping_ms: 2.1, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-3", hostname: "PC3", display_name: "PC3", label: "PC3", username: "VR.AR", ip: "192.168.0.61", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: false, active_window: "main.rs — Visual Studio Code", last_ping_ms: 1.8, active_monitor: 2, monitors: [{ index: 1, width: 1920, height: 1080 }, { index: 2, width: 1920, height: 1080 }] },
      { client_id: "pc-4", hostname: "PC4", display_name: "PC4", label: "PC4", username: "VR.AR", ip: "192.168.0.29", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: false, active_window: "ракета_12_группа.blend", last_ping_ms: 1.2, active_monitor: 1, monitors: [{ index: 1, width: 2560, height: 1440 }] },
      { client_id: "pc-5", hostname: "PC5", display_name: "PC5", label: "PC5", username: "VR.AR", ip: "192.168.0.46", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: true, active_window: "Roblox Player", last_ping_ms: 2.5, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-6", hostname: "PC6", display_name: "PC6", label: "PC6", username: "VR.AR", ip: "192.168.0.49", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: true, locked: false, active_window: "Unity 6 — VRScene.unity", last_ping_ms: 1.7, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-7", hostname: "PC7", display_name: "PC7", label: "PC7", username: "VR.AR", ip: "192.168.0.52", classroom_id: "LAB-VR-01", app_version: "3.5.5", online: true, locked: false, active_window: "index.html — VS Code", last_ping_ms: 3.0, active_monitor: 1, monitors: [{ index: 1, width: 1920, height: 1080 }] },
      { client_id: "pc-8", hostname: "PC8", display_name: "PC8", label: "PC8", username: "VR.AR", ip: "192.168.0.58", classroom_id: "LAB-VR-01", app_version: "4.0.0", online: false, locked: false, active_window: "Нет подключения", last_ping_ms: null, active_monitor: 1, monitors: [] },
    ];
    demoStudents.forEach((s) => state.students.set(s.client_id, s));
    state.activeRoomFilter = "LAB-VR-01";
    setTheme(state.config.theme, false);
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
      $("ps-script").value = PS_PRESETS[0].code;
    }
  }

  bootstrap();
})();
