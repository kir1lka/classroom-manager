"""Full-resolution live screen viewer, monitor switcher, quality selector, and remote control (Liquid Glass HUD)."""

from __future__ import annotations

import asyncio
import ctypes
import sys
import threading
import time
import uuid
from ctypes import wintypes
from typing import Any, Callable

from PySide6.QtCore import QEvent, QObject, QRect, QSize, Qt, Signal
from PySide6.QtGui import QAction, QColor, QKeyEvent, QMouseEvent, QPixmap, QWheelEvent
from PySide6.QtWidgets import (
    QColorDialog,
    QComboBox,
    QDoubleSpinBox,
    QHBoxLayout,
    QLabel,
    QMenu,
    QMessageBox,
    QPushButton,
    QSizePolicy,
    QSpinBox,
    QVBoxLayout,
)

from shared.protocol import ScreenMode
from teacher_app.network.server import StudentSession, TeacherServer
from teacher_app.ui.theme import (
    GlassFrame,
    LiquidDialog,
    get_tokens,
    make_app_icon,
    make_icon,
)

QT_KEY_TO_VK: dict[int, int] = {
    int(Qt.Key.Key_Backspace): 0x08,
    int(Qt.Key.Key_Tab): 0x09,
    int(Qt.Key.Key_Return): 0x0D,
    int(Qt.Key.Key_Enter): 0x0D,
    int(Qt.Key.Key_Shift): 0x10,
    int(Qt.Key.Key_Control): 0x11,
    int(Qt.Key.Key_Alt): 0x12,
    int(Qt.Key.Key_Pause): 0x13,
    int(Qt.Key.Key_CapsLock): 0x14,
    int(Qt.Key.Key_Escape): 0x1B,
    int(Qt.Key.Key_Space): 0x20,
    int(Qt.Key.Key_PageUp): 0x21,
    int(Qt.Key.Key_PageDown): 0x22,
    int(Qt.Key.Key_End): 0x23,
    int(Qt.Key.Key_Home): 0x24,
    int(Qt.Key.Key_Left): 0x25,
    int(Qt.Key.Key_Up): 0x26,
    int(Qt.Key.Key_Right): 0x27,
    int(Qt.Key.Key_Down): 0x28,
    int(Qt.Key.Key_Insert): 0x2D,
    int(Qt.Key.Key_Delete): 0x2E,
    int(Qt.Key.Key_Meta): 0x5B,
    int(Qt.Key.Key_Menu): 0x5D,
    int(Qt.Key.Key_Print): 0x2C,
    int(Qt.Key.Key_NumLock): 0x90,
    int(Qt.Key.Key_ScrollLock): 0x91,
    int(Qt.Key.Key_Backtab): 0x09,
    int(Qt.Key.Key_F1): 0x70,
    int(Qt.Key.Key_F2): 0x71,
    int(Qt.Key.Key_F3): 0x72,
    int(Qt.Key.Key_F4): 0x73,
    int(Qt.Key.Key_F5): 0x74,
    int(Qt.Key.Key_F6): 0x75,
    int(Qt.Key.Key_F7): 0x76,
    int(Qt.Key.Key_F8): 0x77,
    int(Qt.Key.Key_F9): 0x78,
    int(Qt.Key.Key_F10): 0x79,
    int(Qt.Key.Key_F11): 0x7A,
    int(Qt.Key.Key_F12): 0x7B,
}

QUALITY_PRESETS: list[tuple[str, int, int, float, bool]] = [
    ("Плавный 60 FPS (1080p, 78%)", 1920, 78, 60.0, True),
    ("Игровой 60 FPS (720p, 75%)", 1280, 75, 60.0, True),
    ("HD Чёткий 30 FPS (1080p, 88%)", 1920, 88, 30.0, False),
    ("Ультра 1:1 (Оригинал, 95%)", 0, 95, 15.0, False),
]


class _SystemKeyBridge(QObject):
    """Thread-safe Qt signal bridge for forwarding OS-intercepted keys (Win, Alt+Tab, etc.)."""

    key_event = Signal(dict)


