"""Command dispatcher for the Student agent."""

from __future__ import annotations

import logging
import time
from typing import Any, Callable

from student_app.handlers.system_ops import (
    execute_power_action,
    get_system_info,
    run_powershell,
    set_student_windows_restrictions,
)
from shared.updater import check_latest_release, download_and_apply_update

logger = logging.getLogger("classroom_manager.student.router")


class CommandRouter:
    """Executes authenticated commands received from the Teacher server."""

    def __init__(
        self,
        on_lock_screen: Callable[[str, str, str], None] | None = None,
        on_unlock_screen: Callable[[], None] | None = None,
        on_show_message: Callable[[str, str], None] | None = None,
        on_self_update_exit: Callable[[], None] | None = None,
        on_power_countdown: Callable[[str, int], None] | None = None,
    ) -> None:
        self.on_lock_screen = on_lock_screen
        self.on_unlock_screen = on_unlock_screen
        self.on_show_message = on_show_message
        self.on_self_update_exit = on_self_update_exit
        self.on_power_countdown = on_power_countdown
        self.screen_locked = False

    async def dispatch(self, command: str, params: dict[str, Any]) -> dict[str, Any]:
        cmd = command.strip().upper()
        try:
            if cmd == "PING":
                return {"ok": True, "data": {"pong": True, "ts": time.time()}}

            if cmd == "GET_SYSTEM_INFO":
                return {"ok": True, "data": get_system_info()}

            if cmd == "POWERSHELL":
                script = str(params.get("script", ""))
                timeout = float(params.get("timeout", 30.0))
                result = await run_powershell(script, timeout=timeout)
                return {"ok": True, "data": result}

            if cmd == "LOCK_SCREEN":
                message = str(params.get("message") or "(срок бана: 1000 лет)")
                title = str(params.get("title") or "ЗАБАНЕН")
                color = str(params.get("color") or "#FF453A")
                self.screen_locked = True
                if self.on_lock_screen:
                    try:
                        self.on_lock_screen(message, title, color)
                    except TypeError:
                        self.on_lock_screen(message)  # type: ignore[call-arg]
                return {"ok": True, "data": {"locked": True}}

            if cmd == "UNLOCK_SCREEN":
                self.screen_locked = False
                if self.on_unlock_screen:
                    self.on_unlock_screen()
                return {"ok": True, "data": {"locked": False}}

            if cmd == "RESTRICT_SETTINGS":
                enabled = bool(params.get("enabled", True))
                res = set_student_windows_restrictions(enabled)
                return {
                    "ok": bool(res.get("ok")),
                    "data": res,
                    "error": "" if res.get("ok") else str(res.get("detail", "")),
                }

            if cmd == "SELF_UPDATE":
                import asyncio

                url = str(params.get("url") or "").strip()
                if not url:
                    has_upd, info, err = await asyncio.to_thread(check_latest_release)
                    if err:
                        return {"ok": False, "error": err}
                    if not has_upd or info is None:
                        return {"ok": True, "data": {"updated": False, "detail": "Уже установлена последняя версия"}}
                    url = info.assets.get("ClassroomStudent.exe", "")
                res = await asyncio.to_thread(download_and_apply_update, url, None, True)
                if res.get("ok") and self.on_self_update_exit:
                    # Wait 1.6s so CMD_RESPONSE flushes cleanly to Teacher before Student exits for update
                    asyncio.get_running_loop().call_later(1.6, self.on_self_update_exit)
                return {
                    "ok": bool(res.get("ok")),
                    "data": res,
                    "error": str(res.get("error", "")),
                }

            if cmd == "POWER_ACTION":
                action = str(params.get("action", ""))
                delay = int(params.get("delay", 0) or 0)
                if action == "cancel_shutdown":
                    if self.on_power_countdown:
                        self.on_power_countdown("cancel", 0)
                    res = execute_power_action(action)
                    return {"ok": bool(res.get("ok")), "data": res, "error": "" if res.get("ok") else res.get("detail", "")}
                if action in ("shutdown", "reboot") and delay > 0 and self.on_power_countdown:
                    self.on_power_countdown(action, delay)
                    return {"ok": True, "data": {"ok": True, "detail": f"Показан таймер ({delay} с) перед {action}"}}
                res = execute_power_action(action)
                return {"ok": bool(res.get("ok")), "data": res, "error": "" if res.get("ok") else res.get("detail", "")}

            if cmd == "SHOW_MESSAGE":
                title = str(params.get("title") or "Сообщение от учителя")
                text = str(params.get("text") or "")
                if self.on_show_message:
                    self.on_show_message(title, text)
                return {"ok": True, "data": {"shown": True}}

            return {"ok": False, "error": f"Неизвестная команда: {command}"}
        except Exception as exc:
            logger.exception("Command %s failed: %s", cmd, exc)
            return {"ok": False, "error": str(exc)}
