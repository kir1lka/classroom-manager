"""Native Windows remote mouse and keyboard injection via Win32 SendInput."""

from __future__ import annotations

import ctypes
import logging
import sys
import threading
from ctypes import wintypes
from typing import Any

logger = logging.getLogger("classroom_manager.student.input")

# Unique tag placed in dwExtraInfo for Teacher-injected SendInput events
TEACHER_INPUT_MAGIC = 0x434C524D  # 'CLRM'

WH_KEYBOARD_LL = 13
WH_MOUSE_LL = 14
WM_QUIT = 0x0012
WM_KEYUP = 0x0101
WM_SYSKEYUP = 0x0105
LLMHF_INJECTED = 0x00000001
LLKHF_INJECTED = 0x00000010
VK_SHIFT = 0x10
VK_CONTROL = 0x11
VK_MENU = 0x12
VK_M = 0x4D

INPUT_MOUSE = 0
INPUT_KEYBOARD = 1

MOUSEEVENTF_MOVE = 0x0001
MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004
MOUSEEVENTF_RIGHTDOWN = 0x0008
MOUSEEVENTF_RIGHTUP = 0x0010
MOUSEEVENTF_MIDDLEDOWN = 0x0020
MOUSEEVENTF_MIDDLEUP = 0x0040
MOUSEEVENTF_WHEEL = 0x0800
MOUSEEVENTF_VIRTUALDESK = 0x4000
MOUSEEVENTF_ABSOLUTE = 0x8000

SM_XVIRTUALSCREEN = 76
SM_YVIRTUALSCREEN = 77
SM_CXVIRTUALSCREEN = 78
SM_CYVIRTUALSCREEN = 79

KEYEVENTF_EXTENDEDKEY = 0x0001
KEYEVENTF_KEYUP = 0x0002
KEYEVENTF_UNICODE = 0x0004

# Win32 virtual keys that require KEYEVENTF_EXTENDEDKEY so games, Blender, Unity and Windows apps recognize them
_EXTENDED_VKS: set[int] = {
    0x21, 0x22, 0x23, 0x24,  # PgUp, PgDn, End, Home
    0x25, 0x26, 0x27, 0x28,  # Arrow keys
    0x2C, 0x2D, 0x2E,        # PrintScreen, Insert, Delete
    0x5B, 0x5C, 0x5D,        # LWin, RWin, Apps
    0x6F, 0x90,              # NumDivide, NumLock
    0xA3, 0xA5,              # RControl, RAlt
}

_PRESSED_VKS: set[int] = set()
_PRESSED_LOCK = threading.Lock()