class _TeacherSystemKeyHook:
    """Temporarily captures OS-reserved keys (Win, Alt+Tab, Alt+F4, Ctrl+Esc, PrintScreen) while
    the Teacher's RemoteControlDialog is the active foreground window, forwarding them to the student PC.
    """

    def __init__(self, on_event: Callable[[dict[str, Any]], None]) -> None:
        self._bridge = _SystemKeyBridge()
        self._bridge.key_event.connect(on_event)
        self._lock = threading.Lock()
        self._active = False
        self._target_hwnd = 0
        self._win_held = False
        self._thread: threading.Thread | None = None
        self._thread_id = 0
        self._ready = threading.Event()
        self._proc = None

    def set_active(self, enabled: bool, target_hwnd: int = 0) -> None:
        if sys.platform != "win32":
            self._active = bool(enabled)
            self._target_hwnd = int(target_hwnd) if enabled else 0
            return
        with self._lock:
            if enabled and target_hwnd:
                self._target_hwnd = int(target_hwnd)
                if self._active:
                    return
                self._active = True
                self._win_held = False
                self._ready.clear()
                self._thread = threading.Thread(
                    target=self._loop, name="TeacherSystemKeyHook", daemon=True
                )
                self._thread.start()
                self._ready.wait(timeout=1.0)
            else:
                self._active = False
                self._target_hwnd = 0
                self._win_held = False
                tid = self._thread_id
                if tid:
                    try:
                        ctypes.windll.user32.PostThreadMessageW(tid, 0x0012, 0, 0)
                    except Exception:
                        pass
                t = self._thread
                self._thread = None
                self._thread_id = 0
                if t is not None and t.is_alive():
                    t.join(timeout=1.0)

    def _loop(self) -> None:
        ULONG_PTR = ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32

        class KBDLLHOOKSTRUCT(ctypes.Structure):
            _fields_ = [
                ("vkCode", wintypes.DWORD),
                ("scanCode", wintypes.DWORD),
                ("flags", wintypes.DWORD),
                ("time", wintypes.DWORD),
                ("dwExtraInfo", ULONG_PTR),
            ]

        LRESULT = ctypes.c_ssize_t
        HOOKPROC = ctypes.WINFUNCTYPE(LRESULT, ctypes.c_int, wintypes.WPARAM, wintypes.LPARAM)

        user32 = ctypes.windll.user32
        kernel32 = ctypes.windll.kernel32
        user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wintypes.HINSTANCE, wintypes.DWORD]
        user32.SetWindowsHookExW.restype = wintypes.HHOOK
        user32.CallNextHookEx.argtypes = [wintypes.HHOOK, ctypes.c_int, wintypes.WPARAM, wintypes.LPARAM]
        user32.CallNextHookEx.restype = LRESULT
        user32.UnhookWindowsHookEx.argtypes = [wintypes.HHOOK]
        user32.UnhookWindowsHookEx.restype = wintypes.BOOL

        self._thread_id = int(kernel32.GetCurrentThreadId())
        # Ensure message queue exists before signaling ready so PostThreadMessageW(WM_QUIT) never fails
        msg = wintypes.MSG()
        user32.PeekMessageW(ctypes.byref(msg), None, 0, 0, 0)

        WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP = 0x0100, 0x0101, 0x0104, 0x0105
        VK_TAB, VK_ESCAPE, VK_SPACE, VK_F4 = 0x09, 0x1B, 0x20, 0x73
        VK_LWIN, VK_RWIN, VK_APPS, VK_SNAPSHOT = 0x5B, 0x5C, 0x5D, 0x2C
        VK_CONTROL, VK_MENU = 0x11, 0x12

        def _cb(nCode: int, wParam: int, lParam: int) -> int:
            if nCode >= 0 and self._active and self._target_hwnd:
                # Strict foreground check: NEVER intercept keys once the remote dialog is closed or unfocused
                if int(user32.GetForegroundWindow()) != self._target_hwnd:
                    self._win_held = False
                    return int(user32.CallNextHookEx(None, nCode, wParam, lParam))

                info = ctypes.cast(lParam, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
                vk = int(info.vkCode)
                scan = int(info.scanCode) & 0xFF
                extended = bool(info.flags & 0x01)
                is_up = wParam in (WM_KEYUP, WM_SYSKEYUP)
                alt_down = bool(info.flags & 0x20) or bool(user32.GetAsyncKeyState(VK_MENU) & 0x8000)
                ctrl_down = bool(user32.GetAsyncKeyState(VK_CONTROL) & 0x8000)

                if vk in (VK_LWIN, VK_RWIN):
                    self._win_held = not is_up
                    self._bridge.key_event.emit(
                        {
                            "event": "key_up" if is_up else "key_down",
                            "vk": vk,
                            "scan": scan,
                            "extended": extended,
                        }
                    )
                    return 1

                should_intercept = (
                    vk in (VK_APPS, VK_SNAPSHOT)
                    or (alt_down and vk in (VK_TAB, VK_ESCAPE, VK_SPACE, VK_F4))
                    or (ctrl_down and vk == VK_ESCAPE)
                    or self._win_held
                )
                if should_intercept:
                    self._bridge.key_event.emit(
                        {
                            "event": "key_up" if is_up else "key_down",
                            "vk": vk,
                            "scan": scan,
                            "extended": extended,
                        }
                    )
                    return 1
            return int(user32.CallNextHookEx(None, nCode, wParam, lParam))

        self._proc = HOOKPROC(_cb)
        hook = user32.SetWindowsHookExW(13, self._proc, None, 0)  # WH_KEYBOARD_LL
        self._ready.set()
        try:
            while self._active and user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
                user32.TranslateMessage(ctypes.byref(msg))
                user32.DispatchMessageW(ctypes.byref(msg))
        finally:
            self._win_held = False
            if hook:
                user32.UnhookWindowsHookEx(hook)
            self._proc = None


class RemoteScreenCanvas(QLabel):
    """Displays student's screen and forwards mouse/keyboard events when control is active."""

    def __init__(self, on_input: Callable[[dict[str, Any]], None], parent=None) -> None:
        super().__init__(parent)
        self._on_input = on_input
        self._control_enabled = False
        self._pointer_enabled = False
        self._pointer_color = "#FF2E93"
        self._pointer_label = "Препод"
        self._draw_enabled = False
        self._draw_tool = "freehand"
        self._draw_color = "#FF2E93"
        self._draw_width = 5
        self._draw_fade = 2.0
        self._active_stroke_id: str | None = None
        self._pressed_vks: set[int] = set()
        self._monitor_index = 1
        self._fast_render = True
        self._source_pixmap: QPixmap | None = None
        self._image_rect = QRect()
        self._last_move_ts = 0.0

        self.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Expanding)
        self.setMinimumSize(780, 450)
        self.setStyleSheet(
            "background-color: #050811; "
            "border: 1px solid rgba(255, 255, 255, 0.12); "
            "border-radius: 14px; "
            "color: #8B9BB4; "
            "font-size: 13px;"
        )
        self.setText("Ожидание HD-видеопотока от компьютера ученика...")
        self.setMouseTracking(True)
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)

    def set_monitor_index(self, monitor_index: int) -> None:
        self._monitor_index = int(monitor_index)

    def keyboard_active(self) -> bool:
        return self._control_enabled or self._pointer_enabled

    def release_all_keys(self) -> None:
        if self._pressed_vks:
            for vk in list(self._pressed_vks):
                self._on_input({"event": "key_up", "vk": vk})
            self._pressed_vks.clear()
        self._on_input({"event": "release_keys"})

    def set_control_enabled(self, enabled: bool) -> None:
        if not enabled and self._control_enabled:
            self.release_all_keys()
        self._control_enabled = enabled
        if enabled:
            self._pointer_enabled = False
            self._draw_enabled = False
            self._active_stroke_id = None
        self._refresh_cursor()
        if enabled:
            self.setFocus()

    def set_pointer_appearance(self, color: str, label: str) -> None:
        self._pointer_color = color or "#FF2E93"
        self._pointer_label = label

    def set_pointer_enabled(self, enabled: bool) -> None:
        if not enabled and self._pointer_enabled:
            self.release_all_keys()
        self._pointer_enabled = enabled
        if enabled:
            self._control_enabled = False
            self._draw_enabled = False
            self._active_stroke_id = None
            self.setFocus()
        self._refresh_cursor()

    def set_draw_enabled(self, enabled: bool) -> None:
        if enabled and self.keyboard_active():
            self.release_all_keys()
        self._draw_enabled = enabled
        if enabled:
            self._control_enabled = False
            self._pointer_enabled = False
        else:
            self._active_stroke_id = None
        self._refresh_cursor()

    def set_draw_options(self, tool: str, color: str, width: int, fade: float) -> None:
        self._draw_tool = tool
        self._draw_color = color
        self._draw_width = int(width)
        self._draw_fade = float(fade)

    def _refresh_cursor(self) -> None:
        if self._control_enabled or self._draw_enabled:
            self.setCursor(Qt.CursorShape.CrossCursor)
        elif self._pointer_enabled:
            self.setCursor(Qt.CursorShape.PointingHandCursor)
        else:
            self.setCursor(Qt.CursorShape.ArrowCursor)

    def update_frame(self, jpeg_bytes: bytes) -> None:
        pm = QPixmap()
        if pm.loadFromData(jpeg_bytes, "JPG"):
            self._source_pixmap = pm
            self._render_scaled()

    def resizeEvent(self, event) -> None:
        super().resizeEvent(event)
        self._render_scaled()

    def set_fast_render(self, fast: bool) -> None:
        self._fast_render = bool(fast)

    def _render_scaled(self) -> None:
        if self._source_pixmap is None or self._source_pixmap.isNull():
            return
        mode = (
            Qt.TransformationMode.FastTransformation
            if self._fast_render
            else Qt.TransformationMode.SmoothTransformation
        )
        scaled = self._source_pixmap.scaled(
            self.size(),
            Qt.AspectRatioMode.KeepAspectRatio,
            mode,
        )
        x = (self.width() - scaled.width()) // 2
        y = (self.height() - scaled.height()) // 2
        self._image_rect = QRect(x, y, scaled.width(), scaled.height())
        self.setPixmap(scaled)

    def _map_pos(self, pos) -> tuple[float, float] | None:
        if self._image_rect.isEmpty():
            return None
        px = pos.x()
        py = pos.y()
        if not self._image_rect.contains(int(px), int(py)):
            return None
        nx = (px - self._image_rect.x()) / max(1, self._image_rect.width())
        ny = (py - self._image_rect.y()) / max(1, self._image_rect.height())
        return max(0.0, min(1.0, nx)), max(0.0, min(1.0, ny))

    @staticmethod
    def _qt_button_name(btn: Qt.MouseButton) -> str | None:
        if btn == Qt.MouseButton.LeftButton:
            return "left"
        if btn == Qt.MouseButton.RightButton:
            return "right"
        if btn == Qt.MouseButton.MiddleButton:
            return "middle"
        return None

    def mouseMoveEvent(self, event: QMouseEvent) -> None:
        if not self._control_enabled and not self._pointer_enabled and not self._draw_enabled:
            return
        now = time.monotonic()
        if now - self._last_move_ts < 0.014:
            return
        coords = self._map_pos(event.position())
        if coords is not None:
            self._last_move_ts = now
            if self._draw_enabled:
                if self._active_stroke_id and (event.buttons() & Qt.MouseButton.LeftButton):
                    self._on_input(
                        {
                            "event": "draw_move",
                            "stroke_id": self._active_stroke_id,
                            "x": coords[0],
                            "y": coords[1],
                            "monitor": self._monitor_index,
                        }
                    )
            elif self._control_enabled:
                self._on_input(
                    {"event": "mouse_move", "x": coords[0], "y": coords[1], "monitor": self._monitor_index}
                )
            else:
                # Move the separate customizable Teacher cursor without disturbing the student's cursor
                self._on_input(
                    {
                        "event": "pointer_move",
                        "x": coords[0],
                        "y": coords[1],
                        "monitor": self._monitor_index,
                        "color": self._pointer_color,
                        "label": self._pointer_label,
                    }
                )
                # While holding a mouse button (drag/select), also move the real drag point
                if event.buttons() != Qt.MouseButton.NoButton:
                    self._on_input(
                        {"event": "mouse_move", "x": coords[0], "y": coords[1], "monitor": self._monitor_index}
                    )

    def mousePressEvent(self, event: QMouseEvent) -> None:
        self.setFocus()
        if self._draw_enabled:
            if event.button() == Qt.MouseButton.LeftButton:
                coords = self._map_pos(event.position())
                if coords is not None:
                    self._active_stroke_id = uuid.uuid4().hex[:12]
                    self._on_input(
                        {
                            "event": "draw_start",
                            "stroke_id": self._active_stroke_id,
                            "tool": self._draw_tool,
                            "color": self._draw_color,
                            "width": self._draw_width,
                            "fade": self._draw_fade,
                            "x": coords[0],
                            "y": coords[1],
                            "monitor": self._monitor_index,
                        }
                    )
            return
        if self._pointer_enabled:
            coords = self._map_pos(event.position())
            btn = self._qt_button_name(event.button())
            if coords is not None:
                self._on_input(
                    {
                        "event": "pointer_click",
                        "x": coords[0],
                        "y": coords[1],
                        "monitor": self._monitor_index,
                        "color": self._pointer_color,
                        "label": self._pointer_label,
                    }
                )
                if btn:
                    self._on_input(
                        {
                            "event": "mouse_down",
                            "button": btn,
                            "x": coords[0],
                            "y": coords[1],
                            "monitor": self._monitor_index,
                            "restore_cursor": True,
                        }
                    )
            return
        if not self._control_enabled:
            return
        coords = self._map_pos(event.position())
        btn = self._qt_button_name(event.button())
        if coords is not None and btn:
            self._on_input(
                {
                    "event": "mouse_down",
                    "button": btn,
                    "x": coords[0],
                    "y": coords[1],
                    "monitor": self._monitor_index,
                }
            )

    def mouseReleaseEvent(self, event: QMouseEvent) -> None:
        if self._draw_enabled:
            if self._active_stroke_id and event.button() == Qt.MouseButton.LeftButton:
                coords = self._map_pos(event.position()) or (0.0, 0.0)
                self._on_input(
                    {
                        "event": "draw_end",
                        "stroke_id": self._active_stroke_id,
                        "x": coords[0],
                        "y": coords[1],
                        "monitor": self._monitor_index,
                    }
                )
                self._active_stroke_id = None
            return
        if not self._control_enabled and not self._pointer_enabled:
            return
        coords = self._map_pos(event.position())
        btn = self._qt_button_name(event.button())
        if coords is not None and btn:
            payload: dict[str, Any] = {
                "event": "mouse_up",
                "button": btn,
                "x": coords[0],
                "y": coords[1],
                "monitor": self._monitor_index,
            }
            if self._pointer_enabled:
                payload["restore_cursor"] = True
            self._on_input(payload)

    def wheelEvent(self, event: QWheelEvent) -> None:
        if not self._control_enabled and not self._pointer_enabled:
            return
        delta = event.angleDelta().y()
        if delta != 0:
            if self._pointer_enabled:
                coords = self._map_pos(event.position())
                if coords is not None:
                    self._on_input(
                        {
                            "event": "mouse_wheel",
                            "delta": int(delta),
                            "x": coords[0],
                            "y": coords[1],
                            "monitor": self._monitor_index,
                            "restore_cursor": True,
                        }
                    )
                    return
            self._on_input({"event": "mouse_wheel", "delta": int(delta)})

    def focusNextPrevChild(self, next_child: bool) -> bool:
        if self.keyboard_active():
            return False
        return super().focusNextPrevChild(next_child)

    def focusOutEvent(self, event) -> None:
        if self.keyboard_active():
            self.release_all_keys()
        super().focusOutEvent(event)

    def event(self, ev) -> bool:
        if ev.type() == QEvent.Type.ShortcutOverride and self.keyboard_active():
            ev.accept()
            return True
        return super().event(ev)

    @staticmethod
    def _resolve_win32_vk(event: QKeyEvent) -> tuple[int, int, bool]:
        """Resolve (vk, scan, extended) using native Windows virtual key so shortcuts work on ANY keyboard layout."""
        qt_key = int(event.key())
        native_vk = int(event.nativeVirtualKey())
        raw_scan = int(event.nativeScanCode())
        scan = raw_scan & 0xFF
        extended = bool((raw_scan >> 8) & 0x01)

        if 0 < native_vk <= 0xFE:
            return native_vk, scan, extended
        if qt_key in QT_KEY_TO_VK:
            return QT_KEY_TO_VK[qt_key], scan, extended
        if 0x20 <= qt_key <= 0x7E:
            return qt_key, scan, extended
        return 0, scan, extended

    def handle_key_press(self, event: QKeyEvent) -> bool:
        if not self.keyboard_active():
            return False

        qt_key = int(event.key())
        mods = event.modifiers()
        has_shortcut_mod = bool(
            mods
            & (
                Qt.KeyboardModifier.ControlModifier
                | Qt.KeyboardModifier.AltModifier
                | Qt.KeyboardModifier.MetaModifier
            )
        )
        vk, scan, extended = self._resolve_win32_vk(event)

        # 1. Special/control keys (Tab, Esc, Enter, Arrows, F1-F12, Shift, Ctrl, Alt, Win, Space, etc.)
        if qt_key in QT_KEY_TO_VK:
            target_vk = vk if vk > 0 else QT_KEY_TO_VK[qt_key]
            self._pressed_vks.add(target_vk)
            self._on_input({"event": "key_down", "vk": target_vk, "scan": scan, "extended": extended})
            event.accept()
            return True

        # 2. Any Ctrl / Alt / Win combination -> ALWAYS send physical Win32 VK (works on Russian & English layouts!)
        if has_shortcut_mod and 0 < vk <= 0xFE:
            self._pressed_vks.add(vk)
            self._on_input({"event": "key_down", "vk": vk, "scan": scan, "extended": extended})
            event.accept()
            return True

        # 3. Non-ASCII printable characters (Cyrillic, etc.) -> Unicode SendInput so layout mismatches never garble text
        text = event.text()
        if text and text.isprintable() and any(ord(ch) > 127 for ch in text):
            self._on_input({"event": "key_text", "text": text})
            event.accept()
            return True

        # 4. Physical VK + scan code for ASCII keys & hotkeys (works in Blender, Unity, games, VS Code, browsers)
        if 0 < vk <= 0xFE:
            self._pressed_vks.add(vk)
            self._on_input({"event": "key_down", "vk": vk, "scan": scan, "extended": extended})
            event.accept()
            return True

        if text and text.isprintable():
            self._on_input({"event": "key_text", "text": text})
            event.accept()
            return True
        return False

    def handle_key_release(self, event: QKeyEvent) -> bool:
        if not self.keyboard_active():
            return False
        qt_key = int(event.key())
        vk, scan, extended = self._resolve_win32_vk(event)
        target_vk = vk if vk > 0 else QT_KEY_TO_VK.get(qt_key, 0)
        if target_vk > 0 and (target_vk in self._pressed_vks or qt_key in QT_KEY_TO_VK):
            self._pressed_vks.discard(target_vk)
            self._on_input({"event": "key_up", "vk": target_vk, "scan": scan, "extended": extended})
            event.accept()
            return True
        return False

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if not self.handle_key_press(event):
            super().keyPressEvent(event)

    def keyReleaseEvent(self, event: QKeyEvent) -> None:
        if not self.handle_key_release(event):
            super().keyReleaseEvent(event)


