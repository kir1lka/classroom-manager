"""GitHub Releases auto-updater for ClassroomTeacher.exe and ClassroomStudent.exe."""

from __future__ import annotations

import ctypes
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
    """Parse 'v3.5.2' or '3.5.2-beta' into a comparable (major, minor, patch) tuple."""
    nums = [int(x) for x in re.findall(r"\d+", str(raw or ""))]
    while len(nums) < 3:
        nums.append(0)
    return nums[0], nums[1], nums[2]


def is_newer_version(latest: str, current: str = APP_VERSION) -> bool:
    return parse_version(latest) > parse_version(current)


def _can_write_dir(directory: Path) -> bool:
    probe = directory / f".clrmgr_wtest_{os.getpid()}.tmp"
    try:
        probe.write_bytes(b"ok")
        probe.unlink(missing_ok=True)
        return True
    except Exception:
        return False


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


def _download_file(
    download_url: str,
    dest_path: Path,
    on_progress: Callable[[int, int], None] | None = None,
) -> None:
    req = urllib.request.Request(
        download_url,
        headers={"User-Agent": f"ClassroomManager/{APP_VERSION}"},
    )
    try:
        with urllib.request.urlopen(req, timeout=90.0) as resp:
            total = int(resp.headers.get("Content-Length") or 0)
            received = 0
            with dest_path.open("wb") as out:
                while True:
                    chunk = resp.read(256 * 1024)
                    if not chunk:
                        break
                    out.write(chunk)
                    received += len(chunk)
                    if on_progress:
                        on_progress(received, total)
    except Exception:
        # Fallback to Windows PowerShell Invoke-WebRequest (uses Windows system cert store & proxy)
        if sys.platform != "win32":
            raise
        dest_str = str(dest_path).replace("'", "''")
        url_str = download_url.replace("'", "''")
        cmd = (
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; "
            f"Invoke-WebRequest -Uri '{url_str}' -OutFile '{dest_str}' -UseBasicParsing"
        )
        res = subprocess.run(
            ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd],
            creationflags=0x08000000,
            capture_output=True,
            text=True,
            timeout=120,
        )
        if res.returncode != 0 or not dest_path.exists():
            raise RuntimeError(res.stderr.strip() or "PowerShell download failed")


def download_and_apply_update(
    download_url: str,
    on_progress: Callable[[int, int], None] | None = None,
    relaunch: bool = True,
) -> dict[str, object]:
    """Download a new .exe into %TEMP% and schedule an atomic replace + relaunch after process exit."""
    if not getattr(sys, "frozen", False):
        return {
            "ok": False,
            "error": "Автообновление работает в собранной .exe версии (для исходников выполните git pull).",
        }
    if not download_url:
        return {"ok": False, "error": "Не указана ссылка для скачивания обновления."}

    current_exe = Path(sys.executable).resolve()
    pid = os.getpid()
    tmp_dir = Path(tempfile.gettempdir())
    # Always stage in %TEMP% so Program Files permissions never block the download
    staged_exe = tmp_dir / f"clrmgr_staged_{pid}.exe"
    log_path = tmp_dir / "classroom_updater.log"

    try:
        _download_file(download_url, staged_exe, on_progress=on_progress)

        # Basic PE executable sanity check ('MZ' magic + reasonable size)
        with staged_exe.open("rb") as f:
            magic = f.read(2)
        if magic != b"MZ" or staged_exe.stat().st_size < 1_000_000:
            staged_exe.unlink(missing_ok=True)
            return {"ok": False, "error": "Скачанный файл повреждён или не является исполняемым .exe."}

        ps1_path = tmp_dir / f"clrmgr_update_{pid}.ps1"
        staged_str = str(staged_exe).replace("'", "''")
        target_str = str(current_exe).replace("'", "''")
        work_dir_str = str(current_exe.parent).replace("'", "''")
        log_str = str(log_path).replace("'", "''")
        relaunch_ps = (
            f"Start-Process -FilePath '{target_str}' -WorkingDirectory '{work_dir_str}'\r\n"
            if relaunch
            else ""
        )
        script = (
            "$ErrorActionPreference = 'SilentlyContinue'\r\n"
            f"$log = '{log_str}'\r\n"
            f"$targetPid = {pid}\r\n"
            f"$staged = '{staged_str}'\r\n"
            f"$target = '{target_str}'\r\n"
            "Add-Content -Path $log -Value \"$(Get-Date -Format s) START pid=$targetPid target=$target\"\r\n"
            "Wait-Process -Id $targetPid -Timeout 4 -ErrorAction SilentlyContinue\r\n"
            "if (Get-Process -Id $targetPid -ErrorAction SilentlyContinue) {\r\n"
            "  Stop-Process -Id $targetPid -Force -ErrorAction SilentlyContinue\r\n"
            "}\r\n"
            "Start-Sleep -Milliseconds 500\r\n"
            "Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and ($_.ExecutablePath.ToLower() -eq $target.ToLower()) } | ForEach-Object {\r\n"
            "  Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue\r\n"
            "}\r\n"
            "Start-Sleep -Milliseconds 500\r\n"
            "$replaced = $false\r\n"
            "for ($i = 0; $i -lt 30; $i++) {\r\n"
            "  try {\r\n"
            "    if (Test-Path -LiteralPath $staged) {\r\n"
            "      Copy-Item -LiteralPath $staged -Destination $target -Force -ErrorAction Stop\r\n"
            "      Remove-Item -LiteralPath $staged -Force -ErrorAction SilentlyContinue\r\n"
            "      $replaced = $true\r\n"
            "      break\r\n"
            "    }\r\n"
            "  } catch {\r\n"
            "    Add-Content -Path $log -Value \"$(Get-Date -Format s) RETRY $i : $_\"\r\n"
            "    Start-Sleep -Milliseconds 400\r\n"
            "  }\r\n"
            "}\r\n"
            "Add-Content -Path $log -Value \"$(Get-Date -Format s) REPLACED=$replaced\"\r\n"
            f"{relaunch_ps}"
            "Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue\r\n"
        )
        ps1_path.write_text(script, encoding="utf-8")

        ps_args = (
            f'-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "{ps1_path}"'
        )
        if _can_write_dir(current_exe.parent):
            subprocess.Popen(
                [
                    "powershell.exe",
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-File",
                    str(ps1_path),
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=0x08000000,
                close_fds=True,
            )
        else:
            # Target is in a protected folder (e.g. C:\Program Files\...) -> elevate updater via UAC
            rc = ctypes.windll.shell32.ShellExecuteW(
                None, "runas", "powershell.exe", ps_args, None, 0
            )
            if int(rc) <= 32:
                staged_exe.unlink(missing_ok=True)
                return {
                    "ok": False,
                    "error": "Требуются права администратора для замены файла в папке установки.",
                }

        return {
            "ok": True,
            "detail": f"Обновление загружено ({staged_exe.stat().st_size // 1024} КБ), перезапуск...",
        }
    except Exception as exc:
        staged_exe.unlink(missing_ok=True)
        return {"ok": False, "error": f"Ошибка загрузки обновления: {exc}"}
