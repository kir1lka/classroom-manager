"""Click-through transparent customizable Teacher pointer cursor overlay for Student PCs."""

from __future__ import annotations

import ctypes
import sys
import time
from ctypes import wintypes

from PySide6.QtCore import QPointF, QRectF, Qt, QTimer
from PySide6.QtGui import (
    QColor,
    QFont,
    QFontMetrics,
    QGuiApplication,
    QLinearGradient,
    QPainter,
    QPainterPath,
    QPen,
)
from PySide6.QtWidgets import QWidget

from student_app.handlers.screen_capture import get_monitor_rect

# Hotspot offset inside the overlay canvas so ripple rings and label badge are never clipped
_HOTSPOT_X = 44
_HOTSPOT_Y = 38
_CANVAS_W = 250
_CANVAS_H = 132

GWL_EXSTYLE = -20
WS_EX_LAYERED = 0x00080000
WS_EX_TRANSPARENT = 0x00000020
WS_EX_NOACTIVATE = 0x08000000
WS_EX_TOOLWINDOW = 0x00000080

HWND_TOPMOST = wintypes.HWND(-1)
SWP_NOSIZE = 0x0001
SWP_NOACTIVATE = 0x0010
SWP_NOOWNERZORDER = 0x0200


def _set_window_pos_physical(hwnd: int, px: int, py: int) -> bool:
    """Move a Win32 HWND in exact physical desktop pixels (64-bit safe argtypes)."""
    if sys.platform != "win32" or not hwnd:
        return False
    try:
        user32 = ctypes.windll.user32
        user32.SetWindowPos.argtypes = [
            wintypes.HWND,
            wintypes.HWND,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            wintypes.UINT,
        ]
        user32.SetWindowPos.restype = wintypes.BOOL
        ok = user32.SetWindowPos(
            wintypes.HWND(hwnd),
            HWND_TOPMOST,
            int(px),
            int(py),
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
        return bool(ok)
    except Exception:
        return False


def _apply_win32_click_through(widget: QWidget) -> None:
    """Ensure the overlay never intercepts mouse clicks or steals focus on Windows."""
    if sys.platform != "win32":
        return
    try:
        hwnd = int(widget.winId())
        user32 = ctypes.windll.user32
        ex_style = user32.GetWindowLongW(hwnd, GWL_EXSTYLE)
        user32.SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ex_style | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        )
    except Exception:
        pass


def _match_qscreen_for_monitor(monitor_index: int, mon_left: int, mon_top: int, mon_w: int, mon_h: int):
    """Find the exact QScreen corresponding to mss monitor_index and its physical Win32 rect."""
    screens = QGuiApplication.screens()
    if not screens:
        return None
    # 1. Exact origin + physical size match
    for scr in screens:
        dpr = float(scr.devicePixelRatio() or 1.0)
        geo = scr.geometry()
        pw = int(round(geo.width() * dpr))
        ph = int(round(geo.height() * dpr))
        if abs(geo.x() - mon_left) <= 2 and abs(geo.y() - mon_top) <= 2 and abs(pw - mon_w) <= 4 and abs(ph - mon_h) <= 4:
            return scr
    # 2. Match by origin only (covers unusual fractional scaling)
    for scr in screens:
        geo = scr.geometry()
        if abs(geo.x() - mon_left) <= 2 and abs(geo.y() - mon_top) <= 2:
            return scr
    # 3. Direct 1-based index fallback (mss.monitors[1..N] matches display enumeration order)
    if 1 <= monitor_index <= len(screens):
        return screens[monitor_index - 1]
    return screens[0]


def norm_on_monitor_to_logical(nx: float, ny: float, monitor_index: int = 1) -> tuple[int, int]:
    """Map normalized (0..1, 0..1) on monitor_index directly to Qt logical coordinates for QWidget.move()."""
    cx = max(0.0, min(1.0, float(nx)))
    cy = max(0.0, min(1.0, float(ny)))
    mon_left, mon_top, mon_w, mon_h = get_monitor_rect(int(monitor_index))

    if int(monitor_index) != 0:
        scr = _match_qscreen_for_monitor(int(monitor_index), mon_left, mon_top, mon_w, mon_h)
        if scr is not None:
            geo = scr.geometry()
            lx = geo.x() + cx * max(1, geo.width() - 1)
            ly = geo.y() + cy * max(1, geo.height() - 1)
            return int(round(lx)), int(round(ly))

    abs_x = mon_left + cx * max(1, mon_w - 1)
    abs_y = mon_top + cy * max(1, mon_h - 1)
    return physical_to_logical(abs_x, abs_y)


