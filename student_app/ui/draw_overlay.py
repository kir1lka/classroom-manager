"""Click-through transparent annotation overlay on Student PCs with smooth tail-fade drawing."""

from __future__ import annotations

import math
import time
from dataclasses import dataclass, field
from typing import Any

from PySide6.QtCore import QPointF, QRect, QRectF, Qt, QTimer
from PySide6.QtGui import QColor, QGuiApplication, QPainter, QPainterPath, QPen
from PySide6.QtWidgets import QWidget

from student_app.handlers.screen_capture import get_monitor_rect
from student_app.ui.teacher_pointer import _apply_win32_click_through, physical_to_logical


@dataclass
class _DrawStroke:
    stroke_id: str
    tool: str  # "freehand" | "line" | "arrow" | "rect" | "ellipse"
    color: QColor
    width: float
    fade_seconds: float
    monitor: int
    # Points stored as (logical_x, logical_y, created_ts)
    points: list[tuple[float, float, float]] = field(default_factory=list)
    finished: bool = False
    finished_ts: float = 0.0


class StudentDrawOverlay(QWidget):
    """Full-desktop transparent click-through overlay that renders Teacher annotations.

    - Freehand strokes smoothly fade away from the tail end after `fade_seconds` (laser-tail effect).
    - Shapes (arrow, line, rectangle, ellipse) stay crisp while drawn and smoothly dissolve after `fade_seconds`.
    - Never blocks the student's mouse or keyboard.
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

        self._strokes: dict[str, _DrawStroke] = {}
        self._desktop_rect = QRect(0, 0, 1920, 1080)
        self._timer = QTimer(self)
        self._timer.setInterval(16)  # ~60 FPS smooth tail fade
        self._timer.timeout.connect(self._on_tick)

    def _sync_desktop_geometry(self) -> None:
        screens = QGuiApplication.screens()
        if not screens:
            return
        united = screens[0].geometry()
        for scr in screens[1:]:
            united = united.united(scr.geometry())
        if united != self._desktop_rect or self.geometry() != united:
            self._desktop_rect = united
            self.setGeometry(united)

    def _map_norm_to_local(self, nx: float, ny: float, monitor_index: int) -> tuple[float, float]:
        cx = max(0.0, min(1.0, float(nx)))
        cy = max(0.0, min(1.0, float(ny)))
        mon_left, mon_top, mon_w, mon_h = get_monitor_rect(int(monitor_index))
        abs_x = mon_left + cx * max(1, mon_w - 1)
        abs_y = mon_top + cy * max(1, mon_h - 1)
        lx, ly = physical_to_logical(abs_x, abs_y)
        return float(lx - self._desktop_rect.x()), float(ly - self._desktop_rect.y())

    def handle_event(self, payload: dict[str, Any]) -> None:
        ev = str(payload.get("event", ""))
        if ev == "draw_clear":
            self.clear_all()
            return

        now = time.monotonic()
        sid = str(payload.get("stroke_id") or "")
        if not sid:
            return

        self._sync_desktop_geometry()
        mon = int(payload.get("monitor", 1))
        x, y = self._map_norm_to_local(payload.get("x", 0.0), payload.get("y", 0.0), mon)

        if ev == "draw_start":
            tool = str(payload.get("tool") or "freehand")
            col = QColor(str(payload.get("color") or "#FF2E93"))
            if not col.isValid():
                col = QColor("#FF2E93")
            width = max(2.0, min(24.0, float(payload.get("width", 5.0))))
            fade = max(0.4, min(30.0, float(payload.get("fade", 2.0))))
            self._strokes[sid] = _DrawStroke(
                stroke_id=sid,
                tool=tool,
                color=col,
                width=width,
                fade_seconds=fade,
                monitor=mon,
                points=[(x, y, now)],
                finished=False,
            )
        elif ev == "draw_move":
            st = self._strokes.get(sid)
            if st is None:
                return
            if st.tool == "freehand":
                if st.points:
                    lx, ly, _lt = st.points[-1]
                    if math.hypot(x - lx, y - ly) < 1.5:
                        return
                st.points.append((x, y, now))
            else:
                if len(st.points) >= 2:
                    st.points[-1] = (x, y, now)
                else:
                    st.points.append((x, y, now))
        elif ev == "draw_end":
            st = self._strokes.get(sid)
            if st is None:
                return
            if st.tool == "freehand":
                if not st.points or math.hypot(x - st.points[-1][0], y - st.points[-1][1]) >= 1.0:
                    st.points.append((x, y, now))
            else:
                if len(st.points) >= 2:
                    st.points[-1] = (x, y, now)
                else:
                    st.points.append((x, y, now))
            st.finished = True
            st.finished_ts = now

        if self._strokes:
            if not self.isVisible():
                self.show()
                _apply_win32_click_through(self)
                self.raise_()
            if not self._timer.isActive():
                self._timer.start()
            self.update()

    def clear_all(self) -> None:
        self._strokes.clear()
        self._timer.stop()
        self.hide()

    def _on_tick(self) -> None:
        now = time.monotonic()
        expired_ids: list[str] = []

        for sid, st in self._strokes.items():
            if st.tool == "freehand":
                # Drop points from the tail end once they outlive fade_seconds
                while st.points and (now - st.points[0][2]) >= st.fade_seconds:
                    st.points.pop(0)
                if not st.points or (st.finished and len(st.points) <= 1 and (now - st.finished_ts) >= st.fade_seconds):
                    expired_ids.append(sid)
            else:
                if st.finished and (now - st.finished_ts) >= st.fade_seconds:
                    expired_ids.append(sid)

        for sid in expired_ids:
            self._strokes.pop(sid, None)

        if not self._strokes:
            self._timer.stop()
            self.hide()
            return

        self.update()

    def paintEvent(self, _event) -> None:
        if not self._strokes:
            return
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        now = time.monotonic()

        for st in list(self._strokes.values()):
            if not st.points:
                continue
            if st.tool == "freehand":
                self._paint_freehand(painter, st, now)
            else:
                self._paint_shape(painter, st, now)

        painter.end()

    def _paint_freehand(self, painter: QPainter, st: _DrawStroke, now: float) -> None:
        pts = st.points
        if len(pts) == 1:
            x, y, ts = pts[0]
            alpha = self._segment_alpha(now - ts, st.fade_seconds)
            if alpha <= 0:
                return
            col = QColor(st.color.red(), st.color.green(), st.color.blue(), alpha)
            painter.setPen(Qt.PenStyle.NoPen)
            painter.setBrush(col)
            r = st.width * 0.55
            painter.drawEllipse(QRectF(x - r, y - r, r * 2, r * 2))
            return

        for i in range(len(pts) - 1):
            x1, y1, t1 = pts[i]
            x2, y2, t2 = pts[i + 1]
            age = now - ((t1 + t2) * 0.5)
            alpha = self._segment_alpha(age, st.fade_seconds)
            if alpha <= 0:
                continue
            # Slightly taper the vanishing tail tip for a smooth comet/laser feel
            life_ratio = max(0.0, min(1.0, 1.0 - age / max(0.1, st.fade_seconds)))
            taper = 0.45 + 0.55 * min(1.0, life_ratio * 2.5)
            seg_w = max(1.5, st.width * taper)

            # Subtle outer glow
            glow_col = QColor(st.color.red(), st.color.green(), st.color.blue(), int(alpha * 0.28))
            glow_pen = QPen(glow_col, seg_w + 4.5, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)
            painter.setPen(glow_pen)
            painter.drawLine(QPointF(x1, y1), QPointF(x2, y2))

            # Crisp core stroke
            core_col = QColor(st.color.red(), st.color.green(), st.color.blue(), alpha)
            core_pen = QPen(core_col, seg_w, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)
            painter.setPen(core_pen)
            painter.drawLine(QPointF(x1, y1), QPointF(x2, y2))

    def _paint_shape(self, painter: QPainter, st: _DrawStroke, now: float) -> None:
        if len(st.points) < 2:
            return
        x1, y1, _ = st.points[0]
        x2, y2, _ = st.points[-1]

        if st.finished:
            age = now - st.finished_ts
            alpha = self._segment_alpha(age, st.fade_seconds)
        else:
            age = 0.0
            alpha = 255
        if alpha <= 0:
            return

        # For lines & arrows, gently retract the tail during the final fade window
        fade_window = min(0.6, st.fade_seconds * 0.35)
        if st.finished and st.tool in ("line", "arrow") and age > (st.fade_seconds - fade_window):
            retract = max(0.0, min(1.0, (age - (st.fade_seconds - fade_window)) / max(0.05, fade_window)))
            x1 = x1 + (x2 - x1) * retract
            y1 = y1 + (y2 - y1) * retract

        glow_col = QColor(st.color.red(), st.color.green(), st.color.blue(), int(alpha * 0.25))
        core_col = QColor(st.color.red(), st.color.green(), st.color.blue(), alpha)
        glow_pen = QPen(glow_col, st.width + 5.0, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)
        core_pen = QPen(core_col, st.width, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin)

        if st.tool == "rect":
            rect = QRectF(QPointF(x1, y1), QPointF(x2, y2)).normalized()
            painter.setBrush(QColor(st.color.red(), st.color.green(), st.color.blue(), int(alpha * 0.08)))
            painter.setPen(glow_pen)
            painter.drawRoundedRect(rect, 6.0, 6.0)
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setPen(core_pen)
            painter.drawRoundedRect(rect, 6.0, 6.0)

        elif st.tool == "ellipse":
            rect = QRectF(QPointF(x1, y1), QPointF(x2, y2)).normalized()
            painter.setBrush(QColor(st.color.red(), st.color.green(), st.color.blue(), int(alpha * 0.08)))
            painter.setPen(glow_pen)
            painter.drawEllipse(rect)
            painter.setBrush(Qt.BrushStyle.NoBrush)
            painter.setPen(core_pen)
            painter.drawEllipse(rect)

        elif st.tool == "line":
            painter.setPen(glow_pen)
            painter.drawLine(QPointF(x1, y1), QPointF(x2, y2))
            painter.setPen(core_pen)
            painter.drawLine(QPointF(x1, y1), QPointF(x2, y2))

        elif st.tool == "arrow":
            p1 = QPointF(x1, y1)
            p2 = QPointF(x2, y2)
            painter.setPen(glow_pen)
            painter.drawLine(p1, p2)
            painter.setPen(core_pen)
            painter.drawLine(p1, p2)

            dx = x2 - x1
            dy = y2 - y1
            length = math.hypot(dx, dy)
            if length > 6.0:
                angle = math.atan2(dy, dx)
                head_len = max(14.0, st.width * 3.2)
                spread = math.radians(28.0)
                a1 = QPointF(
                    x2 - head_len * math.cos(angle - spread),
                    y2 - head_len * math.sin(angle - spread),
                )
                a2 = QPointF(
                    x2 - head_len * math.cos(angle + spread),
                    y2 - head_len * math.sin(angle + spread),
                )
                head = QPainterPath()
                head.moveTo(a1)
                head.lineTo(p2)
                head.lineTo(a2)
                painter.setPen(glow_pen)
                painter.drawPath(head)
                painter.setPen(core_pen)
                painter.drawPath(head)

    @staticmethod
    def _segment_alpha(age: float, fade_seconds: float) -> int:
        if age < 0.0:
            return 255
        if age >= fade_seconds:
            return 0
        tail_window = min(0.55, fade_seconds * 0.35)
        hold = fade_seconds - tail_window
        if age <= hold:
            return 255
        ratio = 1.0 - (age - hold) / max(0.05, tail_window)
        return max(0, min(255, int(round(255.0 * ratio))))
