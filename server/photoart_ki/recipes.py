# SPDX-License-Identifier: GPL-3.0-or-later
"""KI-Rezepte je Stil und das Zusammenführen mit den Wünschen aus der App."""

from __future__ import annotations

import json
from dataclasses import dataclass, asdict
from pathlib import Path

RECIPES_PATH = Path(__file__).with_name("recipes.json")


@dataclass(frozen=True)
class Recipe:
    key: str
    label: str
    prompt: str
    negative: str
    strength: float
    form: float
    guidance: float
    steps: int
    focus: bool = False

    def public(self) -> dict:
        return asdict(self)


def load_recipes(path: Path | None = None) -> dict[str, Recipe]:
    data = json.loads((path or RECIPES_PATH).read_text(encoding="utf-8"))
    d = data["defaults"]
    out: dict[str, Recipe] = {}
    for key, s in data["styles"].items():
        out[key] = Recipe(
            key=key,
            label=s.get("label", key),
            prompt=s["prompt"],
            negative=s.get("negative", d["negative"]),
            strength=float(s.get("strength", d["strength"])),
            form=float(s.get("form", d["form"])),
            guidance=float(s.get("guidance", d["guidance"])),
            steps=int(s.get("steps", d["steps"])),
            focus=bool(s.get("focus", False)),
        )
    return out


@dataclass(frozen=True)
class Resolved:
    """Endgültige Parameter eines Auftrags."""

    style: str
    prompt: str
    negative: str
    strength: float
    form: float
    guidance: float
    steps: int
    seed: int
    width: int
    height: int


def _clamp(v: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, v))


def target_size(width: int, height: int, long_edge: int) -> tuple[int, int]:
    """Zielgröße mit der gewünschten langen Kante, Seiten auf Vielfache von 8."""
    long_edge = int(_clamp(long_edge, 512, 2048))
    scale = long_edge / max(width, height)
    w = max(64, round(width * scale / 8) * 8)
    h = max(64, round(height * scale / 8) * 8)
    return w, h


def resolve(
    recipe: Recipe,
    *,
    photo_size: tuple[int, int],
    strength: float | None = None,
    form: float | None = None,
    steps: int | None = None,
    guidance: float | None = None,
    chaos: float = 0.0,
    seed: int = 0,
    prompt_extra: str = "",
    long_edge: int = 1152,
) -> Resolved:
    """Rezept + Regler der App. Eigenwilligkeit gibt der KI mehr Freiheit:
    stärkeres Übermalen, schwächere Konturbindung."""
    chaos = _clamp(chaos, 0.0, 1.0)
    s = recipe.strength if strength is None else strength
    f = recipe.form if form is None else form
    s = _clamp(s + 0.15 * chaos, 0.1, 0.95)
    f = _clamp(f - 0.3 * chaos, 0.0, 1.5)
    prompt = recipe.prompt
    extra = prompt_extra.strip()
    if extra:
        # vorne, damit CLIP (77 Token) die Bildidee nicht abschneidet
        prompt = f"{extra[:300]}, {prompt}"
    w, h = target_size(photo_size[0], photo_size[1], long_edge)
    return Resolved(
        style=recipe.key,
        prompt=prompt,
        negative=recipe.negative,
        strength=s,
        form=f,
        guidance=_clamp(recipe.guidance if guidance is None else guidance, 1.0, 15.0),
        steps=int(_clamp(recipe.steps if steps is None else steps, 4, 80)),
        seed=int(seed) & 0xFFFFFFFF,
        width=w,
        height=h,
    )
