"""Fullscreen pure-black ban overlay with frosted crimson glass ring and razor-sharp red cross.

Creates one dedicated frameless always-on-top overlay per physical monitor so mixed resolutions
and mixed DPI scales (e.g. 4K 150% + 1080p 100%) each display a perfectly centered ban screen.
"""

from __future__ import annotations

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
    QRadialGradient,
    QScreen,
)
from PySide6.QtWidgets import QLabel, QSizePolicy, QVBoxLayout, QWidget

from teacher_app.ui.theme import make_app_icon


def _normalize_ban_message(message: str) -> str:
    clean = (message or "").strip()
    if clean.startswith("(") and clean.endswith(")") and len(clean) > 2:
        clean = clean[1:-1].strip()
    if not clean or "Внимание на учителя" in clean:
        clean = "срок бана: 1000 лет"
    return clean


class _RedCrossWidget(QWidget):
    """Draws a radial ambient glow, frosted glass ring, and rounded X cross in the chosen ban color."""

    def __init__(self, size: int = 220, parent=None, accent_color: str = "#FF453A") -> None:
        super().__init__(parent)
        self._accent = QColor(accent_color)
        if not self._accent.isValid():
            self._accent = QColor("#FF453A")
        self.setFixedSize(size, size)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)

    def set_accent_color(self, accent_color: str) -> None:
        c = QColor(accent_color)
        if c.isValid():
            self._accent = c
            self.update()

    def paintEvent(self, _event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)

        w = float(self.width())
        h = float(self.height())
        center = QPointF(w * 0.5, h * 0.5)
        outer_r = min(w, h) * 0.5
        base = self._accent
        light = base.lighter(120)

        # 1. Soft radial ambient glow fading smoothly to transparent
        glow = QRadialGradient(center, outer_r)
        glow.setColorAt(0.0, QColor(base.red(), base.green(), base.blue(), 61))
        glow.setColorAt(0.55, QColor(base.red(), base.green(), base.blue(), 22))
        glow.setColorAt(1.0, QColor(base.red(), base.green(), base.blue(), 0))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(glow)
        painter.drawEllipse(QRectF(0.0, 0.0, w, h))

        # 2. Frosted tinted glass ring
        inset = w * 0.165
        ring_rect = QRectF(inset, inset, w - 2.0 * inset, h - 2.0 * inset)
        painter.setBrush(QColor(base.red(), base.green(), base.blue(), 26))
        painter.setPen(QPen(QColor(light.red(), light.green(), light.blue(), 115), 1.5))
        painter.drawEllipse(ring_rect)

        # Subtle top glass specular highlight inside the ring
        ring_path = QPainterPath()
        ring_path.addEllipse(ring_rect)
        sheen = QLinearGradient(
            ring_rect.left(),
            ring_rect.top(),
            ring_rect.left(),
            ring_rect.top() + ring_rect.height() * 0.48,
        )
        sheen.setColorAt(0.0, QColor(255, 255, 255, 22))
        sheen.setColorAt(1.0, QColor(255, 255, 255, 0))
        painter.fillPath(ring_path, sheen)

        # 3. Razor-sharp rounded X cross with soft bloom
        pad = w * 0.345
        p1 = QPointF(pad, pad)
        p2 = QPointF(w - pad, h - pad)
        p3 = QPointF(w - pad, pad)
        p4 = QPointF(pad, h - pad)

        bloom_pen = QPen(
            QColor(base.red(), base.green(), base.blue(), 65),
            w * 0.105,
            Qt.PenStyle.SolidLine,
            Qt.PenCapStyle.RoundCap,
        )
        painter.setPen(bloom_pen)
        painter.drawLine(p1, p2)
        painter.drawLine(p3, p4)

        cross_pen = QPen(
            base,
            w * 0.068,
            Qt.PenStyle.SolidLine,
            Qt.PenCapStyle.RoundCap,
        )
        painter.setPen(cross_pen)
        painter.drawLine(p1, p2)
        painter.drawLine(p3, p4)

        painter.end()