def _find_screen_for_physical_point(abs_x: float, abs_y: float):
    """Find the QScreen containing Win32 physical pixel (abs_x, abs_y) across multi-monitor DPI."""
    screens = QGuiApplication.screens()
    if not screens:
        return None
    # In Qt6 on Windows (Per-Monitor DPI v2), screen.geometry().topLeft() is in native desktop
    # origin coordinates, while width()/height() are logical pixels scaled by devicePixelRatio().
    for scr in screens:
        dpr = float(scr.devicePixelRatio() or 1.0)
        geo = scr.geometry()
        phys_left = float(geo.x())
        phys_top = float(geo.y())
        phys_w = float(geo.width()) * dpr
        phys_h = float(geo.height()) * dpr
        if phys_left <= abs_x < phys_left + phys_w and phys_top <= abs_y < phys_top + phys_h:
            return scr
    # Fallback: match by closest screen center in physical pixels
    best_scr = screens[0]
    best_dist = float("inf")
    for scr in screens:
        dpr = float(scr.devicePixelRatio() or 1.0)
        geo = scr.geometry()
        cx = float(geo.x()) + float(geo.width()) * dpr * 0.5
        cy = float(geo.y()) + float(geo.height()) * dpr * 0.5
        d = (abs_x - cx) ** 2 + (abs_y - cy) ** 2
        if d < best_dist:
            best_dist = d
            best_scr = scr
    return best_scr


def physical_to_logical(abs_x: float, abs_y: float) -> tuple[int, int]:
    """Convert Win32 physical screen pixels to Qt logical coordinates across multi-monitor DPI."""
    scr = _find_screen_for_physical_point(abs_x, abs_y)
    if scr is not None:
        dpr = float(scr.devicePixelRatio() or 1.0)
        geo = scr.geometry()
        lx = geo.x() + (abs_x - float(geo.x())) / dpr
        ly = geo.y() + (abs_y - float(geo.y())) / dpr
        return int(round(lx)), int(round(ly))

    primary = QGuiApplication.primaryScreen()
    dpr = float(primary.devicePixelRatio() or 1.0) if primary is not None else 1.0
    return int(round(abs_x / dpr)), int(round(abs_y / dpr))


