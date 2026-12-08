"""GitHub Releases auto-updater for ClassroomTeacher.exe and ClassroomStudent.exe."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from shared.version import APP_VERSION, GITHUB_RELEASES_API


@dataclass
class ReleaseInfo:
    version: str
    tag: str
    notes: str
    html_url: str
    assets: dict[str, str]  # filename -> browser_download_url


def parse_version(raw: str) -> tuple[int, int, int]:
    """Parse 'v3.4.0' or '3.4.1-beta' into a comparable (major, minor, patch) tuple."""
    nums = [int(x) for x in re.findall(r"\d+", str(raw or ""))]
    while len(nums) < 3:
        nums.append(0)
    return nums[0], nums[1], nums[2]


def is_newer_version(latest: str, current: str = APP_VERSION) -> bool:
    return parse_version(latest) > parse_version(current)


def check_latest_release(
    current_version: str = APP_VERSION,
    timeout: float = 8.0,
) -> tuple[bool, ReleaseInfo | None, str]:
    """Query GitHub Releases API and return (has_update, release_info, error_message)."""
    req = urllib.request.Request(
        GITHUB_RELEASES_API,
        headers={
            "Accept": "application/vnd.github+json",
            "User-Agent": f"ClassroomManager/{current_version}",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except Exception as exc:
        return False, None, str(exc)

    tag = str(data.get("tag_name") or "").strip()
    if not tag:
        return False, None, "Не удалось получить тег последнего релиза"

    assets: dict[str, str] = {}
    for item in data.get("assets") or []:
        name = str(item.get("name") or "").strip()
        url = str(item.get("browser_download_url") or "").strip()
        if name and url:
            assets[name] = url

    info = ReleaseInfo(
        version=tag.lstrip("vV"),
        tag=tag,
        notes=str(data.get("body") or "").strip(),
        html_url=str(data.get("html_url") or "").strip(),
        assets=assets,
    )
    return is_newer_version(info.version, current_version), info, ""


def download_and_apply_update(
    download_url: str,
    on_progress: Callable[[int, int], None] | None = None,
    relaunch: bool = True,
) -> dict[str, object]:
    """Download a new .exe and schedule an atomic self-replace + relaunch after process exit."""
    if not getattr(sys, "frozen", False):
        return {
            "ok": False,
            "error": "Автообновление работает в собранной .exe версии (для исходников выполните git pull).",
        }
    if not download_url:
        return {"ok": False, "error": "Не указана ссылка для скачивания обновления."}

    current_exe = Path(sys.executable).resolve()
    staged_exe = current_exe.with_suffix(".new.exe")
    req = urllib.request.Request(
        download_url,
        headers={"User-Agent": f"ClassroomManager/{APP_VERSION}"},
    )
    try:
        with urllib.request.urlopen(req, timeout=60.0) as resp:
            total = int(resp.headers.get("Content-Length") or 0)
            received = 0
            with staged_exe.open("wb") as out:
                while True:
                    chunk = resp.read(256 * 1024)
                    if not chunk:
                        break
                    out.write(chunk)
                    received += len(chunk)
                    if on_progress:
                        on_progress(received, total)

        # Basic PE executable sanity check ('MZ' magic + reasonable size)
        with staged_exe.open("rb") as f:
            magic = f.read(2)
        if magic != b"MZ" or staged_exe.stat().st_size < 1_000_000:
            staged_exe.unlink(missing_ok=True)
            return {"ok": False, "error": "Скачанный файл повреждён или не является исполняемым .exe."}

        pid = os.getpid()
        bat_path = Path(tempfile.gettempdir()) / f"clrmgr_update_{pid}.cmd"
        relaunch_line = f'start "" "{current_exe}"\r\n' if relaunch else ""
        script = (
            "@echo off\r\n"
            "chcp 65001 >nul\r\n"
            f":waitloop\r\n"
            f'tasklist /FI "PID eq {pid}" 2>nul | find "{pid}" >nul\r\n'
            "if not errorlevel 1 (\r\n"
            "  timeout /t 1 /nobreak >nul\r\n"
            "  goto waitloop\r\n"
            ")\r\n"
            "timeout /t 1 /nobreak >nul\r\n"
            f'move /Y "{staged_exe}" "{current_exe}" >nul 2>&1\r\n'
            "if errorlevel 1 (\r\n"
            "  timeout /t 2 /nobreak >nul\r\n"
            f'  move /Y "{staged_exe}" "{current_exe}" >nul 2>&1\r\n'
            ")\r\n"
            f"{relaunch_line}"
            'del "%~f0" >nul 2>&1\r\n'
        )
        bat_path.write_text(script, encoding="utf-8")

        creationflags = 0x08000000 | 0x00000008  # CREATE_NO_WINDOW | DETACHED_PROCESS
        subprocess.Popen(
            ["cmd.exe", "/c", str(bat_path)],
            creationflags=creationflags,
            close_fds=True,
        )
        return {"ok": True, "detail": f"Обновление загружено ({staged_exe.stat().st_size // 1024} КБ), перезапуск..."}
    except Exception as exc:
        staged_exe.unlink(missing_ok=True)
        return {"ok": False, "error": f"Ошибка загрузки обновления: {exc}"}
