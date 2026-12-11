# SPDX-License-Identifier: GPL-3.0-or-later
"""API-Tests mit dem Fake-Backend (ohne GPU und ohne Modell)."""

import base64
import io
import time

import pytest
from fastapi.testclient import TestClient
from PIL import Image

from photoart_ki.app import create_app
from photoart_ki.backends import FakeBackend
from photoart_ki.recipes import load_recipes, resolve, target_size


def b64(img: Image.Image) -> str:
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return base64.b64encode(buf.getvalue()).decode()


def photo(w=320, h=200):
    img = Image.new("RGB", (w, h), (90, 140, 200))
    for x in range(w // 3, 2 * w // 3):
        for y in range(h // 4, 3 * h // 4):
            img.putpixel((x, y), (220, 120, 40))
    return img


@pytest.fixture
def client():
    return TestClient(create_app(FakeBackend(delay=0.005), token=""))


def wait(client, job_id, headers=None, timeout=10):
    end = time.time() + timeout
    while time.time() < end:
        st = client.get(f"/v1/jobs/{job_id}", headers=headers).json()
        if st["state"] in ("done", "failed", "cancelled"):
            return st
        time.sleep(0.02)
    raise AssertionError("Auftrag wurde nicht fertig")


def test_recipes_focus_styles():
    r = load_recipes()
    assert {k for k, v in r.items() if v.focus} == {"impressionism", "expressionism", "watercolor"}
    for rec in r.values():
        assert 0 < rec.strength < 1 and rec.prompt


def test_target_size_multiple_of_8():
    w, h = target_size(4000, 3000, 1152)
    assert (w, h) == (1152, 864)
    w, h = target_size(1000, 1333, 1000)
    assert w % 8 == 0 and h % 8 == 0 and h == 1000


def test_chaos_loosens():
    rec = load_recipes()["impressionism"]
    a = resolve(rec, photo_size=(100, 100))
    b = resolve(rec, photo_size=(100, 100), chaos=1.0)
    assert b.strength > a.strength and b.form < a.form


def test_info_and_styles(client):
    info = client.get("/v1/info").json()
    assert info["backend"] == "fake" and info["api"] == 1
    keys = {s["key"] for s in client.get("/v1/styles").json()}
    assert {"impressionism", "watercolor", "expressionism"} <= keys


def test_job_roundtrip(client):
    p = photo()
    r = client.post("/v1/jobs", json={"style": "watercolor", "photo": b64(p), "underpainting": b64(p), "seed": 3, "longEdge": 512})
    assert r.status_code == 201, r.text
    job = r.json()
    st = wait(client, job["id"])
    assert st["state"] == "done" and st["step"] == st["steps"] > 0
    res = client.get(f"/v1/jobs/{job['id']}/result")
    assert res.headers["content-type"] == "image/png"
    out = Image.open(io.BytesIO(res.content))
    assert out.size == (512, 320)


def test_unknown_style_and_missing_underpainting(client):
    p = b64(photo())
    assert client.post("/v1/jobs", json={"style": "comic", "photo": p, "underpainting": p}).status_code == 400
    assert client.post("/v1/jobs", json={"style": "oil", "photo": p}).status_code == 400
    assert client.post("/v1/jobs", json={"style": "oil", "photo": p, "source": "foto"}).status_code == 201


def test_cancel():
    client = TestClient(create_app(FakeBackend(delay=0.2), token=""))
    p = b64(photo())
    job = client.post("/v1/jobs", json={"style": "oil", "photo": p, "underpainting": p, "steps": 40, "strength": 0.9}).json()
    time.sleep(0.3)
    client.delete(f"/v1/jobs/{job['id']}")
    assert wait(client, job["id"])["state"] == "cancelled"
    assert client.get(f"/v1/jobs/{job['id']}/result").status_code == 409


def test_token():
    client = TestClient(create_app(FakeBackend(delay=0.0), token="geheim"))
    assert client.get("/v1/info").status_code == 401
    assert client.get("/v1/info", headers={"Authorization": "Bearer falsch"}).status_code == 401
    assert client.get("/v1/info", headers={"Authorization": "Bearer geheim"}).status_code == 200
