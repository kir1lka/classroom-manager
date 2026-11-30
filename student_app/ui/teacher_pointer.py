"""Click-through transparent pink Teacher pointer cursor overlay for Student PCs."""

from __future__ import annotations

import ctypes
import sys
import time

from PySide6.QtCore import QPointF, QRectF, Qt, QTimer
from PySide6.QtGui import QColor, QGuiApplication, QLinearGradient, QPainter, QPainterPath, QPen
from PySide6.QtWidgets import QWidget

from student_app.handlers.screen_capture import get_monitor_rect

# Hotspot offset inside the overlay canvas so ripple rings around the tip aren't clipped
_HOTSPOT_X = 36
_HOTSPOT_Y = 36
_CANVAS_W = 112
_CANVAS_H = 112

GWL_EXSTYLE = -20
WS_EX_LAYERED = 0x00080000
WS_EX_TRANSPARENT = 0x00000020
WS_EX_NOACTIVATE = 0x08000000
WS_EX_TOOLWINDOW = 0x00000080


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


def _physical_to_logical(abs_x: float, abs_y: float) -> tuple[int, int]:
    """Convert Win32 physical screen pixels to Qt logical coordinates across multi-monitor DPI."""
    screens = QGuiApplication.screens()
    for scr in screens:
        dpr = float(scr.devicePixelRatio() or 1.0)
        geo = scr.geometry()
        # Native physical bounds of this screen
        phys_left = geo.x() * dpr
        phys_top = geo.y() * dpr
        phys_w = geo.width() * dpr
        phys_h = geo.height() * dpr
        if phys_left <= abs_x < phys_left + phys_w and phys_top <= abs_y < phys_top + phys_h:
            lx = geo.x() + (abs_x - phys_left) / dpr
            ly = geo.y() + (abs_y - phys_top) / dpr
            return int(round(lx)), int(round(ly))

    primary = QGuiApplication.primaryScreen()
    dpr = float(primary.devicePixelRatio() or 1.0) if primary is not None else 1.0
    return int(round(abs_x / dpr)), int(round(abs_y / dpr))


class TeacherPointerOverlay(QWidget):
    """Independent pink Teacher cursor (slightly larger than standard Windows arrow).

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
        self._ripple_start = 0.0
        self._ripple_duration = 0.38
        self._anim_timer = QTimer(self)
        self._anim_timer.setInterval(16)
        self._anim_timer.timeout.connect(self._on_anim_tick)

    def move_pointer(self, nx: float, ny: float, monitor_index: int = 1) -> None:
        cx = max(0.0, min(1.0, float(nx)))
        cy = max(0.0, min(1.0, float(ny)))
        mon_left, mon_top, mon_w, mon_h = get_monitor_rect(int(monitor_index))
        abs_x = mon_left + cx * max(1, mon_w - 1)
        abs_y = mon_top + cy * max(1, mon_h - 1)
        lx, ly = _physical_to_logical(abs_x, abs_y)

        self.move(lx - _HOTSPOT_X, ly - _HOTSPOT_Y)
        if not self._active or not self.isVisible():
            self._active = True
            self.show()
            _apply_win32_click_through(self)
            self.raise_()
        self.update()

    def trigger_click_ripple(self, nx: float, ny: float, monitor_index: int = 1) -> None:
        self.move_pointer(nx, ny, monitor_index)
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

        # Optional pink click ripple ring around the arrow tip
        if self._ripple_start > 0.0:
            progress = (time.monotonic() - self._ripple_start) / self._ripple_duration
            if 0.0 <= progress < 1.0:
                radius = 6.0 + progress * 24.0
                alpha = int((1.0 - progress) * 210)
                ring_pen = QPen(QColor(255, 46, 147, alpha), 3.0)
                painter.setPen(ring_pen)
                painter.setBrush(QColor(255, 105, 180, int(alpha * 0.25)))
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

        # Soft pink outer glow / drop shadow for visibility on both white and dark screens
        painter.save()
        painter.translate(1.5, 2.0)
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QColor(180, 15, 95, 95))
        painter.drawPath(arrow)
        painter.restore()

        # Vibrant pink gradient fill with crisp white outline
        grad = QLinearGradient(ox, oy, ox + 22.0, oy + 36.0)
        grad.setColorAt(0.0, QColor("#FF5FB0"))
        grad.setColorAt(0.55, QColor("#FF2E93"))
        grad.setColorAt(1.0, QColor("#D81B78"))

        outline = QPen(QColor("#FFFFFF"), 2.3)
        outline.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
        painter.setPen(outline)
        painter.setBrush(grad)
        painter.drawPath(arrow)

        painter.end()
