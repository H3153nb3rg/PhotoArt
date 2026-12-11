# SPDX-License-Identifier: GPL-3.0-or-later
"""Messreihe für den KI-Prototyp.

Rechnet für jedes Testfoto und jeden Fokus-Stil die Stufe-1-Untermalung und
das KI-Ergebnis, misst Zeit und Grafikspeicher und schreibt:

- ``<stil>.jpg``: Kontaktbogen Foto | Stufe 1 | KI je Testfoto
- ``einzelbilder/``: alle Ergebnisse in voller KI-Auflösung
- ``messwerte.csv`` und ``zusammenfassung.md``

Aufruf:  python -m photoart_ki.bench --images testfotos --out messung
"""

from __future__ import annotations

import argparse
import csv
import platform
import statistics
import time
from pathlib import Path

from PIL import Image, ImageOps

from . import stage1
from .backends import Inputs, make_backend
from .imaging import contact_sheet, fit
from .recipes import load_recipes, resolve

EXTS = {".jpg", ".jpeg", ".png", ".tif", ".tiff", ".webp"}


def gpu_name() -> str:
    try:
        import torch

        if torch.cuda.is_available():
            return torch.cuda.get_device_name(0)
        if torch.backends.mps.is_available():
            return "Apple MPS"
    except ImportError:
        pass
    return platform.processor() or "CPU"


def main() -> None:
    recipes = load_recipes()
    focus = [k for k, r in recipes.items() if r.focus]
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--images", required=True, type=Path, help="Ordner mit Testfotos")
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--styles", default=",".join(focus), help=f"Stile, Standard: {','.join(focus)}")
    ap.add_argument("--long-edge", type=int, default=1152)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--backend", default="diffusion", choices=["diffusion", "fake"])
    args = ap.parse_args()

    files = sorted(p for p in args.images.iterdir() if p.suffix.lower() in EXTS)
    if not files:
        raise SystemExit(f"Keine Fotos in {args.images}")
    styles = [s.strip() for s in args.styles.split(",") if s.strip()]
    for s in styles:
        if s not in recipes:
            raise SystemExit(f"Kein KI-Rezept für '{s}'")
    (args.out / "einzelbilder").mkdir(parents=True, exist_ok=True)
    backend = make_backend(args.backend)
    if hasattr(backend, "load"):
        t = time.perf_counter()
        backend.load()
        print(f"Modell geladen in {time.perf_counter() - t:.1f} s")

    rows = []
    photos = {}
    for f in files:
        with Image.open(f) as im:
            photos[f] = ImageOps.exif_transpose(im).convert("RGB")
    warm = True
    for style in styles:
        sheet_rows = []
        for f, photo in photos.items():
            t = time.perf_counter()
            settings = {"layers": [{"style": style, "weight": 1.0}], "strength": 1.0}
            under = stage1.render(photo, settings, args.long_edge)
            t1 = int((time.perf_counter() - t) * 1000)
            p = resolve(recipes[style], photo_size=photo.size, seed=args.seed, long_edge=args.long_edge)
            if warm:  # erster Lauf wärmt Kernel und Caches auf, zählt nicht
                backend.run(p, Inputs(photo=photo, init=under), lambda *_: False)
                warm = False
            out, stats = backend.run(p, Inputs(photo=photo, init=under), lambda *_: False)
            stem = f"{f.stem}_{style}"
            under.save(args.out / "einzelbilder" / f"{stem}_stufe1.png")
            out.save(args.out / "einzelbilder" / f"{stem}_ki.png")
            sheet_rows.append([fit(photo, out.size), fit(under, out.size), out])
            rows.append({
                "foto": f.name, "stil": style, "breite": p.width, "hoehe": p.height,
                "schritte": p.steps, "staerke": p.strength, "formtreue": p.form,
                "stufe1_ms": t1, "ki_ms": stats.millis, "vram_mb": stats.peak_vram_mb or "",
            })
            print(f"{style:<16} {f.name:<28} Stufe 1 {t1/1000:5.1f} s   KI {stats.millis/1000:5.1f} s")
        contact_sheet(sheet_rows, ["Foto", "Stufe 1 (Untermalung)", "KI (Stufe 3)"]).save(
            args.out / f"{style}.jpg", quality=90
        )

    with open(args.out / "messwerte.csv", "w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)

    lines = [
        "# KI-Prototyp: Messreihe", "",
        f"- Gerät: {gpu_name()}",
        f"- Backend: {backend.info().get('model')}",
        f"- Lange Kante: {args.long_edge} px, Seed {args.seed}, {len(files)} Fotos", "",
        "| Stil | KI Median | KI Max | Grafikspeicher max | Ziel < 30 s |",
        "|---|---|---|---|---|",
    ]
    for style in styles:
        ms = [r["ki_ms"] for r in rows if r["stil"] == style]
        vram = [r["vram_mb"] for r in rows if r["stil"] == style and r["vram_mb"] != ""]
        med = statistics.median(ms) / 1000
        lines.append(
            f"| {recipes[style].label} | {med:.1f} s | {max(ms)/1000:.1f} s | "
            f"{(str(max(vram)) + ' MB') if vram else '–'} | {'ja' if max(ms) < 30000 else 'nein'} |"
        )
    lines += ["", "Kontaktbögen: " + ", ".join(f"{s}.jpg" for s in styles)]
    (args.out / "zusammenfassung.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