class TeacherPointerOverlay(QWidget):
    """Independent customizable Teacher cursor (slightly larger than standard Windows arrow) with label badge.

    Leaves the student's native Windows cursor completely free and usable.
    """

    def __init__(self) -> None:
        super().__init__(None)
        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
            | Qt.WindowType.WindowTransparentForInput
            | Qt.WindowType.WindowDoesNotAcceptFocus
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)
        self.setFixedSize(_CANVAS_W, _CANVAS_H)

        self._active = False
        self._color = QColor("#FF2E93")
        self._label = "Препод"
        self._ripple_start = 0.0
        self._ripple_duration = 0.38
        self._anim_timer = QTimer(self)
        self._anim_timer.setInterval(16)
        self._anim_timer.timeout.connect(self._on_anim_tick)

    def set_appearance(self, color: str | None = None, label: str | None = None) -> None:
        if color:
            c = QColor(str(color))
            if c.isValid():
                self._color = c
        if label is not None:
            self._label = str(label).strip()[:28]

    def move_pointer(
        self,
        nx: float,
        ny: float,
        monitor_index: int = 1,
        color: str | None = None,
        label: str | None = None,
    ) -> None:
        self.set_appearance(color, label)
        lx, ly = norm_on_monitor_to_logical(nx, ny, int(monitor_index))
        target_x = lx - _HOTSPOT_X
        target_y = ly - _HOTSPOT_Y

        # Always move via Qt's own move() so WA_TranslucentBackground / UpdateLayeredWindow
        # stays 100% in sync and NEVER snaps the cursor back to its initial position.
        self.move(target_x, target_y)
        if not self._active or not self.isVisible():
            self._active = True
            self.show()
            _apply_win32_click_through(self)
            self.move(target_x, target_y)
            self.raise_()
        self.update()

    def trigger_click_ripple(
        self,
        nx: float,
        ny: float,
        monitor_index: int = 1,
        color: str | None = None,
        label: str | None = None,
    ) -> None:
        self.move_pointer(nx, ny, monitor_index, color=color, label=label)
        self._ripple_start = time.monotonic()
        if not self._anim_timer.isActive():
            self._anim_timer.start()
        self.update()

    def hide_pointer(self) -> None:
        self._active = False
        self._anim_timer.stop()
        self._ripple_start = 0.0
        self.hide()

    def _on_anim_tick(self) -> None:
        if self._ripple_start <= 0.0:
            self._anim_timer.stop()
            return
        if time.monotonic() - self._ripple_start >= self._ripple_duration:
            self._ripple_start = 0.0
            self._anim_timer.stop()
        self.update()

    def paintEvent(self, _event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        ox = float(_HOTSPOT_X)
        oy = float(_HOTSPOT_Y)
        base = QColor(self._color)
        light = base.lighter(128)
        dark = base.darker(122)

        # Optional click ripple ring around the arrow tip in cursor color
        if self._ripple_start > 0.0:
            progress = (time.monotonic() - self._ripple_start) / self._ripple_duration
            if 0.0 <= progress < 1.0:
                radius = 6.0 + progress * 24.0
                alpha = int((1.0 - progress) * 215)
                ring_col = QColor(base.red(), base.green(), base.blue(), alpha)
                fill_col = QColor(light.red(), light.green(), light.blue(), int(alpha * 0.25))
                painter.setPen(QPen(ring_col, 3.0))
                painter.setBrush(fill_col)
                painter.drawEllipse(QRectF(ox - radius, oy - radius, radius * 2, radius * 2))

        # Slightly larger than standard Windows cursor (~36 px tall, classic sharp arrow)
        arrow = QPainterPath()
        arrow.moveTo(QPointF(ox, oy))
        arrow.lineTo(QPointF(ox, oy + 34.0))
        arrow.lineTo(QPointF(ox + 8.5, oy + 26.5))
        arrow.lineTo(QPointF(ox + 14.2, oy + 38.0))
        arrow.lineTo(QPointF(ox + 19.6, oy + 35.3))
        arrow.lineTo(QPointF(ox + 14.0, oy + 23.8))
        arrow.lineTo(QPointF(ox + 24.5, oy + 23.5))
        arrow.closeSubpath()

        # Soft outer shadow in darkened cursor color
        painter.save()
        painter.translate(1.5, 2.0)
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QColor(dark.red(), dark.green(), dark.blue(), 105))
        painter.drawPath(arrow)
        painter.restore()

        # Vibrant gradient fill with crisp white outline
        grad = QLinearGradient(ox, oy, ox + 22.0, oy + 36.0)
        grad.setColorAt(0.0, light)
        grad.setColorAt(0.55, base)
        grad.setColorAt(1.0, dark)

        outline = QPen(QColor("#FFFFFF"), 2.3)
        outline.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
        painter.setPen(outline)
        painter.setBrush(grad)
        painter.drawPath(arrow)

        # Label pill right underneath the cursor, styled in the same cursor color
        if self._label:
            font = QFont("Segoe UI", 9)
            font.setBold(True)
            painter.setFont(font)
            fm = QFontMetrics(font)
            text_w = fm.horizontalAdvance(self._label)
            text_h = fm.height()

            pad_x = 9.0
            pad_y = 3.0
            pill_w = min(float(_CANVAS_W - 10) - (ox + 4.0), text_w + pad_x * 2)
            pill_h = text_h + pad_y * 2
            pill_rect = QRectF(ox + 4.0, oy + 41.0, max(28.0, pill_w), pill_h)

            pill_path = QPainterPath()
            pill_path.addRoundedRect(pill_rect, pill_h * 0.5, pill_h * 0.5)

            painter.setPen(QPen(QColor(base.red(), base.green(), base.blue(), 230), 1.6))
            painter.setBrush(QColor(10, 14, 24, 215))
            painter.drawPath(pill_path)

            # Text in the cursor's color (slightly lightened for crisp legibility on dark pill)
            txt_col = light if base.lightness() < 150 else base
            painter.setPen(txt_col)
            painter.drawText(pill_rect, Qt.AlignmentFlag.AlignCenter, self._label)

        painter.end()
