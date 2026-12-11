# SPDX-License-Identifier: GPL-3.0-or-later
"""Stufe 1 auf dem Server: ruft den Rust-Kern über ``photoart-cli`` auf.

Die App schickt ihre Untermalung normalerweise mit. Wer den Server direkt
anspricht (Stapel, Messreihe), kann stattdessen die Stufe-1-Einstellungen
schicken, dann rechnet der Server die Untermalung selbst.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image


def cli_path() -> str | None:
    return os.environ.get("PHOTOART_CLI") or shutil.which("photoart-cli")


def render(photo: Image.Image, settings: dict, long_edge: int) -> Image.Image:
    """Rendert die Stufe-1-Untermalung mit den Einstellungen der App
    (``RenderSettings`` als JSON) in der Größe des KI-Laufs."""
    cli = cli_path()
    if not cli:
        raise RuntimeError("photoart-cli nicht gefunden (PHOTOART_CLI setzen oder Untermalung mitschicken)")
    with tempfile.TemporaryDirectory(prefix="photoart-") as tmp:
        src = Path(tmp, "foto.png")
        dst = Path(tmp, "stufe1.png")
        cfg = Path(tmp, "settings.json")
        photo.save(src)
        cfg.write_text(json.dumps(settings), encoding="utf-8")
        cmd = [cli, "--settings", str(cfg), "--max-edge", str(long_edge), "--output", str(dst), str(src)]
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
        if res.returncode != 0:
            raise RuntimeError(f"Stufe 1 fehlgeschlagen: {res.stderr.strip() or res.stdout.strip()}")
        with Image.open(dst) as im:
            return im.convert("RGB")
