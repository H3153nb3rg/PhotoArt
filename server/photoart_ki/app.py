# SPDX-License-Identifier: GPL-3.0-or-later
"""HTTP-Schnittstelle des Render-Servers (Version 1).

    GET    /v1/info                 Server, Modell, Gerät, Warteschlange
    GET    /v1/styles               KI-Rezepte je Stil
    POST   /v1/jobs                 Auftrag anlegen (JSON, Bilder als Base64)
    GET    /v1/jobs/{id}            Status und Fortschritt
    GET    /v1/jobs/{id}/preview    letztes Zwischenbild (JPEG)
    GET    /v1/jobs/{id}/result     Ergebnis (PNG)
    DELETE /v1/jobs/{id}            abbrechen

Ist ``PHOTOART_TOKEN`` gesetzt, braucht jede Anfrage ``Authorization: Bearer <token>``.
"""

from __future__ import annotations

import argparse
import hmac
import logging
import os
from typing import Literal

from fastapi import Depends, FastAPI, HTTPException, Request, Response
from pydantic import BaseModel, ConfigDict, Field
from pydantic.alias_generators import to_camel

from . import API_VERSION, __version__, stage1
from .backends import Backend, Inputs, make_backend
from .imaging import decode
from .jobs import JobManager
from .recipes import load_recipes, resolve

log = logging.getLogger("photoart_ki")


class JobRequest(BaseModel):
    model_config = ConfigDict(alias_generator=to_camel, populate_by_name=True)

    style: str
    photo: str = Field(description="Foto als Base64 (PNG oder JPEG)")
    underpainting: str | None = Field(None, description="Stufe-1-Ergebnis als Base64")
    stage1: dict | None = Field(None, description="RenderSettings, falls der Server die Untermalung rechnen soll")
    source: Literal["untermalung", "foto"] = "untermalung"
    strength: float | None = Field(None, ge=0.0, le=1.0)
    form: float | None = Field(None, ge=0.0, le=2.0)
    steps: int | None = Field(None, ge=1, le=150)
    guidance: float | None = Field(None, ge=0.0, le=30.0)
    chaos: float = Field(0.0, ge=0.0, le=1.0)
    seed: int = Field(0, ge=0)
    prompt_extra: str = Field("", max_length=500)
    long_edge: int = Field(1152, ge=256, le=2048)


