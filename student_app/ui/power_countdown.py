"""Liquid Glass countdown dialog shown on Student PC before shutdown or reboot."""

from __future__ import annotations

from typing import Callable

from PySide6.QtCore import QSize, Qt, QTimer
from PySide6.QtWidgets import (
    QHBoxLayout,
    QLabel,
    QProgressBar,
    QPushButton,
    QVBoxLayout,
)

from teacher_app.ui.theme import GlassFrame, LiquidDialog, make_app_icon, make_icon


class PowerCountdownDialog(LiquidDialog):
    """Countdown prompt giving the student a choice to power off immediately or cancel."""

    def __init__(
        self,
        on_execute: Callable[[str], None],
        parent=None,
    ) -> None:
        super().__init__(parent)
        self._on_execute = on_execute
        self._action = "shutdown"
        self._total_seconds = 15
        self._remaining = 15

        self.setWindowTitle("Питание компьютера — Classroom Manager")
        self.setWindowIcon(make_app_icon("student"))
        self.setWindowFlags(
            Qt.WindowType.Window
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.WindowTitleHint
            | Qt.WindowType.CustomizeWindowHint
        )
        self.setFixedWidth(450)

        root = QVBoxLayout(self)
        root.setContentsMargins(24, 22, 24, 22)
        root.setSpacing(14)

        card = GlassFrame(variant="card", radius=18)
        cv = QVBoxLayout(card)
        cv.setContentsMargins(22, 20, 22, 20)
        cv.setSpacing(12)

        hdr = QHBoxLayout()
        hdr.setSpacing(12)
        icon_lbl = QLabel()
        icon_lbl.setPixmap(make_icon("power", "#FF453A", 28).pixmap(28, 28))
        icon_lbl.setFixedSize(34, 34)
        icon_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        hdr.addWidget(icon_lbl)

        self.title_lbl = QLabel("Компьютер будет выключен")
        self.title_lbl.setObjectName("DialogTitle")
        self.title_lbl.setWordWrap(True)
        hdr.addWidget(self.title_lbl, stretch=1)
        cv.addLayout(hdr)

        self.timer_lbl = QLabel("15 сек")
        self.timer_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.timer_lbl.setStyleSheet(
            "font-size: 40px; font-weight: 900; color: #FF453A; background: transparent; padding: 4px 0;"
        )
        cv.addWidget(self.timer_lbl)

        self.progress = QProgressBar()
        self.progress.setTextVisible(False)
        self.progress.setFixedHeight(8)
        cv.addWidget(self.progress)

        self.sub_lbl = QLabel(
            "Команда отправлена преподавателем. Если ничего не выбирать, компьютер автоматически выключится по окончании таймера."
        )
        self.sub_lbl.setObjectName("MutedLabel")
        self.sub_lbl.setWordWrap(True)
        self.sub_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        cv.addWidget(self.sub_lbl)

        root.addWidget(card)

        btn_row = QHBoxLayout()
        btn_row.setSpacing(10)

        self.cancel_btn = QPushButton("Не выключать")
        self.cancel_btn.setMinimumHeight(38)
        self.cancel_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.cancel_btn.clicked.connect(self.cancel_countdown)

        self.now_btn = QPushButton("Выключить сейчас")
        self.now_btn.setMinimumHeight(38)
        self.now_btn.setIcon(make_icon("power", "#FFFFFF", 16))
        self.now_btn.setIconSize(QSize(16, 16))
        self.now_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self.now_btn.setStyleSheet(
            "QPushButton { background-color: #FF453A; color: #FFFFFF; border: 1px solid #FF6961; "
            "border-radius: 10px; font-weight: 700; padding: 6px 14px; }"
            "QPushButton:hover { background-color: #E0352B; }"
        )
        self.now_btn.clicked.connect(self._execute_now)

        btn_row.addWidget(self.cancel_btn, stretch=1)
        btn_row.addWidget(self.now_btn, stretch=1)
        root.addLayout(btn_row)

        self._tick_timer = QTimer(self)
        self._tick_timer.setInterval(1000)
        self._tick_timer.timeout.connect(self._on_tick)

    def start_countdown(self, action: str, seconds: int) -> None:
        self._action = action
        self._total_seconds = max(1, int(seconds))
        self._remaining = self._total_seconds

        if action == "reboot":
            self.title_lbl.setText("Компьютер будет перезагружен")
            self.cancel_btn.setText("Не перезагружать")
            self.now_btn.setText("Перезагрузить сейчас")
            self.sub_lbl.setText(
                "Команда отправлена преподавателем. Если ничего не выбирать, компьютер автоматически перезагрузится по окончании таймера."
            )
        else:
            self.title_lbl.setText("Компьютер будет выключен")
            self.cancel_btn.setText("Не выключать")
            self.now_btn.setText("Выключить сейчас")
            self.sub_lbl.setText(
                "Команда отправлена преподавателем. Если ничего не выбирать, компьютер автоматически выключится по окончании таймера."
            )

        self.progress.setRange(0, self._total_seconds)
        self.progress.setValue(self._remaining)
        self.timer_lbl.setText(f"{self._remaining} сек")
        self._tick_timer.start()
        self.show()
        self.raise_()
        self.activateWindow()

    def cancel_countdown(self) -> None:
        self._tick_timer.stop()
        self.hide()

    def _on_tick(self) -> None:
        self._remaining -= 1
        if self._remaining <= 0:
            self._execute_now()
            return
        self.progress.setValue(self._remaining)
        self.timer_lbl.setText(f"{self._remaining} сек")

    def _execute_now(self) -> None:
        self._tick_timer.stop()
        self.hide()
        self._on_execute(self._action)
