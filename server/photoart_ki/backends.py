# SPDX-License-Identifier: GPL-3.0-or-later
"""Rechen-Backends der Diffusion-Stufe.

- ``DiffusionBackend``: SDXL als Bild-zu-Bild mit ControlNet (Canny) über
  diffusers/PyTorch. Braucht eine GPU (CUDA, Apple MPS), läuft notfalls auf
  der CPU, dann aber in Minuten statt Sekunden.
- ``FakeBackend``: rechnet ohne Modell einen einfachen Effekt. Für Tests, CI
  und um die App ohne GPU auszuprobieren.
"""

from __future__ import annotations

import os
import time
from dataclasses import dataclass, field
from typing import Callable, Protocol

from PIL import Image, ImageEnhance, ImageFilter

from .imaging import canny, fit
from .recipes import Resolved


class Cancelled(Exception):
    pass


# Fortschritt: (Schritt, Schritte gesamt, Zwischenbild oder None) -> True = abbrechen
Progress = Callable[[int, int, "Image.Image | None"], bool]


@dataclass
class Inputs:
    photo: Image.Image
    init: Image.Image  # Untermalung (Stufe 1) oder das Foto selbst


@dataclass
class Stats:
    millis: int = 0
    peak_vram_mb: int | None = None
    extra: dict = field(default_factory=dict)


class Backend(Protocol):
    name: str

    def info(self) -> dict: ...

    def run(self, p: Resolved, inputs: Inputs, progress: Progress) -> tuple[Image.Image, Stats]: ...


def denoise_steps(steps: int, strength: float) -> int:
    """So viele Schritte rechnet diffusers bei Bild-zu-Bild tatsächlich."""
    return max(1, min(int(steps * strength), steps))