def create_app(backend: Backend | None = None, token: str | None = None) -> FastAPI:
    backend = backend or make_backend()
    token = token if token is not None else os.environ.get("PHOTOART_TOKEN", "")
    recipes = load_recipes()
    jobs = JobManager(backend)
    app = FastAPI(title="PhotoArt Render-Server", version=__version__)

    def auth(request: Request) -> None:
        if not token:
            return
        given = request.headers.get("authorization", "")
        if not hmac.compare_digest(given.encode(), f"Bearer {token}".encode()):
            raise HTTPException(401, "Zugangsschlüssel fehlt oder ist falsch")

    def job_or_404(job_id: str):
        job = jobs.get(job_id)
        if job is None:
            raise HTTPException(404, "Auftrag unbekannt (abgelaufen oder Server neu gestartet)")
        return job

    @app.get("/v1/info", dependencies=[Depends(auth)])
    def info():
        return {
            "name": "PhotoArt Render-Server",
            "version": __version__,
            "api": API_VERSION,
            "busy": jobs.busy(),
            "stage1": stage1.cli_path() is not None,
            **backend.info(),
        }

    @app.get("/v1/styles", dependencies=[Depends(auth)])
    def styles():
        return [r.public() for r in recipes.values()]

    @app.post("/v1/jobs", dependencies=[Depends(auth)], status_code=201)
    def create_job(req: JobRequest):
        recipe = recipes.get(req.style)
        if recipe is None:
            raise HTTPException(400, f"Für den Stil '{req.style}' gibt es noch kein KI-Rezept")
        try:
            photo = decode(req.photo)
        except Exception as e:  # noqa: BLE001
            raise HTTPException(400, f"Foto nicht lesbar: {e}") from e
        params = resolve(
            recipe,
            photo_size=photo.size,
            strength=req.strength,
            form=req.form,
            steps=req.steps,
            guidance=req.guidance,
            chaos=req.chaos,
            seed=req.seed,
            prompt_extra=req.prompt_extra,
            long_edge=req.long_edge,
        )
        if req.source == "foto":
            init = photo
        elif req.underpainting:
            try:
                init = decode(req.underpainting)
            except Exception as e:  # noqa: BLE001
                raise HTTPException(400, f"Untermalung nicht lesbar: {e}") from e
        elif req.stage1 is not None:
            try:
                init = stage1.render(photo, req.stage1, req.long_edge)
            except Exception as e:  # noqa: BLE001
                raise HTTPException(400, str(e)) from e
        else:
            raise HTTPException(400, "Untermalung oder Stufe-1-Einstellungen fehlen (oder source=foto)")
        job = jobs.submit(params, Inputs(photo=photo, init=init))
        return job.public(jobs.position(job))

    @app.get("/v1/jobs/{job_id}", dependencies=[Depends(auth)])
    def job_status(job_id: str):
        job = job_or_404(job_id)
        return job.public(jobs.position(job))

    @app.get("/v1/jobs/{job_id}/preview", dependencies=[Depends(auth)])
    def job_preview(job_id: str):
        job = job_or_404(job_id)
        if not job.preview_jpeg:
            return Response(status_code=204)
        return Response(job.preview_jpeg, media_type="image/jpeg", headers={"X-Preview-Seq": str(job.preview_seq)})

    @app.get("/v1/jobs/{job_id}/result", dependencies=[Depends(auth)])
    def job_result(job_id: str):
        job = job_or_404(job_id)
        if job.state != "done" or job.result_png is None:
            raise HTTPException(409, f"Auftrag ist nicht fertig ({job.state})")
        return Response(job.result_png, media_type="image/png")

    @app.delete("/v1/jobs/{job_id}", dependencies=[Depends(auth)])
    def job_cancel(job_id: str):
        job = jobs.cancel(job_id)
        if job is None:
            raise HTTPException(404, "Auftrag unbekannt")
        return job.public()

    app.state.jobs = jobs
    app.state.backend = backend
    return app


def main() -> None:
    ap = argparse.ArgumentParser(description="PhotoArt Render-Server (Diffusion-Stufe)")
    ap.add_argument("--host", default=os.environ.get("PHOTOART_HOST", "127.0.0.1"),
                    help="Adresse; 0.0.0.0 macht den Server im Netz erreichbar (dann Token setzen!)")
    ap.add_argument("--port", type=int, default=int(os.environ.get("PHOTOART_PORT", "8765")))
    ap.add_argument("--backend", choices=["diffusion", "fake"], default=os.environ.get("PHOTOART_BACKEND", "diffusion"))
    ap.add_argument("--preload", action="store_true", help="Modell sofort laden statt beim ersten Auftrag")
    args = ap.parse_args()
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")

    import uvicorn

    backend = make_backend(args.backend)
    if args.preload and hasattr(backend, "load"):
        log.info("Lade Modell ... (beim ersten Mal werden mehrere GB heruntergeladen)")
        try:
            backend.load()
            log.info("Modell bereit: %s", backend.info())
        except Exception as e:  # noqa: BLE001 - Server läuft weiter, /v1/info zeigt den Fehler
            backend.load_error = f"{type(e).__name__}: {e}"
            log.error("Modell konnte nicht geladen werden: %s", backend.load_error)
    if args.host not in ("127.0.0.1", "localhost", "::1") and not os.environ.get("PHOTOART_TOKEN"):
        log.warning("Server ist im Netz erreichbar, aber PHOTOART_TOKEN ist nicht gesetzt")
    uvicorn.run(create_app(backend), host=args.host, port=args.port, log_level="info")


if __name__ == "__main__":
    main()
