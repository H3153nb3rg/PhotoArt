# SPDX-License-Identifier: GPL-3.0-or-later
"""Auftragswarteschlange: ein Arbeitsthread, weil eine GPU ohnehin nur ein
Diffusionsbild zur Zeit sinnvoll rechnet."""

from __future__ import annotations

import logging
import queue
import threading
import time
import traceback
import uuid
from dataclasses import dataclass, field

from PIL import Image

from .backends import Backend, Cancelled, Inputs
from .imaging import encode_jpeg, encode_png
from .recipes import Resolved

log = logging.getLogger("photoart_ki")

KEEP_FINISHED = 16


@dataclass
class Job:
    id: str
    params: Resolved
    inputs: Inputs | None
    state: str = "queued"  # queued | running | done | failed | cancelled
    step: int = 0
    steps: int = 0
    error: str | None = None
    created: float = field(default_factory=time.time)
    started: float | None = None
    finished: float | None = None
    result_png: bytes | None = None
    preview_jpeg: bytes | None = None
    preview_seq: int = 0
    stats: dict = field(default_factory=dict)
    cancel: threading.Event = field(default_factory=threading.Event)

    def public(self, position: int | None = None) -> dict:
        now = time.time()
        return {
            "id": self.id,
            "state": self.state,
            "step": self.step,
            "steps": self.steps,
            "queuePosition": position,
            "error": self.error,
            "elapsedMs": int(((self.finished or now) - (self.started or now)) * 1000),
            "previewSeq": self.preview_seq,
            "width": self.params.width,
            "height": self.params.height,
            "params": {
                "style": self.params.style,
                "strength": self.params.strength,
                "form": self.params.form,
                "guidance": self.params.guidance,
                "steps": self.params.steps,
                "seed": self.params.seed,
            },
            "stats": self.stats,
        }


class JobManager:
    def __init__(self, backend: Backend):
        self.backend = backend
        self.jobs: dict[str, Job] = {}
        self.order: list[str] = []
        self.lock = threading.Lock()
        self.queue: queue.Queue[str] = queue.Queue()
        self.worker = threading.Thread(target=self._work, name="photoart-ki-worker", daemon=True)
        self.worker.start()

    def submit(self, params: Resolved, inputs: Inputs) -> Job:
        job = Job(id=uuid.uuid4().hex[:16], params=params, inputs=inputs)
        with self.lock:
            self.jobs[job.id] = job
            self.order.append(job.id)
            self._prune()
        self.queue.put(job.id)
        return job

    def get(self, job_id: str) -> Job | None:
        with self.lock:
            return self.jobs.get(job_id)

    def position(self, job: Job) -> int | None:
        if job.state != "queued":
            return None
        with self.lock:
            waiting = [j for j in self.order if self.jobs[j].state == "queued"]
        return waiting.index(job.id) + 1 if job.id in waiting else None

    def cancel(self, job_id: str) -> Job | None:
        job = self.get(job_id)
        if job:
            job.cancel.set()
            if job.state == "queued":
                self._finish(job, "cancelled")
        return job

    def busy(self) -> int:
        with self.lock:
            return sum(1 for j in self.jobs.values() if j.state in ("queued", "running"))

    def _prune(self) -> None:
        done = [j for j in self.order if self.jobs[j].state in ("done", "failed", "cancelled")]
        for jid in done[: max(0, len(done) - KEEP_FINISHED)]:
            self.order.remove(jid)
            del self.jobs[jid]

    def _finish(self, job: Job, state: str, error: str | None = None) -> None:
        job.state = state
        job.error = error
        job.finished = time.time()
        job.inputs = None  # Fotos nicht länger als nötig im Speicher halten

    def _work(self) -> None:
        while True:
            job_id = self.queue.get()
            job = self.get(job_id)
            if job is None or job.state != "queued":
                continue
            job.state = "running"
            job.started = time.time()

            def progress(step: int, total: int, preview: Image.Image | None) -> bool:
                job.step, job.steps = step, total
                if preview is not None:
                    job.preview_jpeg = encode_jpeg(preview, 80)
                    job.preview_seq += 1
                return job.cancel.is_set()

            try:
                img, stats = self.backend.run(job.params, job.inputs, progress)
                job.result_png = encode_png(img)
                job.stats = {"millis": stats.millis, "peakVramMb": stats.peak_vram_mb, **stats.extra}
                job.step = job.steps
                self._finish(job, "done")
                log.info("Auftrag %s fertig: %s, %d ms", job.id, job.params.style, stats.millis)
            except Cancelled:
                self._finish(job, "cancelled")
            except Exception as e:  # noqa: BLE001 - Fehler gehen an die App
                log.error("Auftrag %s fehlgeschlagen\n%s", job.id, traceback.format_exc())
                self._finish(job, "failed", f"{type(e).__name__}: {e}")