class FakeBackend:
    """Ohne Modell: Untermalung leicht verwischt und mit Kanten betont."""

    name = "fake"

    def __init__(self, delay: float | None = None):
        self.delay = float(os.environ.get("PHOTOART_FAKE_DELAY", "0.05")) if delay is None else delay

    def info(self) -> dict:
        return {"backend": self.name, "model": "keins (Testmodus)", "device": "cpu", "ready": True}

    def run(self, p: Resolved, inputs: Inputs, progress: Progress) -> tuple[Image.Image, Stats]:
        start = time.perf_counter()
        size = (p.width, p.height)
        init = fit(inputs.init, size)
        total = denoise_steps(p.steps, p.strength)
        out = init
        for i in range(total):
            time.sleep(self.delay)
            if progress(i + 1, total, out.resize((max(1, p.width // 4), max(1, p.height // 4))) if i % 2 else None):
                raise Cancelled()
        out = init.filter(ImageFilter.ModeFilter(size=max(3, int(9 * p.strength)) | 1))
        out = ImageEnhance.Color(out).enhance(1.0 + 0.4 * p.strength)
        edges = canny(fit(inputs.photo, size)).convert("L").filter(ImageFilter.GaussianBlur(0.8))
        dark = Image.new("RGB", size, (40, 30, 30))
        out = Image.composite(dark, out, edges.point(lambda v: int(v * 0.35 * p.form)))
        return out, Stats(millis=int((time.perf_counter() - start) * 1000))


# Näherung Latent -> RGB für SDXL-Zwischenbilder (ohne teuren VAE-Lauf)
_SDXL_RGB = [
    [0.3651, 0.4232, 0.4341],
    [-0.2533, -0.0042, 0.1068],
    [0.1076, 0.1111, -0.0362],
    [-0.3165, -0.2492, -0.2188],
]
_SDXL_BIAS = [0.1084, -0.0175, -0.0011]


def _env(name: str, default: str) -> str:
    v = os.environ.get(name, "").strip()
    return v or default


class DiffusionBackend:
    name = "diffusion"

    def __init__(self):
        self.model = _env("PHOTOART_MODEL", "stabilityai/stable-diffusion-xl-base-1.0")
        self.controlnet = _env("PHOTOART_CONTROLNET", "diffusers/controlnet-canny-sdxl-1.0")
        self.vae = _env("PHOTOART_VAE", "madebyollama/sdxl-vae-fp16-fix")
        self.offload = _env("PHOTOART_OFFLOAD", "auto")  # auto | on | off
        self.pipe = None
        self.device = None
        self.dtype = None
        self.vram_mb = None
        self.load_error: str | None = None

    # ---------- Laden ----------

    @staticmethod
    def _pretrained(cls, repo: str, dtype, fp16: bool):
        """Lädt bevorzugt die fp16-Variante, sonst die volle."""
        if fp16:
            try:
                return cls.from_pretrained(repo, torch_dtype=dtype, variant="fp16", use_safetensors=True)
            except (OSError, ValueError):
                pass
        return cls.from_pretrained(repo, torch_dtype=dtype, use_safetensors=True)

    def load(self) -> None:
        if self.pipe is not None:
            return
        import torch
        from diffusers import AutoencoderKL, ControlNetModel, StableDiffusionXLControlNetImg2ImgPipeline

        if torch.cuda.is_available():
            self.device = "cuda"
            self.vram_mb = torch.cuda.get_device_properties(0).total_memory // 2**20
        elif getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
            self.device = "mps"
        else:
            self.device = "cpu"
        fp16 = self.device != "cpu"
        self.dtype = torch.float16 if fp16 else torch.float32

        controlnet = self._pretrained(ControlNetModel, self.controlnet, self.dtype, fp16)
        vae = AutoencoderKL.from_pretrained(self.vae, torch_dtype=self.dtype)
        try:
            pipe = StableDiffusionXLControlNetImg2ImgPipeline.from_pretrained(
                self.model, controlnet=controlnet, vae=vae, torch_dtype=self.dtype,
                variant="fp16" if fp16 else None, use_safetensors=True,
            )
        except (OSError, ValueError):
            pipe = StableDiffusionXLControlNetImg2ImgPipeline.from_pretrained(
                self.model, controlnet=controlnet, vae=vae, torch_dtype=self.dtype, use_safetensors=True,
            )
        pipe.set_progress_bar_config(disable=True)
        offload = self.offload == "on" or (
            self.offload == "auto" and self.device == "cuda" and (self.vram_mb or 0) < 11000
        )
        if offload and self.device == "cuda":
            # 8-GB-Karten: Teilmodelle wandern nur bei Bedarf auf die GPU
            pipe.enable_model_cpu_offload()
        else:
            pipe.to(self.device)
        pipe.vae.enable_tiling()
        self.pipe = pipe
        self.offloaded = offload

    def info(self) -> dict:
        return {
            "backend": self.name,
            "model": self.model,
            "controlnet": self.controlnet,
            "device": self.device or "noch nicht geladen",
            "vramMb": self.vram_mb,
            "ready": self.pipe is not None,
            "error": self.load_error,
        }

    # ---------- Rechnen ----------

    def _preview(self, latents) -> Image.Image:
        import torch

        lat = latents[0].float().cpu()
        f = torch.tensor(_SDXL_RGB)
        rgb = torch.einsum("chw,cr->hwr", lat, f) + torch.tensor(_SDXL_BIAS)
        arr = (((rgb + 1.0) / 2.0).clamp(0, 1) * 255).byte().numpy()
        return Image.fromarray(arr)

    def run(self, p: Resolved, inputs: Inputs, progress: Progress) -> tuple[Image.Image, Stats]:
        import torch

        try:
            self.load()
        except Exception as e:  # Modell fehlt, kein Netz, zu wenig Speicher ...
            self.load_error = f"{type(e).__name__}: {e}"
            raise
        size = (p.width, p.height)
        init = fit(inputs.init, size)
        control = canny(fit(inputs.photo, size))
        total = denoise_steps(p.steps, p.strength)
        state = {"cancel": False}

        def on_step(pipe, step, timestep, kw):
            preview = self._preview(kw["latents"]) if step % 3 == 2 else None
            if progress(step + 1, total, preview):
                state["cancel"] = True
                pipe._interrupt = True
            return kw

        if self.device == "cuda":
            torch.cuda.reset_peak_memory_stats()
        start = time.perf_counter()
        with torch.inference_mode():
            out = self.pipe(
                prompt=p.prompt,
                negative_prompt=p.negative,
                image=init,
                control_image=control,
                width=p.width,
                height=p.height,
                strength=p.strength,
                num_inference_steps=p.steps,
                guidance_scale=p.guidance,
                controlnet_conditioning_scale=p.form,
                generator=torch.Generator(device="cpu").manual_seed(p.seed),
                callback_on_step_end=on_step,
                callback_on_step_end_tensor_inputs=["latents"],
            ).images[0]
        if state["cancel"]:
            raise Cancelled()
        stats = Stats(millis=int((time.perf_counter() - start) * 1000))
        if self.device == "cuda":
            stats.peak_vram_mb = torch.cuda.max_memory_allocated() // 2**20
        return out, stats


def make_backend(name: str | None = None) -> Backend:
    name = (name or os.environ.get("PHOTOART_BACKEND", "diffusion")).lower()
    if name == "fake":
        return FakeBackend()
    if name == "diffusion":
        return DiffusionBackend()
    raise ValueError(f"Unbekanntes Backend '{name}' (diffusion oder fake)")
