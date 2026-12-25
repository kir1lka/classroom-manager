/* Classroom Manager v4.0 — Shared Liquid Glass UI Kit
 * Crisp vector icons, custom modals, animated toasts, ripple feedback & FLIP layout engine.
 */
(function (global) {
  "use strict";

  const ICONS = {
    monitor: '<rect x="2" y="3" width="20" height="14" rx="2.5"/><path d="M8 21h8M12 17v4"/>',
    terminal: '<polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/>',
    folder: '<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>',
    cpu: '<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M20 9h3M20 14h3M1 9h3M1 14h3"/>',
    pulse: '<polyline points="22 12 18 12 15 21 9 3 6 12 2 12"/>',
    cast: '<path d="M2 16.1A5 5 0 0 1 5.9 20M2 12.05A9 9 0 0 1 9.95 20M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6"/><line x1="2" y1="20" x2="2.01" y2="20"/>',
    stop: '<rect x="5" y="5" width="14" height="14" rx="3"/>',
    lock: '<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
    unlock: '<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
    shield: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>',
    send: '<line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/>',
    upload: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>',
    copy: '<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
    eye: '<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>',
    eyeOff: '<path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19"/><line x1="1" y1="1" x2="23" y2="23"/>',
    plus: '<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>',
    trash: '<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>',
    refresh: '<polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>',
    search: '<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>',
    power: '<path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/>',
    sun: '<circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/><line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/>',
    moon: '<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>',
    pointer: '<path d="M3 3l7.07 16.97 2.51-7.39 7.39-2.51L3 3z"/><path d="M13 13l6 6"/>',
    pen: '<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 1 1 3 3L7 19l-4 1 1-4Z"/>',
    maximize: '<polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/>',
    minimize: '<polyline points="4 14 10 14 10 20"/><polyline points="20 10 14 10 14 4"/><line x1="14" y1="10" x2="21" y2="3"/><line x1="3" y1="21" x2="10" y2="14"/>',
    x: '<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>',
    check: '<polyline points="20 6 9 17 4 12"/>',
    alert: '<path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>',
    info: '<circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>',
    message: '<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>',
    download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>',
    play: '<polygon points="5 3 19 12 5 21 5 3"/>',
    book: '<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>',
    lifeBuoy: '<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="4"/><line x1="4.93" y1="4.93" x2="9.17" y2="9.17"/><line x1="14.83" y1="14.83" x2="19.07" y2="19.07"/><line x1="14.83" y1="9.17" x2="19.07" y2="4.93"/><line x1="4.93" y1="19.07" x2="9.17" y2="14.83"/>',
    external: '<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/>',
    key: '<path d="M21 2l-2 2m-7.61 7.61a5.5 5.5 0 1 1-7.778 7.778 5.5 5.5 0 0 1 7.777-7.777zm0 0L15.5 7.5m0 0l3 3L22 7l-3-3m-3.5 3.5L19 4"/>',
    users: '<path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>',
    sparkle: '<path d="M12 3l1.9 5.8a2 2 0 0 0 1.3 1.3L21 12l-5.8 1.9a2 2 0 0 0-1.3 1.3L12 21l-1.9-5.8a2 2 0 0 0-1.3-1.3L3 12l5.8-1.9a2 2 0 0 0 1.3-1.3L12 3z"/>',
    arrowLeft: '<line x1="19" y1="12" x2="5" y2="12"/><polyline points="12 19 5 12 12 5"/>',
    chevronLeft: '<polyline points="15 18 9 12 15 6"/>',
    chevronRight: '<polyline points="9 18 15 12 9 6"/>',
    chevronDown: '<polyline points="6 9 12 15 18 9"/>',
    zap: '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>',
    save: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/>',
    edit: '<path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>',
    sliders: '<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>',
    panelLeft: '<rect x="3" y="3" width="18" height="18" rx="3"/><line x1="9" y1="3" x2="9" y2="21"/>',
    layers: '<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>',
  };

  function icon(name, size = 16) {
    const body = ICONS[name] || ICONS.info;
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
  }

  function escapeHtml(str) {
    return String(str == null ? "" : str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function fmtBytes(bytes) {
    const n = Number(bytes) || 0;
    if (n < 1024) return `${n} Б`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} КБ`;
    if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} МБ`;
    return `${(n / (1024 * 1024 * 1024)).toFixed(2)} ГБ`;
  }

  function naturalCompare(a, b) {
    return String(a || "").localeCompare(String(b || ""), "ru", { numeric: true, sensitivity: "base" });
  }

  async function copyText(text, label) {
    try {
      await navigator.clipboard.writeText(String(text || ""));
    } catch (_) {
      const ta = document.createElement("textarea");
      ta.value = String(text || "");
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand("copy"); } catch (_) {}
      ta.remove();
    }
    toast("Скопировано", label ? `${label} в буфере обмена` : "Текст скопирован в буфер обмена", "success", 2200);
  }

  function ensureToastRoot() {
    let root = document.getElementById("toast-root");
    if (!root) {
      root = document.createElement("div");
      root.id = "toast-root";
      document.body.appendChild(root);
    }
    return root;
  }

  function toast(title, message = "", kind = "info", duration = 3800) {
    const root = ensureToastRoot();
    const el = document.createElement("div");
    el.className = `toast ${kind}`;
    const iconName = kind === "success" ? "check" : kind === "error" ? "alert" : kind === "warning" ? "alert" : "info";
    el.innerHTML = `
      <div class="toast-icon">${icon(iconName, 18)}</div>
      <div style="flex:1;min-width:0;">
        <div class="toast-title">${escapeHtml(title)}</div>
        ${message ? `<div class="toast-msg">${escapeHtml(message)}</div>` : ""}
      </div>
      <div class="toast-bar" style="animation-duration:${duration}ms;"></div>
    `;
    root.appendChild(el);
    const remove = () => {
      if (el.dataset.gone) return;
      el.dataset.gone = "1";
      el.classList.add("out");
      setTimeout(() => el.remove(), 260);
    };
    el.addEventListener("click", remove);
    setTimeout(remove, duration);
  }

  // Custom Liquid Glass Modals (zero native alert/confirm/prompt)
  function openModal({ title, subtitle = "", iconName = "info", bodyHtml = "", wide = false, buttons = [], onMount = null, closeOnBackdrop = true }) {
    return new Promise((resolve) => {
      const layer = document.createElement("div");
      layer.className = "modal-layer";
      const card = document.createElement("div");
      card.className = `modal-card${wide ? " wide" : ""}`;
      card.innerHTML = `
        <div class="modal-header">
          <div style="width:36px;height:36px;border-radius:11px;display:flex;align-items:center;justify-content:center;background:var(--accent-soft);color:var(--accent-bright);flex-shrink:0;">
            ${icon(iconName, 19)}
          </div>
          <div style="flex:1;min-width:0;">
            <div class="modal-title">${escapeHtml(title)}</div>
            ${subtitle ? `<div class="muted" style="margin-top:2px;">${escapeHtml(subtitle)}</div>` : ""}
          </div>
          <button class="btn btn-ghost btn-icon sm" data-modal-close title="Закрыть (Esc)">${icon("x", 16)}</button>
        </div>
        <div class="modal-body">${bodyHtml}</div>
        <div class="modal-footer"></div>
      `;
      layer.appendChild(card);

      let closed = false;
      const close = (val) => {
        if (closed) return;
        closed = true;
        document.removeEventListener("keydown", onKey);
        layer.classList.add("closing");
        setTimeout(() => layer.remove(), 190);
        resolve(val);
      };

      const onKey = (ev) => {
        if (ev.key === "Escape") close(null);
      };
      document.addEventListener("keydown", onKey);

      if (closeOnBackdrop) {
        layer.addEventListener("mousedown", (e) => {
          if (e.target === layer) close(null);
        });
      }
      card.querySelector("[data-modal-close]").addEventListener("click", () => close(null));

      const footer = card.querySelector(".modal-footer");
      if (!buttons.length) {
        footer.style.display = "none";
      } else {
        for (const b of buttons) {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = `btn ${b.cls || ""}`;
          btn.innerHTML = `${b.icon ? icon(b.icon, 15) : ""}<span>${escapeHtml(b.label)}</span>`;
          btn.addEventListener("click", () => {
            if (b.onClick) {
              b.onClick({ card, close, btn });
            } else {
              close(b.value !== undefined ? b.value : null);
            }
          });
          footer.appendChild(btn);
        }
      }

      document.body.appendChild(layer);
      upgradeSelects(card);
      attachScrollMasks(card);
      if (onMount) onMount({ card, close, layer });
    });
  }

  function confirmModal({ title, message, confirmText = "Подтвердить", cancelText = "Отмена", danger = false, iconName = "alert" }) {
    return openModal({
      title,
      iconName,
      bodyHtml: `<div style="line-height:1.55;color:var(--text-secondary);white-space:pre-line;">${escapeHtml(message)}</div>`,
      buttons: [
        { label: cancelText, value: false },
        { label: confirmText, value: true, cls: danger ? "btn-danger" : "btn-primary", icon: danger ? "power" : "check" },
      ],
    }).then((v) => v === true);
  }

  function alertModal({ title, message, kind = "info", buttonText = "Понятно" }) {
    const ic = kind === "error" ? "alert" : kind === "success" ? "check" : "info";
    return openModal({
      title,
      iconName: ic,
      bodyHtml: `<div style="line-height:1.55;color:var(--text-secondary);white-space:pre-line;max-height:56vh;overflow-y:auto;" class="selectable">${escapeHtml(message)}</div>`,
      buttons: [{ label: buttonText, value: true, cls: "btn-primary" }],
    });
  }

  // Glossy click ripple across interactive Liquid Glass controls
  document.addEventListener("pointerdown", (ev) => {
    const btn = ev.target.closest(".btn, .nav-item, .room-pill");
    if (!btn || btn.disabled) return;
    const rect = btn.getBoundingClientRect();
    const wave = document.createElement("span");
    wave.className = "ripple-wave";
    const size = Math.max(rect.width, rect.height);
    wave.style.width = `${size}px`;
    wave.style.height = `${size}px`;
    wave.style.left = `${ev.clientX - rect.left - size / 2}px`;
    wave.style.top = `${ev.clientY - rect.top - size / 2}px`;
    btn.appendChild(wave);
    setTimeout(() => wave.remove(), 560);
  });

  // FLIP animation helper for buttery smooth grid sorting / resizing / reordering
  function captureRects(container, selector) {
    const map = new Map();
    if (!container) return map;
    container.querySelectorAll(selector).forEach((el) => {
      const key = el.dataset.flipKey;
      if (key) map.set(key, el.getBoundingClientRect());
    });
    return map;
  }

  function animateFlip(container, selector, prevRects) {
    if (!container || !prevRects || prevRects.size === 0) return;
    container.querySelectorAll(selector).forEach((el) => {
      const key = el.dataset.flipKey;
      const old = prevRects.get(key);
      if (!old) return;
      const next = el.getBoundingClientRect();
      const dx = old.left - next.left;
      const dy = old.top - next.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      el.style.transition = "none";
      el.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
      requestAnimationFrame(() => {
        el.style.transition = "transform 0.36s cubic-bezier(0.22, 1, 0.36, 1)";
        el.style.transform = "translate3d(0, 0, 0)";
        setTimeout(() => {
          el.style.transition = "";
          el.style.transform = "";
        }, 380);
      });
    });
  }

  // Inject shared aurora backdrop automatically if not present
  function ensureAurora() {
    if (!document.querySelector(".aurora-bg")) {
      const bg = document.createElement("div");
      bg.className = "aurora-bg";
      bg.innerHTML = '<div class="aurora-orb o1"></div><div class="aurora-orb o2"></div><div class="aurora-orb o3"></div><div class="aurora-orb o4"></div>';
      document.body.prepend(bg);
    }
  }

  // Custom Liquid Glass Select Dropdown Enhancer (keeps native <select> synced)
  let openMenu = null;
  let openTrigger = null;

  function closeGlassSelectMenu() {
    if (openMenu) { openMenu.remove(); openMenu = null; }
    if (openTrigger) { openTrigger.classList.remove("open"); openTrigger = null; }
  }
  document.addEventListener("mousedown", (e) => {
    if (openMenu && !e.target.closest("#glass-select-menu") && !e.target.closest(".glass-select-btn")) {
      closeGlassSelectMenu();
    }
  });
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeGlassSelectMenu(); });
  window.addEventListener("resize", closeGlassSelectMenu);

  function syncSelect(sel) {
    if (!sel || !sel._cmBtn) return;
    const lbl = sel._cmBtn.querySelector(".glass-select-label");
    if (!lbl) return;
    const opt = sel.options[sel.selectedIndex] || sel.options[0];
    lbl.textContent = opt ? opt.textContent : "";
  }

  function upgradeSelect(sel) {
    if (!sel || sel.dataset.cmUpgraded) return;
    sel.dataset.cmUpgraded = "1";
    const wrap = document.createElement("div");
    wrap.className = "glass-select-wrap";
    if (sel.className) {
      sel.className.split(/\s+/).forEach((c) => {
        if (c && c !== "select") wrap.classList.add(c);
      });
    }
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "glass-select-btn";
    if (sel.title) btn.title = sel.title;
    btn.innerHTML = `<span class="glass-select-label"></span><span class="glass-select-chev">${icon("chevronDown", 14)}</span>`;
    sel.parentNode.insertBefore(wrap, sel);
    wrap.appendChild(sel);
    wrap.appendChild(btn);
    sel._cmBtn = btn;
    syncSelect(sel);

    const obs = new MutationObserver(() => syncSelect(sel));
    obs.observe(sel, { childList: true, subtree: true, characterData: true });
    sel.addEventListener("change", () => syncSelect(sel));

    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      if (openTrigger === btn) { closeGlassSelectMenu(); return; }
      closeGlassSelectMenu();
      const menu = document.createElement("div");
      menu.id = "glass-select-menu";
      Array.from(sel.options).forEach((opt, idx) => {
        const item = document.createElement("button");
        item.type = "button";
        item.className = `glass-select-opt${idx === sel.selectedIndex ? " active" : ""}`;
        item.innerHTML = `<span>${escapeHtml(opt.textContent)}</span>${idx === sel.selectedIndex ? icon("check", 14) : ""}`;
        item.addEventListener("click", () => {
          sel.selectedIndex = idx;
          sel.value = opt.value;
          syncSelect(sel);
          closeGlassSelectMenu();
          sel.dispatchEvent(new Event("change", { bubbles: true }));
        });
        menu.appendChild(item);
      });
      document.body.appendChild(menu);
      const br = btn.getBoundingClientRect();
      menu.style.minWidth = `${Math.max(170, br.width)}px`;
      const mr = menu.getBoundingClientRect();
      const spaceBelow = window.innerHeight - br.bottom - 10;
      let top = br.bottom + 6;
      if (spaceBelow < Math.min(mr.height, 260) && br.top > mr.height + 10) {
        top = br.top - mr.height - 6;
      }
      const left = Math.max(10, Math.min(br.left, window.innerWidth - mr.width - 10));
      menu.style.top = `${Math.max(10, top)}px`;
      menu.style.left = `${left}px`;
      btn.classList.add("open");
      openMenu = menu;
      openTrigger = btn;
    });
  }

  function upgradeSelects(root = document) {
    if (!root || !root.querySelectorAll) return;
    root.querySelectorAll("select.select").forEach(upgradeSelect);
  }

  // Dynamic feathered alpha scroll masks on scrollable panels (zero harsh line cuts)
  function updateScrollFeather(el) {
    if (!el) return;
    const top = el.scrollTop > 4;
    const bot = el.scrollHeight - el.clientHeight - el.scrollTop > 4;
    el.classList.toggle("mask-top", top && !bot);
    el.classList.toggle("mask-bottom", !top && bot);
    el.classList.toggle("mask-both", top && bot);
  }

  function attachScrollMasks(root = document) {
    const sel = ".grid-scroll, .panel-body, .modal-body, .sidebar-body, .ps-cmd-list, .ps-res-pre, .mcp-tools-list, .log-box, .demo-pc-list, .setup-stage, .install-log";
    if (!root || !root.querySelectorAll) return;
    const ro = typeof ResizeObserver === "function"
      ? new ResizeObserver((entries) => entries.forEach((e) => updateScrollFeather(e.target)))
      : null;
    root.querySelectorAll(sel).forEach((el) => {
      if (el.dataset.cmFeather) return;
      el.dataset.cmFeather = "1";
      el.classList.add("scroll-feather");
      el.addEventListener("scroll", () => updateScrollFeather(el), { passive: true });
      if (ro) ro.observe(el);
      requestAnimationFrame(() => updateScrollFeather(el));
    });
  }

  global.CMUI = {
    icon,
    escapeHtml,
    fmtBytes,
    naturalCompare,
    copyText,
    toast,
    openModal,
    confirmModal,
    alertModal,
    captureRects,
    animateFlip,
    ensureAurora,
    upgradeSelects,
    syncSelect,
    attachScrollMasks,
    updateScrollFeather,
  };
})(window);
