"""Single source of truth for Classroom Manager version and GitHub release repo."""

from __future__ import annotations

APP_VERSION = "3.4.2"
GITHUB_REPO = "kir1lka/classroom-manager"
GITHUB_RELEASES_API = f"https://api.github.com/repos/{GITHUB_REPO}/releases/latest"
GITHUB_RELEASES_WEB = f"https://github.com/{GITHUB_REPO}/releases"