class _SingleMonitorBanWindow(QWidget):
    """Pure-black ban window covering a single physical QScreen with centered content."""

    def __init__(self, parent=None) -> None:
        super().__init__(
            parent,
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool,
        )
        self._locked = False
        self.setWindowTitle("Экран заблокирован")
        self.setWindowIcon(make_app_icon("student"))
        self.setAttribute(Qt.WidgetAttribute.WA_StyledBackground, True)
        self.setObjectName("ScreenLockRoot")
        self.setStyleSheet("QWidget#ScreenLockRoot { background-color: #000000; }")

        layout = QVBoxLayout(self)
        layout.setContentsMargins(32, 32, 32, 32)
        layout.setAlignment(Qt.AlignmentFlag.AlignCenter)
        layout.setSpacing(18)

        self.cross = _RedCrossWidget(220, self)
        layout.addWidget(self.cross, alignment=Qt.AlignmentFlag.AlignCenter)

        self.title_lbl = QLabel("ЗАБАНЕН")
        self.title_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.title_lbl.setWordWrap(True)
        self.title_lbl.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Minimum)
        self.title_lbl.setStyleSheet(
            'font-family: "Segoe UI Variable Display", "Segoe UI", sans-serif;'
            "font-size: 54px;"
            "font-weight: 900;"
            "letter-spacing: 5px;"
            "color: #F8FAFC;"
            "background: transparent;"
        )
        layout.addWidget(self.title_lbl, alignment=Qt.AlignmentFlag.AlignCenter)

        self.msg_lbl = QLabel("срок бана: 1000 лет")
        self.msg_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.msg_lbl.setWordWrap(True)
        self.msg_lbl.setSizePolicy(QSizePolicy.Policy.Preferred, QSizePolicy.Policy.Minimum)
        self.msg_lbl.setStyleSheet(
            'font-family: "Segoe UI Variable Text", "Segoe UI", sans-serif;'
            "font-size: 19px;"
            "font-weight: 600;"
            "color: #FF6961;"
            "background-color: rgba(255, 69, 58, 0.12);"
            "border: 1px solid rgba(255, 105, 97, 0.34);"
            "border-radius: 16px;"
            "padding: 10px 26px;"
        )
        layout.addWidget(self.msg_lbl, alignment=Qt.AlignmentFlag.AlignCenter)

    def paintEvent(self, _event) -> None:
        painter = QPainter(self)
        painter.fillRect(self.rect(), QColor("#000000"))
        painter.end()

    def _layout_ban_texts(self, screen_w: int, title: str, message: str, color: str) -> None:
        clean_title = (title or "").strip() or "ЗАБАНЕН"
        c = QColor(color or "#FF453A")
        if not c.isValid():
            c = QColor("#FF453A")
        light = c.lighter(120)
        self.cross.set_accent_color(c.name())

        # Adaptive title font & width so long titles wrap cleanly instead of clipping
        title_max_w = max(480, int(screen_w * 0.86))
        if len(clean_title) > 48:
            t_px, t_ls = 34, 2
        elif len(clean_title) > 26:
            t_px, t_ls = 44, 3
        else:
            t_px, t_ls = 54, 5
        self.title_lbl.setMaximumWidth(title_max_w)
        self.title_lbl.setStyleSheet(
            'font-family: "Segoe UI Variable Display", "Segoe UI", sans-serif;'
            f"font-size: {t_px}px;"
            "font-weight: 900;"
            f"letter-spacing: {t_ls}px;"
            "color: #F8FAFC;"
            "background: transparent;"
        )
        self.title_lbl.setText(clean_title)

        # Compute exact pill width & height for message so it NEVER clips vertically or horizontally
        msg_max_w = max(420, min(980, int(screen_w * 0.80)))
        msg_px = 19 if len(message) <= 120 else 16
        pad_x, pad_y = 26, 12
        self.msg_lbl.setStyleSheet(
            'font-family: "Segoe UI Variable Text", "Segoe UI", sans-serif;'
            f"font-size: {msg_px}px;"
            "font-weight: 600;"
            f"color: {light.name()};"
            f"background-color: rgba({c.red()}, {c.green()}, {c.blue()}, 0.13);"
            f"border: 1px solid rgba({light.red()}, {light.green()}, {light.blue()}, 0.36);"
            "border-radius: 16px;"
            f"padding: {pad_y}px {pad_x}px;"
        )
        probe_font = QFont("Segoe UI")
        probe_font.setPixelSize(msg_px)
        probe_font.setWeight(QFont.Weight.DemiBold)
        fm = QFontMetrics(probe_font)
        single_w = fm.horizontalAdvance(message) + pad_x * 2 + 18
        if single_w <= msg_max_w and "\n" not in message:
            self.msg_lbl.setWordWrap(False)
            self.msg_lbl.setFixedWidth(single_w)
            self.msg_lbl.setMinimumHeight(fm.height() + pad_y * 2 + 8)
            self.msg_lbl.setMaximumHeight(16777215)
        else:
            self.msg_lbl.setWordWrap(True)
            self.msg_lbl.setFixedWidth(msg_max_w)
            inner_w = max(200, msg_max_w - pad_x * 2 - 8)
            rect = fm.boundingRect(0, 0, inner_w, 2000, Qt.TextFlag.TextWordWrap | Qt.AlignmentFlag.AlignCenter, message)
            self.msg_lbl.setMinimumHeight(rect.height() + pad_y * 2 + 14)
            self.msg_lbl.setMaximumHeight(16777215)
        self.msg_lbl.setText(message)
        self.msg_lbl.adjustSize()

    def show_on_screen(
        self,
        screen: QScreen | None,
        message: str,
        title: str = "ЗАБАНЕН",
        color: str = "#FF453A",
    ) -> None:
        self._locked = True
        scr_w = screen.geometry().width() if screen is not None else 1920
        self._layout_ban_texts(scr_w, title, message, color)

        if screen is None:
            self.showFullScreen()
            self.raise_()
            return

        geom = screen.geometry()
        # Bind the native window handle to the exact target QScreen before showing
        self.createWinId()
        handle = self.windowHandle()
        if handle is not None:
            handle.setScreen(screen)

        self.setGeometry(geom)
        self.show()
        # Re-apply exact monitor geometry after Windows processes any per-monitor DPI change
        self.setGeometry(geom)
        self.raise_()
        QTimer.singleShot(
            60,
            lambda s=screen: self._enforce_screen_geometry(s),
        )

    def _enforce_screen_geometry(self, screen: QScreen) -> None:
        if not self._locked:
            return
        try:
            geom = screen.geometry()
        except RuntimeError:
            return
        self.setGeometry(geom)
        self.raise_()

    def hide_overlay(self) -> None:
        self._locked = False
        self.hide()

    def closeEvent(self, event) -> None:
        if self._locked:
            event.ignore()
            return
        super().closeEvent(event)

    def keyPressEvent(self, event) -> None:
        if self._locked:
            event.accept()
            return
        super().keyPressEvent(event)


