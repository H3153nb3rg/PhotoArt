# SPDX-License-Identifier: GPL-3.0-or-later
"""Bildhilfen: Dekodieren, Skalieren, Kantenbild für ControlNet, Kontaktbögen."""

from __future__ import annotations

import base64
import io

import numpy as np
from PIL import Image, ImageOps

MAX_PIXELS = 40_000_000
Image.MAX_IMAGE_PIXELS = MAX_PIXELS


def decode(data: str | bytes) -> Image.Image:
    """Base64 oder rohe Bytes (PNG/JPEG/...) zu RGB, EXIF-Drehung beachtet."""
    raw = base64.b64decode(data, validate=False) if isinstance(data, str) else data
    img = Image.open(io.BytesIO(raw))
    img = ImageOps.exif_transpose(img)
    return img.convert("RGB")


def encode_png(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="PNG", compress_level=3)
    return buf.getvalue()


def encode_jpeg(img: Image.Image, quality: int = 85) -> bytes:
    buf = io.BytesIO()
    img.convert("RGB").save(buf, format="JPEG", quality=quality)
    return buf.getvalue()


def fit(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    if img.size == size:
        return img
    return img.resize(size, Image.Resampling.LANCZOS)


def canny(img: Image.Image, detail: float = 0.5) -> Image.Image:
    """Kantenbild des Fotos. Schwellen aus dem Median der Helligkeit;
    detail 0..1 = wenige, kräftige bis viele, feine Kanten."""
    import cv2

    gray = np.asarray(img.convert("L"))
    gray = cv2.GaussianBlur(gray, (0, 0), 1.2)
    med = float(np.median(gray))
    sigma = 0.6 - 0.4 * detail
    lo = int(max(10, (1.0 - sigma) * med))
    hi = int(min(255, max(lo + 30, (1.0 + sigma) * med)))
    edges = cv2.Canny(gray, lo, hi)
    return Image.fromarray(np.stack([edges] * 3, axis=-1))


def contact_sheet(rows: list[list[Image.Image]], labels: list[str], cell: int = 512) -> Image.Image:
    """Raster aus gleich hohen Zellen (z. B. Foto | Stufe 1 | KI je Zeile)."""
    from PIL import ImageDraw

    cols = max(len(r) for r in rows)
    scaled = [[im.resize((round(im.width * cell / im.height), cell), Image.Resampling.LANCZOS) for im in r] for r in rows]
    col_w = [max((r[c].width for r in scaled if c < len(r)), default=cell) for c in range(cols)]
    head = 34
    sheet = Image.new("RGB", (sum(col_w) + 8 * (cols + 1), head + len(rows) * (cell + 8) + 8), (28, 28, 30))
    draw = ImageDraw.Draw(sheet)
    x = 8
    for c in range(cols):
        if c < len(labels):
            draw.text((x + 4, 10), labels[c], fill=(230, 230, 230))
        x += col_w[c] + 8
    y = head
    for r in scaled:
        x = 8
        for c, im in enumerate(r):
            sheet.paste(im, (x, y))
            x += col_w[c] + 8
        y += cell + 8
    return sheet
