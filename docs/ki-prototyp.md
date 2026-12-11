# KI-Prototyp (Phase 1b): Diffusion-Stufe

Stand 11.12.2026, Prototyp 0.4. Ergänzt das [Konzept](konzept.md), Abschnitt „Nächste Konzeptschritte → KI-Prototyp“.

## Ziel

Klären, ob Render-Stufe 3 (Diffusion) die Stufe-1-Stile **sichtbar übertrifft** und schnell genug ist, um den Aufwand (Modell-Download, GPU, Python-Modul) zu rechtfertigen. Schwerpunkt sind Malerei und Kunstrichtungen.

## Ansatz: KI übermalt die Untermalung

Die KI ersetzt Stufe 1 nicht, sie setzt darauf auf:

1. Die App rechnet Stufe 1 mit allen Einstellungen (Malgrund, Palette, Pinselführung, Farbverhalten, Eigenwilligkeit, Variante) in der Größe des KI-Bilds.
2. Der Render-Server nimmt dieses Bild als Ausgangspunkt (Bild-zu-Bild) und malt es mit SDXL im Stil des Rezepts weiter. Ein ControlNet hält die Kanten des **Fotos**, damit Gesichter und Formen stimmen.
3. „Übermalen“ regelt, wie viel die KI verändern darf, „Formtreue“, wie eng sie den Konturen folgt. Eigenwilligkeit gibt der KI zusätzlich Freiheit.

So bleiben die Entscheidungen aus Stufe 1 (Komposition, Farbstimmung, Strichrichtung) erhalten, und die KI liefert, was Filter schwer können: Lichtstimmung, Materialität, glaubwürdige Pinselspuren in den Details. Als Gegenprobe kann die KI auch direkt vom Foto malen (Grundlage „Foto“).

## Die drei Fokus-Stile

| Stil | Warum zuerst |
|---|---|
| **Impressionismus** | Kunstrichtung mit dem größten Abstand zwischen Filter und Vorbild: Licht, farbige Schatten, gebrochene Farbe. Stufe 1 trifft die Tupfen, aber nicht die Lichtwirkung. |
| **Expressionismus** | Aus dem Feedback zu Prototyp 0.2: Strichführung in der Farbstruktur. Prüft, ob die KI Gestik und ungemischte Farbe glaubwürdiger malt. |
| **Aquarell** | Malerei-Technik, an der Filter typischerweise scheitern: Ausblühungen, harte Trocknungsränder, Transparenz. Gleichzeitig der Gegenpol zu den beiden Ölstilen. |

Die anderen Malerei- und Kunstrichtungsstile (Öl, Gouache, Spachtel, Pastell, Tuschmalerei, Postimpressionismus, Pointillismus, Fauvismus, Kubismus, Alte Meister) haben ebenfalls ein Rezept und lassen sich ausprobieren. Gemessen werden aber nur die drei, damit die Aussage belastbar bleibt.

## Woran „lohnt sich“ gemessen wird

| Kriterium | Messung | Ziel |
|---|---|---|
| **Sichtbar besser** | Blindtest in der App: Stufe 1 und KI nebeneinander, zufällig links/rechts, ohne Beschriftung. Wahl „A besser“, „B besser“ oder „gleich gut“. | KI gewinnt **mindestens 70 %** der Vergleiche je Stil, über **mindestens 10 Fotos** (Porträt, Landschaft, Stillleben, Tier, Architektur). |
| **Formtreue** | Im Blindtest das Häkchen „Motiv entstellt“ (Gesicht, Hände, Form). | Höchstens **1 von 10** KI-Bildern entstellt. |
| **Tempo** | Zeit je Bild bei 1152 px langer Kante, gemessen von App und Messreihe. | Unter **30 s** auf einer 8-GB-GPU (RTX 3060/4060), unter 10 s auf 16 GB und mehr. |
| **Speicher** | Höchster Grafikspeicher je Lauf (Messreihe, Statuszeile der App). | Läuft auf **8 GB** ohne Absturz. |

Ein Stil bekommt die KI-Stufe im MVP, wenn er alle vier Ziele erreicht. Erreicht keiner der drei Stile das Qualitätsziel, bleibt Stufe 3 optional für die 2. Iteration, und der Aufwand geht in Stufe 1 und Stufe 2.

## Ablauf der Messung

1. Render-Server starten (siehe [server/README.md](../server/README.md)), lokal mit NVIDIA-GPU oder als Cloud-Server.
2. In der App ein Foto öffnen, einen der drei Stile wählen und wie gewohnt einstellen.
3. **KI rendern**, dann **Blindtest** und wählen. Die App speichert jede Wahl mit allen Einstellungen in `ki-blindtest.jsonl` im App-Datenordner und zeigt die Auswertung je Stil unter dem KI-Bereich.
4. Für Tempo und Speicher die Messreihe über alle Testfotos laufen lassen: `photoart-ki-bench --images testfotos --out messung`. Sie erzeugt auch Kontaktbögen Foto | Stufe 1 | KI für die Galerie.

## Ergebnisse

*Noch offen, wird nach der Messung ausgefüllt.*

| Stil | Blindtest KI gewinnt | Motiv entstellt | Median Zeit (GPU) | Grafikspeicher | Entscheidung |
|---|---|---|---|---|---|
| Impressionismus | | | | | |
| Expressionismus | | | | | |
| Aquarell | | | | | |

## Technik in Kürze

- **Render-Server** (`server/`): Python mit diffusers, SDXL 1.0 + ControlNet Canny + fp16-VAE, eine Warteschlange, Zwischenbilder aus den Latents, Abbrechen, Zugangsschlüssel, Testmodus ohne GPU. Docker-Image mit `photoart-cli` (Rust-Kern) für serverseitige Untermalung.
- **Client** (`crates/photoart-ki`): Rust, von App und Kommandozeile genutzt.
- **App:** Bereich „KI-Veredelung“, Umschalter Stufe 1/KI im Bild, Blindtest, Export des KI-Ergebnisses (Auflösung des KI-Laufs, Hochskalieren für Druck folgt in der 2. Iteration).
- **Kommandozeile:** `photoart-cli -s impressionism --ki http://127.0.0.1:8765 fotos\*.jpg` rechnet Stapel über den Server.
- **Lokal und Cloud** sind derselbe Server; die Kopfleiste zeigt, sobald ein Foto den Rechner verlässt.

## Noch nicht im Prototyp

- **Stufe 2** (schneller ONNX-Stiltransfer für Stilkacheln): folgt, wenn Stufe 3 sich lohnt.
- **Diffusion ohne Python** (ONNX über `ort` oder candle in Rust): erst nach der Messung, weil erst dann klar ist, welches Modell bleibt.
- **Stil-Adapter** (LoRA, IP-Adapter): für eigene Stile aus Referenzbildern in der 2. Iteration.
- **Kachel-Rendering** für Druckauflösung und **Masken** für Gesichter.
- **Externe Bild-APIs** (Cloud-Option B im Konzept).
