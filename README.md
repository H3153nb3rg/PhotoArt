# PhotoArt

Open-Source-Desktop-App, die Fotos lokal in Zeichnungen und Malereien verwandelt: stufenlose Stilstärke, mischbare Stile und Vorher/Nachher-Vergleich. Gebaut mit Tauri und einem Rust-Kern, lokal als Standard, Cloud optional.

- Konzept: [docs/konzept.md](docs/konzept.md)
- Lizenz: [GPL-3.0](LICENSE)

## Stand: Prototyp 0.4 (KI-Prototyp)

Neu in 0.4: **KI-Veredelung** (Render-Stufe 3). Ein Render-Server übermalt die Stufe-1-Untermalung mit Stable Diffusion XL, geführt von den Konturen des Fotos. Lokal mit NVIDIA-GPU oder in der Cloud, derselbe Server. Fokus-Stile für die Messung: Impressionismus, Expressionismus, Aquarell. Mit Blindtest Stufe 1 gegen KI direkt in der App. Details: [docs/ki-prototyp.md](docs/ki-prototyp.md), Server: [server/README.md](server/README.md).

Stufe 1 läuft weiter komplett lokal und ohne KI:

- Foto öffnen (Dialog, Drag-and-Drop oder als Startargument), EXIF-Drehung wird beachtet
- **22 Stile** in vier Gruppen, jeder mit eigenen Reglern (siehe unten)
- **Malgründe**: 10 Papiere (neu: Japanpapier mit Fasern), Leinwände und eine Holztafel mit Relief im Streiflicht. Das Medium reagiert darauf: Grafit, Kohle und Kreide haften auf den Erhebungen, Aquarellpigment sammelt sich in den Tälern, dünne Farbe lässt die Leinwand durchscheinen. Papierton frei wählbar.
- **Pinselstrich-Maler** für die Malstile: Borstenspuren, trockener Pinsel, verjüngte Strichenden, Malmesser (Spachtel)
- **Pinselführung** wählbar: folgt der Form, fester Winkel, Form + Winkel, kreisend, strahlenförmig, Wirbel, chaotisch (auch für die Zeichenstile und den Holzschnitt)
- **Farb- und Mischverhalten**: Nass in nass (der Pinsel nimmt Farbe auf und verstreicht sie), zweifarbig geladener Pinsel und ungemischte Schlieren („Farbstruktur“), Farbe türmt sich zu Graten und Wülsten am Strichende, Glanzlichter auf pastoser Farbe
- **Paletten**: feste Farbstimmungen (Warm, Kühl, Erdtöne, …) und neu aus den Bildfarben: reduziert auf die Hauptfarben oder als Harmonie (komplementär, analog, Triade, split-komplementär) um die Leitfarbe des Fotos
- **Eigenwilligkeit und Variante**: ein globaler Zufallsfaktor verzieht Formen leicht und macht Strichrichtung, -länge, -breite und Farbe unregelmäßiger; „Neue Variante“ zieht bei gleichen Einstellungen eine andere Zufallsfolge
- Stilstärke 0–100 %, Farbtreue, bis zu 3 Stile gewichtet mischen
- Vergleich: Schieberegler, Nebeneinander, nur Ergebnis, Leertaste zeigt das Original
- Export in voller Auflösung als PNG (8 Bit) oder TIFF (16 Bit)
- Stapelverarbeitung über die Kommandozeile `photoart-cli`

| Gruppe | Stile |
|---|---|
| Zeichnung | Bleistift, Kohle, Buntstift, Rötel & Kreide, Tusche (Feder, Lavierung), Radierung |
| Malerei | Aquarell, Gouache, Öl (pastos), Spachtel, Pastell, Tuschmalerei (Sumi-e) |
| Kunstrichtungen | Impressionismus, Postimpressionismus, Pointillismus, Expressionismus, Fauvismus, Kubismus, Alte Meister |
| Grafik | Comic, Holzschnitt, Pop-Art |

Stile sind nach Techniken und Epochen benannt, nicht nach einzelnen Künstlern.

Noch nicht enthalten: Stufe 2 (ONNX-Stiltransfer), Diffusion ohne Python, Masken, Zoom, Verlauf, Projektdateien, Farbprofil-Übernahme beim Export, eigene Presets.

## Unter Windows bauen und starten

Einmalig installieren:

1. **Rust** über [rustup](https://rustup.rs) (Standard-Toolchain `stable-x86_64-pc-windows-msvc`).
2. **Microsoft C++ Build Tools** ([Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)), Workload „Desktopentwicklung mit C++“.
3. **Node.js** 20 oder neuer ([nodejs.org](https://nodejs.org)), nur für das Tauri-Kommandozeilenwerkzeug.
4. **WebView2** ist unter Windows 10/11 vorinstalliert.

Dann im Projektordner (PowerShell oder Eingabeaufforderung):

```powershell
npm install          # installiert @tauri-apps/cli
npm run dev          # baut und startet die App im Entwicklungsmodus
```

Der erste Build dauert einige Minuten, danach geht es schnell. Ein Foto lässt sich auch direkt mitgeben:

```powershell
cargo run -p photoart -- C:\Pfad\zu\foto.jpg
```

Installer bauen (landet in `target\release\bundle\nsis\`):

```powershell
npm run build -- --bundles nsis
```

Ohne eigenen Build: Die CI baut bei jedem Pull Request einen Windows-Installer. Er liegt unter **Actions → CI → Artifacts → PhotoArt-Windows** zum Download. Der Installer ist nicht signiert, Windows SmartScreen warnt deshalb („Weitere Informationen → Trotzdem ausführen“).

Unter Linux werden zusätzlich die WebKitGTK-Pakete gebraucht (siehe [Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/)), macOS braucht die Xcode Command Line Tools.

## Kommandozeile und Stapelverarbeitung

```powershell
cargo run --release -p photoart-cli -- --list
cargo run --release -p photoart-cli -- -s oil -p impasto=85 -p palette=Erdtöne -u canvas -o ausgabe foto.jpg
cargo run --release -p photoart-cli -- -s expressionismus -p direction=Wirbel -p palette="Harmonie: komplementär" -x 40 --seed 2 foto.jpg
cargo run --release -p photoart-cli -- -s aquarell:60 -s tusche:40 -t 80 -f tiff -o ausgabe C:\Fotos\*.jpg
cargo run --release -p photoart-cli -- -s impressionism --ki http://127.0.0.1:8765 --ki-strength 55 -o ausgabe C:\Fotos\*.jpg
```

Mit `--ki` geht jedes Bild nach Stufe 1 an den Render-Server (siehe `--help` für alle `--ki-…`-Optionen).

| Option | Bedeutung |
|---|---|
| `-s STIL[:GEWICHT]` | Stil hinzufügen (bis zu 3), Gewicht 0–100 |
| `-p NAME=WERT` | Regler für den zuletzt genannten Stil, Auswahlfelder auch per Name |
| `-u GRUND` | Malgrund, z. B. `canvas`, `watercolorPaper`, `pastelPaper` |
| `--tone TON` | Papierton, z. B. `Sand` oder `#e8dcc0` |
| `-r PROZENT` | Reliefstärke des Malgrunds (Standard 60) |
| `-t PROZENT` | Stilstärke (Standard 100) |
| `-c PROZENT` | Farbtreue zum Original (Standard 0) |
| `-x PROZENT` | Eigenwilligkeit (Standard 0) |
| `--seed ZAHL` | Variante; Dateiname bekommt `_vZAHL` |
| `-f png\|png16\|tiff` | Ausgabeformat (Standard png) |
| `-o ORDNER` | Zielordner, sonst neben dem Original |

`--list` zeigt alle Stile mit ihren Reglern, Malgründe und Papiertöne.

In PowerShell werden Platzhalter wie `*.jpg` nicht automatisch erweitert; dort `(Get-ChildItem C:\Fotos\*.jpg).FullName` übergeben.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/photoart-core` | Rust-Kern: Bildpuffer, Malgründe (`substrate.rs`), Richtungsfeld und Strichtexturen (`field.rs`), Pinselstrich-Maler (`painter.rs`), Farbverhalten (`color.rs`), Stile (`filters/`, Katalog in `style.rs`), Mischung, Ein-/Ausgabe (mit Tests) |
| `crates/photoart-cli` | Kommandozeile, auch für Stapelverarbeitung |
| `src-tauri` | Tauri-App: Befehle für Öffnen, Vorschau, Stilkacheln, Export |
| `ui` | Oberfläche (HTML, CSS, JavaScript ohne Build-Schritt) |

Die Stile rechnen auflösungsunabhängig: Die Vorschau (lange Kante 1400 px) sieht wie das Endergebnis in voller Auflösung aus. Der Pinselstrich-Maler plant die Striche auf einer Analysefassung und rastert sie im Export nur feiner, so entstehen dieselben Striche. Stilergebnisse der Vorschau werden zwischengespeichert, daher reagieren Stärke, Farbtreue und Mischung ohne Neuberechnung.

Tests: `cargo test --workspace`

Alle Abhängigkeiten stehen unter GPL-verträglichen Lizenzen (MIT, Apache-2.0, BSD, Zlib, MPL-2.0, Unicode).