class ScreenLockOverlay(_SingleMonitorBanWindow):
    """Multi-monitor ban controller: covers every physical screen and blocks Win/Alt+Tab/mouse input."""

    def __init__(self, hotkey_hint: str = "Ctrl+Alt+Shift+M") -> None:
        super().__init__(None)
        self._extra_overlays: list[_SingleMonitorBanWindow] = []
        self._topmost_timer = QTimer(self)
        self._topmost_timer.setInterval(500)
        self._topmost_timer.timeout.connect(self._keep_on_top)

    def set_hotkey_hint(self, _hotkey: str) -> None:
        # Intentionally hidden on the lock screen so students cannot see the admin hotkey
        pass

    def _keep_on_top(self) -> None:
        if not self._locked:
            self._topmost_timer.stop()
            return
        self.raise_()
        for ov in self._extra_overlays:
            ov.raise_()

    def _clear_extra_overlays(self) -> None:
        for overlay in self._extra_overlays:
            overlay.hide_overlay()
            overlay.deleteLater()
        self._extra_overlays.clear()

    def lock(
        self,
        message: str = "срок бана: 1000 лет",
        title: str = "ЗАБАНЕН",
        color: str = "#FF453A",
    ) -> None:
        from student_app.handlers.remote_input import set_local_input_blocked

        clean = _normalize_ban_message(message)
        self._clear_extra_overlays()

        # Block physical Win, Alt+Tab, Alt+F4, Ctrl+Esc, mouse & keyboard while banned
        set_local_input_blocked(True)

        screens = QGuiApplication.screens()
        if not screens:
            self.show_on_screen(None, clean, title=title, color=color)
            self.activateWindow()
            self._topmost_timer.start()
            return

        # Primary monitor handled by self
        self.show_on_screen(screens[0], clean, title=title, color=color)

        # Every secondary monitor gets its own dedicated centered ban window
        for scr in screens[1:]:
            extra = _SingleMonitorBanWindow(None)
            extra.show_on_screen(scr, clean, title=title, color=color)
            self._extra_overlays.append(extra)

        self.raise_()
        self.activateWindow()
        self._topmost_timer.start()

    def unlock(self) -> None:
        from student_app.handlers.remote_input import set_local_input_blocked

        self._topmost_timer.stop()
        self._clear_extra_overlays()
        self.hide_overlay()
        set_local_input_blocked(False)