ULONG_PTR = ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [
        ("uMsg", wintypes.DWORD),
        ("wParamL", wintypes.WORD),
        ("wParamH", wintypes.WORD),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [
        ("mi", MOUSEINPUT),
        ("ki", KEYBDINPUT),
        ("hi", HARDWAREINPUT),
    ]


class INPUT(ctypes.Structure):
    _fields_ = [
        ("type", wintypes.DWORD),
        ("union", _INPUT_UNION),
    ]


class MSLLHOOKSTRUCT(ctypes.Structure):
    _fields_ = [
        ("pt", wintypes.POINT),
        ("mouseData", wintypes.DWORD),
        ("flags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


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


class LocalInputBlocker:
    """Blocks physical student mouse & keyboard input while allowing Teacher SendInput events.

    Uses Win32 WH_MOUSE_LL and WH_KEYBOARD_LL on a dedicated message-loop thread.
    Works without Administrator privileges and automatically passes injected Teacher events.
    """

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._active = False
        self._thread: threading.Thread | None = None
        self._thread_id: int = 0
        self._ready = threading.Event()
        self._mouse_proc = None
        self._kbd_proc = None

    @property
    def active(self) -> bool:
        return self._active

    def set_blocked(self, enabled: bool) -> bool:
        with self._lock:
            if enabled:
                if self._active:
                    return True
                self._active = True
                if sys.platform != "win32":
                    return True
                self._ready.clear()
                self._thread = threading.Thread(
                    target=self._hook_loop,
                    name="LocalInputBlocker",
                    daemon=True,
                )
                self._thread.start()
                self._ready.wait(timeout=1.5)
                return True
            else:
                if not self._active:
                    return False
                self._active = False
                if sys.platform == "win32" and self._thread_id:
                    try:
                        ctypes.windll.user32.PostThreadMessageW(self._thread_id, WM_QUIT, 0, 0)
                    except Exception:
                        pass
                t = self._thread
                self._thread = None
                self._thread_id = 0
                if t is not None and t.is_alive():
                    t.join(timeout=1.5)
                return False

    def _hook_loop(self) -> None:
        user32 = ctypes.windll.user32
        kernel32 = ctypes.windll.kernel32
        user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wintypes.HINSTANCE, wintypes.DWORD]
        user32.SetWindowsHookExW.restype = wintypes.HHOOK
        user32.CallNextHookEx.argtypes = [wintypes.HHOOK, ctypes.c_int, wintypes.WPARAM, wintypes.LPARAM]
        user32.CallNextHookEx.restype = LRESULT
        user32.UnhookWindowsHookEx.argtypes = [wintypes.HHOOK]
        user32.UnhookWindowsHookEx.restype = wintypes.BOOL

        self._thread_id = int(kernel32.GetCurrentThreadId())

        def _mouse_cb(nCode: int, wParam: int, lParam: int) -> int:
            if nCode >= 0 and self._active:
                info = ctypes.cast(lParam, ctypes.POINTER(MSLLHOOKSTRUCT)).contents
                if (info.flags & LLMHF_INJECTED) or info.dwExtraInfo == TEACHER_INPUT_MAGIC:
                    return int(user32.CallNextHookEx(None, nCode, wParam, lParam))
                # Block physical student mouse movement, clicks, and scroll
                return 1
            return int(user32.CallNextHookEx(None, nCode, wParam, lParam))

        def _kbd_cb(nCode: int, wParam: int, lParam: int) -> int:
            if nCode >= 0 and self._active:
                info = ctypes.cast(lParam, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
                if (info.flags & LLKHF_INJECTED) or info.dwExtraInfo == TEACHER_INPUT_MAGIC:
                    return int(user32.CallNextHookEx(None, nCode, wParam, lParam))
                # Always allow key releases so no modifier gets stuck
                if wParam in (WM_KEYUP, WM_SYSKEYUP):
                    return int(user32.CallNextHookEx(None, nCode, wParam, lParam))
                # Always allow Ctrl+Alt+Shift+M emergency admin hotkey
                if info.vkCode in (VK_CONTROL, VK_MENU, VK_SHIFT, VK_M):
                    ctrl = bool(user32.GetAsyncKeyState(VK_CONTROL) & 0x8000)
                    alt = bool(user32.GetAsyncKeyState(VK_MENU) & 0x8000)
                    shift = bool(user32.GetAsyncKeyState(VK_SHIFT) & 0x8000)
                    if info.vkCode in (VK_CONTROL, VK_MENU, VK_SHIFT) or (ctrl and alt and shift):
                        return int(user32.CallNextHookEx(None, nCode, wParam, lParam))
                return 1
            return int(user32.CallNextHookEx(None, nCode, wParam, lParam))

        self._mouse_proc = HOOKPROC(_mouse_cb)
        self._kbd_proc = HOOKPROC(_kbd_cb)
        h_mouse = user32.SetWindowsHookExW(WH_MOUSE_LL, self._mouse_proc, None, 0)
        h_kbd = user32.SetWindowsHookExW(WH_KEYBOARD_LL, self._kbd_proc, None, 0)
        self._ready.set()

        msg = wintypes.MSG()
        try:
            while self._active and user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
                user32.TranslateMessage(ctypes.byref(msg))
                user32.DispatchMessageW(ctypes.byref(msg))
        finally:
            if h_mouse:
                user32.UnhookWindowsHookEx(h_mouse)
            if h_kbd:
                user32.UnhookWindowsHookEx(h_kbd)
            self._mouse_proc = None
            self._kbd_proc = None


_LOCAL_BLOCKER = LocalInputBlocker()
_SAVED_CURSOR_POS: tuple[int, int] | None = None


def _get_cursor_pos() -> tuple[int, int] | None:
    if sys.platform != "win32":
        return None
    pt = wintypes.POINT()
    if ctypes.windll.user32.GetCursorPos(ctypes.byref(pt)):
        return int(pt.x), int(pt.y)
    return None


def _set_cursor_pos(x: int, y: int) -> None:
    if sys.platform != "win32":
        return
    try:
        ctypes.windll.user32.SetCursorPos(int(x), int(y))
    except Exception:
        pass


def set_local_input_blocked(enabled: bool) -> bool:
    """Enable or disable blocking of physical student mouse & keyboard input."""
    return _LOCAL_BLOCKER.set_blocked(bool(enabled))


def is_local_input_blocked() -> bool:
    return _LOCAL_BLOCKER.active


def _vk_to_scan(vk: int, provided_scan: int = 0) -> int:
    if provided_scan > 0:
        return int(provided_scan) & 0xFF
    if sys.platform != "win32":
        return 0
    try:
        return int(ctypes.windll.user32.MapVirtualKeyW(int(vk), 0)) & 0xFF
    except Exception:
        return 0


def release_all_pressed_keys() -> None:
    """Release any keys currently held down via remote control to prevent stuck modifiers."""
    if sys.platform != "win32":
        with _PRESSED_LOCK:
            _PRESSED_VKS.clear()
        return
    with _PRESSED_LOCK:
        vks = list(_PRESSED_VKS)
        _PRESSED_VKS.clear()
    if not vks:
        return
    events: list[INPUT] = []
    for vk in vks:
        flags = KEYEVENTF_KEYUP | (KEYEVENTF_EXTENDEDKEY if vk in _EXTENDED_VKS else 0)
        scan = _vk_to_scan(vk)
        events.append(
            INPUT(
                type=INPUT_KEYBOARD,
                union=_INPUT_UNION(ki=KEYBDINPUT(vk, scan, flags, 0, TEACHER_INPUT_MAGIC)),
            )
        )
    _send_input(*events)


def _send_input(*events: INPUT) -> None:
    if sys.platform != "win32" or not events:
        return
    arr = (INPUT * len(events))(*events)
    ctypes.windll.user32.SendInput(len(events), ctypes.byref(arr), ctypes.sizeof(INPUT))


from student_app.handlers.screen_capture import get_monitor_rect


def _norm_coord_on_monitor(nx: float, ny: float, monitor_index: int = 1) -> tuple[int, int]:
    """Map normalized (0..1, 0..1) on the selected monitor to Win32 virtual-desktop 0..65535."""
    cx = max(0.0, min(1.0, float(nx)))
    cy = max(0.0, min(1.0, float(ny)))

    if sys.platform != "win32":
        return int(round(cx * 65535)), int(round(cy * 65535))

    mon_left, mon_top, mon_w, mon_h = get_monitor_rect(monitor_index)
    abs_x = mon_left + cx * max(1, mon_w - 1)
    abs_y = mon_top + cy * max(1, mon_h - 1)

    user32 = ctypes.windll.user32
    v_left = int(user32.GetSystemMetrics(SM_XVIRTUALSCREEN))
    v_top = int(user32.GetSystemMetrics(SM_YVIRTUALSCREEN))
    v_w = max(1, int(user32.GetSystemMetrics(SM_CXVIRTUALSCREEN)))
    v_h = max(1, int(user32.GetSystemMetrics(SM_CYVIRTUALSCREEN)))

    vx = int(round((abs_x - v_left) * 65535.0 / max(1, v_w - 1)))
    vy = int(round((abs_y - v_top) * 65535.0 / max(1, v_h - 1)))
    return max(0, min(65535, vx)), max(0, min(65535, vy))


def handle_remote_input(payload: dict[str, Any]) -> None:
    """Apply a remote mouse or keyboard event received from the Teacher console."""
    global _SAVED_CURSOR_POS
    if sys.platform != "win32":
        return

    event = str(payload.get("event", ""))
    monitor_index = int(payload.get("monitor", 1))
    abs_flags = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK

    if event == "input_block":
        set_local_input_blocked(bool(payload.get("enabled", False)))
        return

    if event == "release_keys":
        release_all_pressed_keys()
        return

    if event == "mouse_move":
        dx, dy = _norm_coord_on_monitor(payload.get("x", 0.0), payload.get("y", 0.0), monitor_index)
        inp = INPUT(
            type=INPUT_MOUSE,
            union=_INPUT_UNION(
                mi=MOUSEINPUT(dx, dy, 0, MOUSEEVENTF_MOVE | abs_flags, 0, TEACHER_INPUT_MAGIC)
            ),
        )
        _send_input(inp)

    elif event in ("mouse_down", "mouse_up"):
        dx, dy = _norm_coord_on_monitor(payload.get("x", 0.0), payload.get("y", 0.0), monitor_index)
        button = str(payload.get("button", "left"))
        down = event == "mouse_down"
        restore_cursor = bool(payload.get("restore_cursor", False))
        flag_map = {
            ("left", True): MOUSEEVENTF_LEFTDOWN,
            ("left", False): MOUSEEVENTF_LEFTUP,
            ("right", True): MOUSEEVENTF_RIGHTDOWN,
            ("right", False): MOUSEEVENTF_RIGHTUP,
            ("middle", True): MOUSEEVENTF_MIDDLEDOWN,
            ("middle", False): MOUSEEVENTF_MIDDLEUP,
        }
        btn_flag = flag_map.get((button, down))
        if btn_flag is None:
            return
        if down and restore_cursor and _SAVED_CURSOR_POS is None:
            _SAVED_CURSOR_POS = _get_cursor_pos()

        move_inp = INPUT(
            type=INPUT_MOUSE,
            union=_INPUT_UNION(
                mi=MOUSEINPUT(dx, dy, 0, MOUSEEVENTF_MOVE | abs_flags, 0, TEACHER_INPUT_MAGIC)
            ),
        )
        btn_inp = INPUT(
            type=INPUT_MOUSE,
            union=_INPUT_UNION(
                mi=MOUSEINPUT(dx, dy, 0, btn_flag | abs_flags, 0, TEACHER_INPUT_MAGIC)
            ),
        )
        _send_input(move_inp, btn_inp)

        if not down and restore_cursor and _SAVED_CURSOR_POS is not None:
            sx, sy = _SAVED_CURSOR_POS
            _SAVED_CURSOR_POS = None
            _set_cursor_pos(sx, sy)

    elif event == "mouse_wheel":
        delta = int(payload.get("delta", 0))
        restore_cursor = bool(payload.get("restore_cursor", False))
        saved = _get_cursor_pos() if restore_cursor and "x" in payload and "y" in payload else None
        if restore_cursor and "x" in payload and "y" in payload:
            dx, dy = _norm_coord_on_monitor(payload.get("x", 0.0), payload.get("y", 0.0), monitor_index)
            move_inp = INPUT(
                type=INPUT_MOUSE,
                union=_INPUT_UNION(
                    mi=MOUSEINPUT(dx, dy, 0, MOUSEEVENTF_MOVE | abs_flags, 0, TEACHER_INPUT_MAGIC)
                ),
            )
            wheel_inp = INPUT(
                type=INPUT_MOUSE,
                union=_INPUT_UNION(
                    mi=MOUSEINPUT(
                        0, 0, ctypes.c_uint32(delta).value, MOUSEEVENTF_WHEEL, 0, TEACHER_INPUT_MAGIC
                    )
                ),
            )
            _send_input(move_inp, wheel_inp)
            if saved is not None:
                _set_cursor_pos(saved[0], saved[1])
        else:
            inp = INPUT(
                type=INPUT_MOUSE,
                union=_INPUT_UNION(
                    mi=MOUSEINPUT(
                        0, 0, ctypes.c_uint32(delta).value, MOUSEEVENTF_WHEEL, 0, TEACHER_INPUT_MAGIC
                    )
                ),
            )
            _send_input(inp)

    elif event in ("key_down", "key_up"):
        vk = int(payload.get("vk", 0))
        if vk <= 0 or vk > 0xFE:
            return
        is_up = event == "key_up"
        is_ext = bool(payload.get("extended", False)) or (vk in _EXTENDED_VKS)
        flags = (KEYEVENTF_KEYUP if is_up else 0) | (KEYEVENTF_EXTENDEDKEY if is_ext else 0)
        scan = _vk_to_scan(vk, int(payload.get("scan", 0)))
        with _PRESSED_LOCK:
            if is_up:
                _PRESSED_VKS.discard(vk)
            else:
                _PRESSED_VKS.add(vk)
        inp = INPUT(
            type=INPUT_KEYBOARD,
            union=_INPUT_UNION(ki=KEYBDINPUT(vk, scan, flags, 0, TEACHER_INPUT_MAGIC)),
        )
        _send_input(inp)

    elif event == "key_text":
        text = str(payload.get("text", ""))
        events: list[INPUT] = []
        for ch in text:
            code = ord(ch)
            events.append(
                INPUT(
                    type=INPUT_KEYBOARD,
                    union=_INPUT_UNION(
                        ki=KEYBDINPUT(0, code, KEYEVENTF_UNICODE, 0, TEACHER_INPUT_MAGIC)
                    ),
                )
            )
            events.append(
                INPUT(
                    type=INPUT_KEYBOARD,
                    union=_INPUT_UNION(
                        ki=KEYBDINPUT(
                            0, code, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP, 0, TEACHER_INPUT_MAGIC
                        )
                    ),
                )
            )
        if events:
            _send_input(*events)
