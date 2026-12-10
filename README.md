# PhotoArt

Open-Source-Desktop-App, die Fotos lokal in Zeichnungen und Malereien verwandelt: stufenlose Stilstärke, mischbare Stile und Vorher/Nachher-Vergleich. Gebaut mit Tauri und einem Rust-Kern, lokal als Standard, Cloud optional.

- Konzept: [docs/konzept.md](docs/konzept.md)
- Lizenz: [GPL-3.0](LICENSE)

## Stand: Prototyp 0.1

Der erste Prototyp deckt den Kernablauf ab, komplett lokal und ohne KI:

- Foto öffnen (Dialog, Drag-and-Drop oder als Startargument), EXIF-Drehung wird beachtet
- 5 klassische Stile (Render-Stufe 1): Bleistift, Tusche, Aquarell, Öl, Comic
- Stilkacheln zeigen das eigene Foto im jeweiligen Stil
- Stilstärke 0–100 %, Farbtreue (Originalfarben übernehmen, z. B. für Buntstift)
- Bis zu 3 Stile gewichtet mischen
- Vergleich: Schieberegler, Nebeneinander, nur Ergebnis, Leertaste halten zeigt das Original
- Export in voller Auflösung als PNG (8 Bit) oder TIFF (16 Bit)
- Stapelverarbeitung über die Kommandozeile `photoart-cli`

Noch nicht enthalten: KI-Stile (ONNX, Diffusion), Cloud-Backend, Masken, Zoom, Verlauf, Projektdateien, Farbprofil-Übernahme beim Export.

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
cargo run --release -p photoart-cli -- -s aquarell:60 -s tusche:40 -t 80 -f tiff -o ausgabe C:\Fotos\*.jpg
```

| Option | Bedeutung |
|---|---|
| `-s STIL[:GEWICHT]` | Stil hinzufügen (bis zu 3), Gewicht 0–100 |
| `-t PROZENT` | Stilstärke (Standard 100) |
| `-c PROZENT` | Farbtreue zum Original (Standard 0) |
| `-f png\|png16\|tiff` | Ausgabeformat (Standard png) |
| `-o ORDNER` | Zielordner, sonst neben dem Original |

In PowerShell werden Platzhalter wie `*.jpg` nicht automatisch erweitert; dort `(Get-ChildItem C:\Fotos\*.jpg).FullName` übergeben.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `crates/photoart-core` | Rust-Kern: Bildpuffer, Filter, Mischung, Stärke, Ein-/Ausgabe (mit Tests) |
| `crates/photoart-cli` | Kommandozeile, auch für Stapelverarbeitung |
| `src-tauri` | Tauri-App: Befehle für Öffnen, Vorschau, Stilkacheln, Export |
| `ui` | Oberfläche (HTML, CSS, JavaScript ohne Build-Schritt) |

Die Filter rechnen auflösungsunabhängig: Die Vorschau (lange Kante 1600 px) sieht wie das Endergebnis in voller Auflösung aus. Stilergebnisse der Vorschau werden zwischengespeichert, daher reagieren Stärke, Farbtreue und Mischung ohne Neuberechnung der Filter.

Tests: `cargo test --workspace`

Alle Abhängigkeiten stehen unter GPL-verträglichen Lizenzen (MIT, Apache-2.0, BSD, Zlib, MPL-2.0, Unicode).