class RemoteControlDialog(LiquidDialog):
    """Live HD viewer, multi-monitor switcher, and interactive remote control window."""

    def __init__(self, server: TeacherServer, session: StudentSession, parent=None) -> None:
        super().__init__(parent)
        self.server = server
        self._session = session
        self.client_id = session.client_id
        self.setWindowFlags(
            Qt.WindowType.Window
            | Qt.WindowType.WindowMinimizeButtonHint
            | Qt.WindowType.WindowMaximizeButtonHint
            | Qt.WindowType.WindowCloseButtonHint
        )
        self.setWindowIcon(make_app_icon("teacher"))
        self.setWindowTitle(f"Управление ПК — {session.label} ({session.ip})")
        self.resize(1280, 760)

        tokens = get_tokens()
        layout = QVBoxLayout(self)
        layout.setContentsMargins(16, 14, 16, 12)
        layout.setSpacing(10)

        # Floating Liquid Glass HUD Top Bar
        hud_frame = GlassFrame(variant="bar", radius=16)
        bar = QHBoxLayout(hud_frame)
        bar.setContentsMargins(14, 9, 14, 9)
        bar.setSpacing(8)

        # Workstation badge (label + IP pill)
        ws_title = QLabel(session.label)
        ws_title.setStyleSheet("font-weight: 700; font-size: 13px;")
        ws_ip = QLabel(session.ip)
        ws_ip.setObjectName("AccentBadge")
        bar.addWidget(ws_title)
        bar.addWidget(ws_ip)
        bar.addSpacing(4)

        # Interactive remote control toggle
        self.control_btn = QPushButton("Управление: ВЫКЛ")
        self.control_btn.setCheckable(True)
        self.control_btn.setIcon(make_icon("remote", size=15))
        self.control_btn.setIconSize(QSize(15, 15))
        self.control_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.control_btn.toggled.connect(self._toggle_control)
        bar.addWidget(self.control_btn)

        # Exclusive control takeover (blocks student's physical mouse & keyboard)
        self.takeover_btn = QPushButton("Взять на себя")
        self.takeover_btn.setCheckable(True)
        self.takeover_btn.setIcon(make_icon("shield", size=15))
        self.takeover_btn.setIconSize(QSize(15, 15))
        self.takeover_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.takeover_btn.setToolTip(
            "Перехватить управление на себя: мышь и клавиатура ученика блокируются, чтобы он не мешал"
        )
        self.takeover_btn.toggled.connect(self._toggle_takeover)
        bar.addWidget(self.takeover_btn)

        # Separate customizable Teacher pointer overlay (student keeps their normal Windows cursor)
        ptr_col = self.server.config.pointer_color or "#FF2E93"
        self.pointer_btn = QPushButton("Показать на ПК")
        self.pointer_btn.setCheckable(True)
        self.pointer_btn.setIcon(make_icon("cast", ptr_col, 15))
        self.pointer_btn.setIconSize(QSize(15, 15))
        self.pointer_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.pointer_btn.setToolTip(
            "Курсор преподавателя с подписью + клики, скролл и клавиатура (базовый курсор ученика остаётся свободным)"
        )
        self.pointer_btn.toggled.connect(self._toggle_pointer)
        bar.addWidget(self.pointer_btn)

        # On-screen drawing / annotation mode with smooth tail-fade
        self.draw_btn = QPushButton("Рисовать")
        self.draw_btn.setCheckable(True)
        self.draw_btn.setIcon(make_icon("bolt", "#FF9F0A", 15))
        self.draw_btn.setIconSize(QSize(15, 15))
        self.draw_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.draw_btn.setToolTip(
            "Рисовать поверх экрана ученика (линия плавно исчезает с конца, квадраты/круги/стрелки)"
        )
        self.draw_btn.toggled.connect(self._toggle_draw)
        bar.addWidget(self.draw_btn)

        # Compact Monitor selector
        self.monitor_combo = QComboBox()
        self.monitor_combo.setMinimumWidth(165)
        self.monitor_combo.setToolTip("Выбор монитора ученика")
        monitors = session.monitors or [
            {"index": 1, "name": f"Монитор 1 ({session.screen_width}×{session.screen_height})"}
        ]
        self._monitor_count = len(monitors)
        for mon in monitors:
            idx = int(mon.get("index", 1))
            name = str(mon.get("name") or f"Монитор {idx}")
            self.monitor_combo.addItem(name, idx)
        if len(monitors) > 1:
            self.monitor_combo.addItem("Все мониторы сразу", 0)
        cur_idx = self.monitor_combo.findData(session.active_monitor)
        if cur_idx >= 0:
            self.monitor_combo.setCurrentIndex(cur_idx)
        self.monitor_combo.currentIndexChanged.connect(self._apply_stream_settings)
        bar.addWidget(self.monitor_combo)

        # Compact Quality selector (up to 60 FPS)
        self.quality_combo = QComboBox()
        self.quality_combo.setMinimumWidth(210)
        self.quality_combo.setToolTip("Качество и частота видеопотока (до 60 FPS)")
        for label, w, q, fps, fast in QUALITY_PRESETS:
            self.quality_combo.addItem(label, (w, q, fps, fast))
        self.quality_combo.currentIndexChanged.connect(self._apply_stream_settings)
        bar.addWidget(self.quality_combo)

        bar.addStretch()

        # Right side uncluttered controls
        self.fullscreen_btn = QPushButton("Во весь экран")
        self.fullscreen_btn.setCheckable(True)
        self.fullscreen_btn.setIcon(make_icon("maximize", size=15))
        self.fullscreen_btn.setIconSize(QSize(15, 15))
        self.fullscreen_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.fullscreen_btn.toggled.connect(self._toggle_fullscreen)

        lock_btn = QPushButton("Блок экрана")
        lock_btn.setProperty("accent", "warning")
        lock_btn.setIcon(make_icon("lock", tokens.danger, 15))
        lock_btn.setIconSize(QSize(15, 15))
        lock_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        lock_btn.clicked.connect(
            lambda: asyncio.create_task(self.server.lock_screen(self.client_id))
        )

        unlock_btn = QPushButton("Разблок")
        unlock_btn.setIcon(make_icon("unlock", size=15))
        unlock_btn.setIconSize(QSize(15, 15))
        unlock_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        unlock_btn.clicked.connect(
            lambda: asyncio.create_task(self.server.unlock_screen(self.client_id))
        )

        power_btn = QPushButton("Питание ▾")
        power_btn.setProperty("accent", "danger")
        power_btn.setIcon(make_icon("power", "#FFFFFF", 15))
        power_btn.setIconSize(QSize(15, 15))
        power_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        power_btn.setMenu(self._build_power_menu())

        bar.addWidget(self.fullscreen_btn)
        bar.addWidget(lock_btn)
        bar.addWidget(unlock_btn)
        bar.addWidget(power_btn)
        layout.addWidget(hud_frame)

        # Collapsible Drawing Toolbar (shown only while Drawing mode is active)
        self._draw_color = self.server.config.draw_color or "#FF2E93"
        self.draw_bar_frame = GlassFrame(variant="bar", radius=14)
        dbar = QHBoxLayout(self.draw_bar_frame)
        dbar.setContentsMargins(14, 7, 14, 7)
        dbar.setSpacing(8)

        dbar.addWidget(QLabel("Инструмент:"))
        self.draw_tool_combo = QComboBox()
        self.draw_tool_combo.addItem("Карандаш (плавный хвост)", "freehand")
        self.draw_tool_combo.addItem("Стрелка", "arrow")
        self.draw_tool_combo.addItem("Прямоугольник", "rect")
        self.draw_tool_combo.addItem("Круг / Овал", "ellipse")
        self.draw_tool_combo.addItem("Прямая линия", "line")
        self.draw_tool_combo.currentIndexChanged.connect(self._sync_draw_options)
        dbar.addWidget(self.draw_tool_combo)

        self.draw_color_btn = QPushButton("Цвет")
        self.draw_color_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.draw_color_btn.setFixedHeight(30)
        self.draw_color_btn.clicked.connect(self._pick_draw_color)
        dbar.addWidget(self.draw_color_btn)

        for hex_col in ("#FF2E93", "#FF453A", "#FF9F0A", "#30D158", "#0A84FF", "#FFFFFF"):
            sw = QPushButton()
            sw.setFixedSize(20, 20)
            sw.setCursor(Qt.CursorShape.PointingHandCursor)
            sw.setToolTip(hex_col)
            sw.setStyleSheet(
                f"QPushButton {{ background: {hex_col}; border: 2px solid rgba(255,255,255,0.65); "
                "border-radius: 10px; padding: 0px; }}"
            )
            sw.clicked.connect(lambda _c=False, c=hex_col: self._set_draw_color(c))
            dbar.addWidget(sw)

        dbar.addSpacing(4)
        dbar.addWidget(QLabel("Толщина:"))
        self.draw_width_spin = QSpinBox()
        self.draw_width_spin.setRange(2, 16)
        self.draw_width_spin.setSuffix(" px")
        self.draw_width_spin.setValue(int(self.server.config.draw_width))
        self.draw_width_spin.valueChanged.connect(self._sync_draw_options)
        dbar.addWidget(self.draw_width_spin)

        dbar.addWidget(QLabel("Исчезает за:"))
        self.draw_fade_spin = QDoubleSpinBox()
        self.draw_fade_spin.setRange(0.5, 15.0)
        self.draw_fade_spin.setSingleStep(0.5)
        self.draw_fade_spin.setSuffix(" с")
        self.draw_fade_spin.setValue(float(self.server.config.draw_fade_seconds))
        self.draw_fade_spin.valueChanged.connect(self._sync_draw_options)
        dbar.addWidget(self.draw_fade_spin)

        dbar.addStretch()
        clear_draw_btn = QPushButton("Очистить")
        clear_draw_btn.setIcon(make_icon("trash", tokens.danger, 14))
        clear_draw_btn.setIconSize(QSize(14, 14))
        clear_draw_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        clear_draw_btn.clicked.connect(lambda: self._send_input({"event": "draw_clear"}))
        dbar.addWidget(clear_draw_btn)

        self.draw_bar_frame.setVisible(False)
        layout.addWidget(self.draw_bar_frame)

        # Deep rounded viewport canvas
        self.canvas = RemoteScreenCanvas(self._send_input)
        self.canvas.set_monitor_index(int(self.monitor_combo.currentData() or 1))
        self.canvas.set_pointer_appearance(
            self.server.config.pointer_color or "#FF2E93",
            self.server.config.pointer_label,
        )
        self._refresh_draw_color_btn()
        self._sync_draw_options()
        layout.addWidget(self.canvas, stretch=1)

        # Subtle telemetry footer
        self.info_label = QLabel()
        self.info_label.setObjectName("MutedLabel")
        self._update_footer_label(False)
        layout.addWidget(self.info_label)

        # Prevent top HUD buttons from stealing keyboard focus away from remote control
        for btn in (
            self.control_btn,
            self.takeover_btn,
            self.pointer_btn,
            self.draw_btn,
            self.fullscreen_btn,
            lock_btn,
            unlock_btn,
            power_btn,
        ):
            btn.setFocusPolicy(Qt.FocusPolicy.NoFocus)

        self._closed = False
        self._sys_key_hook = _TeacherSystemKeyHook(self._send_input)
        self._apply_stream_settings()

    def _sync_system_key_hook(self) -> None:
        want = (
            not self._closed
            and self.isVisible()
            and self.isActiveWindow()
            and self.canvas.keyboard_active()
        )
        hwnd = int(self.winId()) if want else 0
        self._sys_key_hook.set_active(want, target_hwnd=hwnd)

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if self.canvas.keyboard_active() and self.canvas.handle_key_press(event):
            return
        super().keyPressEvent(event)

    def keyReleaseEvent(self, event: QKeyEvent) -> None:
        if self.canvas.keyboard_active() and self.canvas.handle_key_release(event):
            return
        super().keyReleaseEvent(event)

    def changeEvent(self, event) -> None:
        if event.type() == QEvent.Type.ActivationChange:
            self._sync_system_key_hook()
            if not self.isActiveWindow() and self.canvas.keyboard_active():
                self.canvas.release_all_keys()
        super().changeEvent(event)

    def _build_power_menu(self) -> QMenu:
        menu = QMenu(self)
        act_lock = QAction(make_icon("lock", size=15), "Заблокировать Windows", self)
        act_lock.triggered.connect(
            lambda: self._confirm_power("lock_os", "Заблокировать сеанс Windows на этом ПК?")
        )

        act_reboot = QAction(make_icon("refresh", size=15), "Перезагрузить ПК", self)
        act_reboot.triggered.connect(
            lambda: self._confirm_power("reboot", "Перезагрузить этот компьютер?")
        )

        act_shutdown = QAction(make_icon("power", get_tokens().danger, 15), "Выключить ПК", self)
        act_shutdown.triggered.connect(
            lambda: self._confirm_power("shutdown", "Выключить этот компьютер?")
        )

        menu.addAction(act_lock)
        menu.addAction(act_reboot)
        menu.addSeparator()
        menu.addAction(act_shutdown)
        return menu

    def _update_footer_label(self, control_active: bool) -> None:
        if self.takeover_btn.isChecked():
            mode_str = "ПЕРЕХВАТ УПРАВЛЕНИЯ (мышь и клавиатура ученика заблокированы)"
        elif control_active:
            mode_str = "Ввод мыши и клавиатуры АКТИВЕН (совместно с учеником)"
        elif self.draw_btn.isChecked():
            mode_str = (
                f"РИСОВАНИЕ НА ЭКРАНЕ (линия плавно исчезает с конца за {self.draw_fade_spin.value():.1f} с)"
            )
        elif self.pointer_btn.isChecked():
            mode_str = "ПОКАЗ + УПРАВЛЕНИЕ (курсор преподавателя • клики/клавиатура работают • курсор ученика свободен)"
        else:
            mode_str = "Режим наблюдения (включите «Управление», «Взять на себя», «Показать на ПК» или «Рисовать»)"
        ver_txt = f"v{self._session.app_version}" if self._session.app_version else "≤3.4.2"
        self.info_label.setText(
            f"ПК: {self._session.hostname}  •  Пользователь: {self._session.username}  •  "
            f"IP: {self._session.ip}  •  Агент: {ver_txt}  •  Мониторов: {self._monitor_count}  •  {mode_str}"
        )

    def _apply_stream_settings(self) -> None:
        mon_idx = int(
            self.monitor_combo.currentData() if self.monitor_combo.currentData() is not None else 1
        )
        preset = self.quality_combo.currentData()
        if preset:
            width, quality, fps, fast = preset
        else:
            width = self.server.config.live_width
            quality = self.server.config.live_quality
            fps = self.server.config.live_fps
            fast = fps >= 24.0

        self.canvas.set_monitor_index(mon_idx)
        self.canvas.set_fast_render(fast)
        if self.canvas.keyboard_active():
            self.canvas.setFocus()
        asyncio.create_task(
            self.server.set_screen_mode(
                self.client_id,
                ScreenMode.LIVE,
                fps=fps,
                width=width,
                quality=quality,
                monitor=mon_idx,
                fast=fast,
            )
        )

    def _toggle_fullscreen(self, checked: bool) -> None:
        if checked:
            self.fullscreen_btn.setText("Оконный режим")
            self.showFullScreen()
        else:
            self.fullscreen_btn.setText("Во весь экран")
            self.showMaximized()

    def _toggle_control(self, checked: bool) -> None:
        if checked and self.pointer_btn.isChecked():
            self.pointer_btn.setChecked(False)
        if checked and self.draw_btn.isChecked():
            self.draw_btn.setChecked(False)
        if not checked and self.takeover_btn.isChecked():
            self.takeover_btn.setChecked(False)

        self.canvas.set_control_enabled(checked)
        if checked:
            self.control_btn.setText("Управление: ВКЛ")
            self.control_btn.setProperty("accent", "success")
            self.control_btn.setIcon(make_icon("remote", "#FFFFFF", 15))
        else:
            self.control_btn.setText("Управление: ВЫКЛ")
            self.control_btn.setProperty("accent", "")
            self.control_btn.setIcon(make_icon("remote", size=15))
        self.control_btn.style().unpolish(self.control_btn)
        self.control_btn.style().polish(self.control_btn)
        self._sync_system_key_hook()
        self._update_footer_label(checked)

    def _toggle_takeover(self, checked: bool) -> None:
        if checked:
            if self.pointer_btn.isChecked():
                self.pointer_btn.setChecked(False)
            if self.draw_btn.isChecked():
                self.draw_btn.setChecked(False)
            if not self.control_btn.isChecked():
                self.control_btn.setChecked(True)
            self.takeover_btn.setText("Взято на себя")
            self.takeover_btn.setProperty("accent", "danger")
            self.takeover_btn.setIcon(make_icon("shield", "#FFFFFF", 15))
            self._send_input({"event": "input_block", "enabled": True})
        else:
            self.takeover_btn.setText("Взять на себя")
            self.takeover_btn.setProperty("accent", "")
            self.takeover_btn.setIcon(make_icon("shield", size=15))
            self._send_input({"event": "input_block", "enabled": False})
        self.takeover_btn.style().unpolish(self.takeover_btn)
        self.takeover_btn.style().polish(self.takeover_btn)
        self._update_footer_label(self.control_btn.isChecked())

    def _toggle_pointer(self, checked: bool) -> None:
        ptr_col = self.server.config.pointer_color or "#FF2E93"
        c = QColor(ptr_col)
        txt = "#000000" if c.lightness() > 165 else "#FFFFFF"
        if checked:
            if self.takeover_btn.isChecked():
                self.takeover_btn.setChecked(False)
            if self.control_btn.isChecked():
                self.control_btn.setChecked(False)
            if self.draw_btn.isChecked():
                self.draw_btn.setChecked(False)
            self.canvas.set_pointer_appearance(ptr_col, self.server.config.pointer_label)
            self.canvas.set_pointer_enabled(True)
            self.pointer_btn.setText("Показ на ПК: ВКЛ")
            self.pointer_btn.setStyleSheet(
                f"QPushButton {{ background-color: {ptr_col}; color: {txt}; "
                f"border: 1px solid {c.lighter(120).name()}; font-weight: 700; }}"
            )
            self.pointer_btn.setIcon(make_icon("cast", txt, 15))
        else:
            self.canvas.set_pointer_enabled(False)
            self.pointer_btn.setText("Показать на ПК")
            self.pointer_btn.setStyleSheet("")
            self.pointer_btn.setIcon(make_icon("cast", ptr_col, 15))
            self._send_input({"event": "pointer_hide"})
        self._sync_system_key_hook()
        self._update_footer_label(self.control_btn.isChecked())

    def _toggle_draw(self, checked: bool) -> None:
        if checked:
            if self.takeover_btn.isChecked():
                self.takeover_btn.setChecked(False)
            if self.control_btn.isChecked():
                self.control_btn.setChecked(False)
            if self.pointer_btn.isChecked():
                self.pointer_btn.setChecked(False)
            self._sync_draw_options()
            self.canvas.set_draw_enabled(True)
            self.draw_bar_frame.setVisible(True)
            self.draw_btn.setText("Рисовать: ВКЛ")
            self.draw_btn.setProperty("accent", "warning")
            self.draw_btn.setIcon(make_icon("bolt", "#FFFFFF", 15))
        else:
            self.canvas.set_draw_enabled(False)
            self.draw_bar_frame.setVisible(False)
            self.draw_btn.setText("Рисовать")
            self.draw_btn.setProperty("accent", "")
            self.draw_btn.setIcon(make_icon("bolt", "#FF9F0A", 15))
        self.draw_btn.style().unpolish(self.draw_btn)
        self.draw_btn.style().polish(self.draw_btn)
        self._update_footer_label(self.control_btn.isChecked())

    def _refresh_draw_color_btn(self) -> None:
        c = QColor(self._draw_color)
        txt = "#000000" if c.lightness() > 165 else "#FFFFFF"
        self.draw_color_btn.setStyleSheet(
            f"QPushButton {{ background-color: {self._draw_color}; color: {txt}; "
            "border: 1px solid rgba(255,255,255,0.45); border-radius: 8px; "
            "padding: 3px 10px; font-weight: 700; }}"
        )

    def _set_draw_color(self, hex_col: str) -> None:
        self._draw_color = hex_col
        self._refresh_draw_color_btn()
        self._sync_draw_options()

    def _pick_draw_color(self) -> None:
        chosen = QColorDialog.getColor(QColor(self._draw_color), self, "Цвет рисования")
        if chosen.isValid():
            self._draw_color = chosen.name()
            self._refresh_draw_color_btn()
            self._sync_draw_options()

    def _sync_draw_options(self) -> None:
        tool = str(self.draw_tool_combo.currentData() or "freehand")
        self.canvas.set_draw_options(
            tool=tool,
            color=self._draw_color,
            width=self.draw_width_spin.value(),
            fade=self.draw_fade_spin.value(),
        )
        if self.draw_btn.isChecked():
            self._update_footer_label(self.control_btn.isChecked())

    def _send_input(self, payload: dict[str, Any]) -> None:
        if self._closed and payload.get("event") not in ("input_block", "pointer_hide", "draw_clear", "release_keys", "key_up"):
            return
        asyncio.create_task(self.server.send_remote_input(self.client_id, payload))

    def _confirm_power(self, action: str, question: str) -> None:
        reply = QMessageBox.question(
            self,
            "Подтверждение действия",
            question,
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
        )
        if reply == QMessageBox.StandardButton.Yes:
            asyncio.create_task(self.server.power_action(self.client_id, action))

    def on_frame(self, jpeg_bytes: bytes) -> None:
        self.canvas.update_frame(jpeg_bytes)

    def _teardown_remote_hooks(self) -> None:
        self._closed = True
        self._sys_key_hook.set_active(False)
        self.canvas.set_control_enabled(False)
        self.canvas.set_pointer_enabled(False)
        self.canvas.set_draw_enabled(False)

    def hideEvent(self, event) -> None:
        self._sys_key_hook.set_active(False)
        super().hideEvent(event)

    def done(self, result: int) -> None:
        self._teardown_remote_hooks()
        super().done(result)

    def closeEvent(self, event) -> None:
        self._teardown_remote_hooks()
        if self.takeover_btn.isChecked():
            self._send_input({"event": "input_block", "enabled": False})
        if self.pointer_btn.isChecked():
            self._send_input({"event": "pointer_hide"})
        if self.draw_btn.isChecked():
            self._send_input({"event": "draw_clear"})
        mode = ScreenMode.THUMB if self.server.config.thumb_fps > 0 else ScreenMode.OFF
        mon_idx = int(
            self.monitor_combo.currentData() if self.monitor_combo.currentData() is not None else 1
        )
        asyncio.create_task(
            self.server.set_screen_mode(
                self.client_id,
                mode,
                fps=max(0.5, self.server.config.thumb_fps),
                width=self.server.config.thumb_width,
                quality=72,
                monitor=mon_idx,
            )
        )
        super().closeEvent(event)
