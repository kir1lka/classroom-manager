"""System tray controller for the Student background agent."""

from __future__ import annotations

import asyncio
import ctypes
import os
import sys
from pathlib import Path

from PySide6.QtCore import QObject, Qt, QTimer, Signal
from PySide6.QtGui import QAction
from PySide6.QtWidgets import QApplication, QMenu, QMessageBox, QSystemTrayIcon

from shared.config import StudentConfig, save_config
from shared.version import APP_VERSION
from student_app.handlers.remote_input import set_local_input_blocked
from student_app.handlers.router import CommandRouter
from student_app.handlers.system_ops import execute_power_action
from student_app.network.client import StudentClient
from student_app.ui.demo_overlay import DemoViewerOverlay
from student_app.ui.dialogs import StudentPasswordPrompt, StudentSettingsDialog
from student_app.ui.draw_overlay import StudentDrawOverlay
from student_app.ui.hotkey import Win32GlobalHotkey
from student_app.ui.lock_overlay import ScreenLockOverlay
from student_app.ui.power_countdown import PowerCountdownDialog
from student_app.ui.teacher_pointer import TeacherPointerOverlay
from teacher_app.ui.theme import (
    apply_window_chrome,
    make_app_icon,
    make_icon,
    make_status_icon,
)


class StudentSignals(QObject):
    state_changed = Signal(str, str)
    lock_screen = Signal(str, str, str)
    unlock_screen = Signal()
    show_message = Signal(str, str)
    demo_control = Signal(bool, str, bool)
    demo_frame = Signal(bytes)
    teacher_pointer = Signal(object)
    draw_event = Signal(object)
    hotkey_triggered = Signal()
    self_update_exit = Signal()
    power_countdown = Signal(str, int)


