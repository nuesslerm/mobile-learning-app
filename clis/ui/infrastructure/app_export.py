"""Builds of the app that run on its scenarios: one skin, for the browser or for Expo Go on iOS."""

import os
from pathlib import Path
import subprocess

from ..application.ports import Document
from .paths import write_document

APP_CONFIG = "app-config.json"
SKINS = ("tamagui", "orca", "rn", "shadcn")
# Expo Go refuses bytecode a newer Hermes wrote.
PLATFORMS = {"browser": ("web",), "ios": ("ios", "--no-bytecode")}


def _expo(app: Path, skin: str, *arguments: str) -> str:
    ran = subprocess.run(
        [app.resolve() / "node_modules/.bin/expo", *arguments], cwd=app, capture_output=True, text=True, check=False,
        env={**os.environ, "CI": "1", "EXPO_PUBLIC_SCENARIOS": "1", "EXPO_PUBLIC_SKIN": skin, "EXPO_PUBLIC_SINGLE_SKIN": "1"})
    if ran.returncode:
        raise ValueError(f"expo {arguments[0]} failed for {skin}: {(ran.stderr or ran.stdout).strip()[-1500:]}")
    return ran.stdout


def build(app: Path, skin: str, platform: str, out: Path) -> Document:
    target, *flags = PLATFORMS[platform]
    out = out.resolve()
    _expo(app, skin, "export", "--platform", target, *flags, "--output-dir", str(out))
    if platform == "ios":
        # An update's manifest carries the app config, and an export does not.
        config = _expo(app, skin, "config", "--json", "--type", "public")
        (out / APP_CONFIG).write_text(config, encoding="utf-8")
    report: Document = {"skin": skin, "platform": platform, "export": str(out)}
    write_document(out / "fixture-build.json", report)
    return report
