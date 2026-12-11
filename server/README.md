# PhotoArt Render-Server (Render-Stufe 3, Diffusion)

Der Render-Server übermalt die Stufe-1-Untermalung der App mit einem Diffusionsmodell. Lokal und in der Cloud ist es derselbe Server, die App kennt nur seine Adresse.

```
App (Tauri, Rust-Kern)                          Render-Server (Python, diffusers)
  Stufe 1 rechnen (Malgrund, Palette,   ──JSON──▶  SDXL Bild-zu-Bild
  Pinselführung, Eigenwilligkeit)        Foto +     + ControlNet (Kanten des Fotos)
  in KI-Größe als Untermalung            Untermalung + Stilrezept (recipes.json)
                                        ◀──PNG───  Ergebnis, Zwischenbilder, Fortschritt
```

- **Modell:** Stable Diffusion XL 1.0 als Bild-zu-Bild, ControlNet „Canny“ hält die Konturen des Fotos, VAE in fp16-tauglicher Fassung. Alles über Umgebungsvariablen austauschbar (siehe unten).
- **Stilrezepte:** [`photoart_ki/recipes.json`](photoart_ki/recipes.json), ein Eintrag je Stil (Prompt, Übermalen, Formtreue, Schritte). Prompts beschreiben Technik und Epoche, keine Künstlernamen. Neue Stile brauchen kein App-Update.
- **Rust-Kern im Server:** Das Docker-Image enthält `photoart-cli`. Wer den Server direkt anspricht, kann statt einer Untermalung die Stufe-1-Einstellungen schicken.

## Voraussetzungen

| Hardware | Ergebnis |
|---|---|
| NVIDIA-GPU mit 8 GB (RTX 3060/4060) | läuft, Teilmodelle werden bei Bedarf ausgelagert; Ziel unter 30 s je Bild |
| NVIDIA-GPU mit 12 GB und mehr | läuft komplett auf der GPU, deutlich schneller |
| Apple Silicon mit 16 GB | läuft über MPS (ohne Docker starten) |
| nur CPU | technisch möglich, aber mehrere Minuten je Bild; dafür ist der Cloud-Weg gedacht |

Beim ersten Start lädt der Server rund 10 GB Modelldaten von Hugging Face und legt sie im Ordner `HF_HOME` (Docker: Volume `photoart-models`) ab. Danach läuft er offline.

## Start mit Docker (Windows, Linux)

Windows: [Docker Desktop](https://www.docker.com/products/docker-desktop/) mit WSL 2 und ein aktueller NVIDIA-Treiber reichen, die GPU wird durchgereicht.

```powershell
docker compose -f docker/compose.yaml up --build
```

Der Server lauscht dann auf `http://127.0.0.1:8765`. Die App verbindet sich beim Start von selbst.

Ohne GPU zum Ausprobieren der Oberfläche (rechnet einen einfachen Effekt statt KI):

```powershell
docker build -f docker/render-server.Dockerfile -t photoart-render .
docker run --rm -p 127.0.0.1:8765:8765 -e PHOTOART_BACKEND=fake photoart-render
```

## Start ohne Docker (Python)

```powershell
cd server
python -m venv .venv
.venv\Scripts\activate
pip install torch --index-url https://download.pytorch.org/whl/cu124   # passend zur GPU, siehe pytorch.org
pip install ".[diffusion]"
photoart-ki --preload
```

`photoart-ki --backend fake` startet den Testmodus ohne Modell und ohne PyTorch.

## In der Cloud

1. Einen GPU-Server mieten (z. B. mit RTX 4090 oder L4), Docker mit NVIDIA-Unterstützung.
2. Image bauen oder das Image aus der CI nehmen (`ghcr.io/h3153nb3rg/photoart-render`, nach dem Merge auf `main`).
3. Mit Zugangsschlüssel starten, nur über HTTPS (Reverse-Proxy wie Caddy) ins Netz geben:
   ```bash
   docker run -d --gpus all -p 8765:8765 -e PHOTOART_TOKEN=<langer-zufälliger-schlüssel> \
     -v photoart-models:/models ghcr.io/h3153nb3rg/photoart-render
   ```
4. In der App unter **KI-Veredelung → Render-Server** Adresse und Schlüssel eintragen. Die Kopfleiste zeigt dann „KI: <server>“ statt „Lokal“, weil das Foto den Rechner verlässt.

## Einstellungen

| Variable | Standard | Bedeutung |
|---|---|---|
| `PHOTOART_BACKEND` | `diffusion` | `fake` = Testmodus ohne Modell |
| `PHOTOART_MODEL` | `stabilityai/stable-diffusion-xl-base-1.0` | Basismodell (Hugging-Face-Name oder Ordner) |
| `PHOTOART_CONTROLNET` | `diffusers/controlnet-canny-sdxl-1.0` | ControlNet für die Konturen |
| `PHOTOART_VAE` | `madebyollama/sdxl-vae-fp16-fix` | VAE |
| `PHOTOART_OFFLOAD` | `auto` | `auto` lagert bei unter 11 GB Grafikspeicher aus, `on`/`off` erzwingt |
| `PHOTOART_TOKEN` | leer | Zugangsschlüssel; Pflicht, sobald der Server im Netz erreichbar ist |
| `PHOTOART_HOST`, `PHOTOART_PORT` | `127.0.0.1`, `8765` | Adresse |
| `PHOTOART_CLI` | `photoart-cli` im Pfad | Rust-Kern für serverseitige Untermalung |
| `HF_HOME` | Benutzerordner | Ablage der Modelldaten |

## Messreihe

```powershell
photoart-ki-bench --images testfotos --out messung
```

Rechnet für jedes Foto die drei Fokus-Stile, misst Zeit und Grafikspeicher und schreibt Kontaktbögen (Foto | Stufe 1 | KI), `messwerte.csv` und `zusammenfassung.md`. Was gemessen wird und ab wann sich KI lohnt: [docs/ki-prototyp.md](../docs/ki-prototyp.md).

## Schnittstelle

Siehe Kopf von [`photoart_ki/app.py`](photoart_ki/app.py). Kurz: `POST /v1/jobs` mit Stil, Foto und Untermalung (Base64), dann `GET /v1/jobs/{id}` abfragen, Zwischenbilder unter `/preview`, Ergebnis unter `/result`, Abbrechen mit `DELETE`.

## Lizenzen

Der Server-Code steht wie die App unter GPL-3.0-or-later. Die Python-Bibliotheken (PyTorch BSD, diffusers/transformers/accelerate Apache-2.0, FastAPI/uvicorn MIT/BSD, OpenCV Apache-2.0, Pillow HPND, NumPy BSD) sind GPL-kompatibel. Die Modellgewichte sind nicht Teil des Repos und werden beim ersten Start vom Nutzer selbst geladen: SDXL 1.0 und das ControlNet stehen unter CreativeML Open RAIL++-M (Nutzungsbeschränkungen, kommerzielle Nutzung der Bilder erlaubt), die VAE unter MIT. Vor einem öffentlichen Release wird das im Konzept unter „Lizenzen aller Modelle geklärt“ abgehakt.