class StudentTrayAgent(QObject):
    """Background tray agent with global hotkey, password protection, and lock overlay."""

    def __init__(
        self,
        app: QApplication,
        config: StudentConfig,
        config_path: Path,
        loop: asyncio.AbstractEventLoop | None = None,
    ) -> None:
        super().__init__()
        self.app = app
        self.config = config
        self.config_path = config_path
        self._loop = loop
        self._dialog_open = False
        self._active_dialog = None

        self.signals = StudentSignals()
        self.signals.state_changed.connect(self._on_state_changed)
        self.signals.lock_screen.connect(self._on_lock_screen)
        self.signals.unlock_screen.connect(self._on_unlock_screen)
        self.signals.show_message.connect(self._on_show_message)
        self.signals.demo_control.connect(self._on_demo_control)
        self.signals.demo_frame.connect(self._on_demo_frame)
        self.signals.teacher_pointer.connect(self._on_teacher_pointer)
        self.signals.draw_event.connect(self._on_draw_event)
        self.signals.hotkey_triggered.connect(self._open_protected_settings)
        self.signals.self_update_exit.connect(lambda: self._schedule(self._shutdown(force_exit=True)))
        self.signals.power_countdown.connect(self._on_power_countdown)

        self.lock_overlay = ScreenLockOverlay(config.hotkey or "Ctrl+Alt+Shift+M")
        self.demo_overlay = DemoViewerOverlay(config.hotkey or "Ctrl+Alt+Shift+M")
        self.pointer_overlay = TeacherPointerOverlay()
        self.draw_overlay = StudentDrawOverlay()
        self.power_dialog = PowerCountdownDialog(on_execute=execute_power_action)

        self.router = CommandRouter(
            on_lock_screen=self.signals.lock_screen.emit,
            on_unlock_screen=self.signals.unlock_screen.emit,
            on_show_message=self.signals.show_message.emit,
            on_self_update_exit=self.signals.self_update_exit.emit,
            on_power_countdown=self.signals.power_countdown.emit,
        )
        self.client = StudentClient(
            config=config,
            config_path=config_path,
            router=self.router,
            on_state_changed=self.signals.state_changed.emit,
            on_demo_control=self.signals.demo_control.emit,
            on_demo_frame=self.signals.demo_frame.emit,
            on_teacher_pointer=self.signals.teacher_pointer.emit,
            on_draw_event=self.signals.draw_event.emit,
            loop=self._loop,
        )

        # System Tray Icon (Liquid Glass status orb)
        # Keep strong Python references to QMenu and QActions so PySide6 GC never drops signal slots
        self.tray = QSystemTrayIcon(make_status_icon("#FF9F0A"), self)
        self.tray.setToolTip(f"Classroom Student v{APP_VERSION} — запуск...")

        self.tray_menu = QMenu()
        self.status_action = QAction(f"v{APP_VERSION} • Статус: запуск...", self.tray_menu)
        self.status_action.setEnabled(False)
        self.tray_menu.addAction(self.status_action)
        self.tray_menu.addSeparator()

        self.settings_action = QAction(make_icon("settings"), "Настройки (по паролю)...", self.tray_menu)
        self.settings_action.triggered.connect(self._open_protected_settings)
        self.tray_menu.addAction(self.settings_action)

        self.exit_action = QAction(make_icon("power", "#FF453A"), "Выход (по паролю)...", self.tray_menu)
        self.exit_action.triggered.connect(self._request_protected_exit)
        self.tray_menu.addAction(self.exit_action)

        self.tray.setContextMenu(self.tray_menu)
        self.tray.activated.connect(self._on_tray_activated)
        self.tray.show()

        # Global Windows Hotkey
        self.hotkey = Win32GlobalHotkey(1, self.signals.hotkey_triggered.emit)
        self.app.installNativeEventFilter(self.hotkey)
        self.hotkey.register(self.config.hotkey or "Ctrl+Alt+Shift+M")

    def start(self) -> None:
        self.client.start()

    def _on_tray_activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
        if reason == QSystemTrayIcon.ActivationReason.DoubleClick:
            self._open_protected_settings()

    def _on_state_changed(self, state: str, detail: str) -> None:
        colors = {
            "CONNECTED": "#30D158",
            "DISCOVERING": "#FF9F0A",
            "CONNECTING": "#FF9F0A",
            "AUTHENTICATING": "#0A84FF",
            "RECONNECTING": "#FF9F0A",
            "AUTH_ERROR": "#FF453A",
            "UNCONFIGURED": "#FF453A",
            "STOPPED": "#64748B",
        }
        self.tray.setIcon(make_status_icon(colors.get(state, "#64748B")))
        label = f"{detail or state} ({self.config.classroom_id})"
        self.status_action.setText(f"v{APP_VERSION} • {label}")
        self.tray.setToolTip(f"Classroom Student v{APP_VERSION} — {label}")

    def _on_lock_screen(self, message: str, title: str = "ЗАБАНЕН", color: str = "#FF453A") -> None:
        self.lock_overlay.set_hotkey_hint(self.config.hotkey or "Ctrl+Alt+Shift+M")
        self.lock_overlay.lock(message, title=title, color=color)

    def _on_unlock_screen(self) -> None:
        self.lock_overlay.unlock()

    def _on_demo_control(self, active: bool, title: str, fullscreen: bool) -> None:
        if active:
            self.demo_overlay.set_hotkey_hint(self.config.hotkey or "Ctrl+Alt+Shift+M")
            self.demo_overlay.start_demo(title=title, fullscreen=fullscreen)
        else:
            self.demo_overlay.stop_demo()

    def _on_demo_frame(self, jpeg_bytes: bytes) -> None:
        self.demo_overlay.update_frame(jpeg_bytes)

    def _on_teacher_pointer(self, payload: object) -> None:
        if not isinstance(payload, dict):
            return
        action = str(payload.get("event", ""))
        nx = float(payload.get("x", 0.0))
        ny = float(payload.get("y", 0.0))
        monitor = int(payload.get("monitor", 1))
        color = payload.get("color")
        label = payload.get("label")
        if action == "pointer_move":
            self.pointer_overlay.move_pointer(nx, ny, monitor, color=color, label=label)
        elif action == "pointer_click":
            self.pointer_overlay.trigger_click_ripple(nx, ny, monitor, color=color, label=label)
        else:
            self.pointer_overlay.hide_pointer()

    def _on_draw_event(self, payload: object) -> None:
        if isinstance(payload, dict):
            self.draw_overlay.handle_event(payload)

    def _on_power_countdown(self, action: str, delay: int) -> None:
        if action == "cancel" or delay <= 0:
            self.power_dialog.cancel_countdown()
        else:
            self.power_dialog.start_countdown(action, delay)

    def _on_show_message(self, title: str, text: str) -> None:
        # Non-blocking show() so qasync asyncio loop (screen stream & remote control) NEVER freezes
        box = QMessageBox()
        box.setWindowTitle(title)
        box.setWindowIcon(make_app_icon("student"))
        box.setText(text)
        box.setIcon(QMessageBox.Icon.Information)
        box.setWindowFlags(box.windowFlags() | Qt.WindowType.WindowStaysOnTopHint)
        box.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose, True)
        apply_window_chrome(box)
        self._msg_boxes = getattr(self, "_msg_boxes", [])
        self._msg_boxes.append(box)
        box.finished.connect(lambda _r, b=box: self._msg_boxes.remove(b) if b in self._msg_boxes else None)
        box.show()
        self._bring_dialog_to_front(box)

    @staticmethod
    def _bring_dialog_to_front(dlg) -> None:
        try:
            dlg.showNormal()
            dlg.raise_()
            dlg.activateWindow()
            if sys.platform == "win32":
                ctypes.windll.user32.SetForegroundWindow(int(dlg.winId()))
        except Exception:
            pass

    def _open_protected_settings(self) -> None:
        if self._dialog_open:
            if self._active_dialog is not None:
                self._bring_dialog_to_front(self._active_dialog)
            return
        self._dialog_open = True
        # Non-blocking modal flow (show + finished signal) so asyncio screen streaming
        # and remote mouse/keyboard input keep running at 60 FPS while Teacher configures Student!
        prompt = StudentPasswordPrompt(
            self.config.admin_password_hash,
            "Открыть настройки рабочего места",
        )
        prompt.setModal(False)
        self._active_dialog = prompt

        def _on_prompt_done(result: int) -> None:
            prompt.deleteLater()
            if result != int(StudentPasswordPrompt.DialogCode.Accepted):
                self._active_dialog = None
                self._dialog_open = False
                return

            status_str = (
                f"{self.client.state} — {self.client.state_detail}"
                if self.client.state_detail
                else self.client.state
            )
            dlg = StudentSettingsDialog(
                self.config,
                first_run=False,
                status_text=status_str,
            )
            dlg.setModal(False)
            self._active_dialog = dlg

            def _on_settings_done(res: int) -> None:
                try:
                    if res == int(StudentSettingsDialog.DialogCode.Accepted):
                        if dlg.exit_requested:
                            self._schedule(self._shutdown(force_exit=True))
                            return
                        if dlg.unlock_requested:
                            self.router.screen_locked = False
                            set_local_input_blocked(False)
                            self.pointer_overlay.hide_pointer()
                            self.draw_overlay.clear_all()
                            self.lock_overlay.unlock()
                            self.demo_overlay.stop_demo()
                            return
                        save_config(self.config_path, self.config)
                        self.hotkey.register(self.config.hotkey or "Ctrl+Alt+Shift+M")
                        self.lock_overlay.set_hotkey_hint(self.config.hotkey or "Ctrl+Alt+Shift+M")
                        self.demo_overlay.set_hotkey_hint(self.config.hotkey or "Ctrl+Alt+Shift+M")
                        self.client.trigger_reconnect()
                finally:
                    dlg.deleteLater()
                    self._active_dialog = None
                    self._dialog_open = False

            dlg.finished.connect(_on_settings_done)
            dlg.show()
            QTimer.singleShot(50, lambda d=dlg: self._bring_dialog_to_front(d))

        prompt.finished.connect(_on_prompt_done)
        prompt.show()
        QTimer.singleShot(50, lambda p=prompt: self._bring_dialog_to_front(p))

    def _schedule(self, coro) -> None:
        loop = self._loop or asyncio.get_event_loop()
        loop.create_task(coro)

    def _request_protected_exit(self) -> None:
        if self._dialog_open:
            if self._active_dialog is not None:
                self._bring_dialog_to_front(self._active_dialog)
            return
        self._dialog_open = True
        prompt = StudentPasswordPrompt(
            self.config.admin_password_hash,
            "Остановить и закрыть агент ученика",
        )
        prompt.setModal(False)
        self._active_dialog = prompt

        def _on_exit_prompt_done(result: int) -> None:
            try:
                if result == int(StudentPasswordPrompt.DialogCode.Accepted):
                    self._schedule(self._shutdown(force_exit=True))
            finally:
                prompt.deleteLater()
                self._active_dialog = None
                self._dialog_open = False

        prompt.finished.connect(_on_exit_prompt_done)
        prompt.show()
        QTimer.singleShot(50, lambda p=prompt: self._bring_dialog_to_front(p))

    async def _shutdown(self, force_exit: bool = False) -> None:
        if force_exit:
            import threading

            threading.Timer(0.45, lambda: os._exit(0)).start()
        set_local_input_blocked(False)
        self.power_dialog.cancel_countdown()
        self.pointer_overlay.hide_pointer()
        self.draw_overlay.clear_all()
        self.lock_overlay.unlock()
        self.demo_overlay.stop_demo()
        self.hotkey.unregister()
        await self.client.stop()
        self.tray.hide()
        self.app.quit()
