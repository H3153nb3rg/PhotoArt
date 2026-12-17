# Konzept: Foto-zu-Kunst Desktop-App

> Stand: 11.12.2026 (Prototyp 0.3 abgenommen) · Diese Datei ist die maßgebliche Fassung des Konzepts. Die frühere Fassung in Claude Docs wird nicht mehr gepflegt.

## Zusammenfassung und Ziele

Die App ist ein Open-Source-Projekt und verwandelt ein Foto lokal auf dem eigenen Rechner, optional auch per Cloud-Dienst, in eine Zeichnung oder Malerei, mit stufenlos einstellbarer Stilstärke, frei mischbaren Stilen und direktem Vorher/Nachher-Vergleich. Sie verbindet zwei Verfahren: schnelle klassische Bildfilter für die Live-Vorschau und KI-Modelle für hochwertige Endergebnisse.

**Ziele**

- Ein Foto in unter 1 Sekunde als Vorschau und in unter 30 Sekunden in Endqualität stilisieren (auf einer Mittelklasse-GPU).
- Mindestens 10 mitgelieferte Stile zum Start. Der Prototyp 0.3 hat bereits 22 Stile in vier Gruppen, Schwerpunkt Malerei und Kunstrichtungen.
- Glaubwürdige Malerei: Malgrund, Pinselführung und Farbverhalten wirken sichtbar zusammen, statt nur einen Filter über das Foto zu legen.
- Jeder Stil hat einen Stärke-Regler von 0 bis 100 %, zwei bis drei Stile lassen sich gewichtet mischen.
- Vergleich per Schieberegler, Nebeneinander oder Umschalten, mit synchronem Zoom.
- Hochwertige Ergebnisse vollständig lokal und offline. Ein Cloud-Modus ist optional, etwa für Rechner ohne GPU.
- Plattformunabhängig: Windows zuerst, Linux und macOS aus derselben Codebasis.
- Open Source mit freier Lizenz, offen für Beiträge und Stilpakete aus der Community.

## Rahmenentscheidungen

Die Eckpunkte sind festgelegt: Open Source unter GPL-3.0, plattformunabhängig mit Windows zuerst, lokal mit optionaler Cloud, Tauri mit Rust als Basis.

| Thema | Entscheidung | Noch offen |
| --- | --- | --- |
| Plattformen | Plattformunabhängig, Windows hat Vorrang, Linux und macOS folgen aus derselben Codebasis | Ab welcher Phase offizielle Linux- und macOS-Builds? |
| KI-Ausführung | Beides: lokal als Standard, Cloud als optionales Backend | Anbieter: Vorschlag siehe „Nächste Konzeptschritte“ |
| Projektform | Open Source unter GPL-3.0 | – |
| Qualität | Schnelle Filter und KI-Qualitätsmodus, Schwerpunkt auf hochwertigen lokalen Verfahren | – |
| Eigene Stile | In der 2. Iteration | – |
| Technik | Tauri mit Rust, Python nur wo nötig, performant und portabel | Wie viel Python bleibt für die Diffusion-Stufe? |
| Export | PNG und TIFF im MVP, PSD mit Ebenen in der 2. Iteration | – |
| Video | Grundsätzlich gewünscht, ab der 2. Iteration | Umfang: Vorschlag siehe „Nächste Konzeptschritte“ |
| Stapelverarbeitung | Im MVP enthalten, im Prototyp über `photoart-cli` umgesetzt | Stapelverarbeitung auch in der Oberfläche? |
| Stilnamen | Nach Techniken und Epochen, nicht nach einzelnen Künstlern | – |

## Stand des Prototyps (0.3, abgenommen am 11.12.2026)

Der Prototyp setzt Render-Stufe 1 vollständig in Rust um, ohne KI und ohne GPU, und wurde nach drei Stil-Runden als gute Arbeitsgrundlage abgenommen. Die Erkenntnis daraus: Mit Malgrund, Pinselstrich-Maler und Farbverhalten liefert Stufe 1 schon Malerei-Ergebnisse, die das Konzept ursprünglich erst von der KI erwartet hat.

| Bereich | Umgesetzt in 0.3 | Noch offen |
| --- | --- | --- |
| Stile | 22 Stile in vier Gruppen, jeder mit eigenen Reglern | Eigene Presets, Stilpaket-Format |
| Malgrund | 10 Papiere, Leinwände, Holztafel als Höhenfeld mit Streiflicht, Papierton frei wählbar | – |
| Pinsel und Farbe | Pinselstrich-Maler, 7 Modi der Pinselführung, Nass in nass, Farbstruktur, Relief und Glanz | – |
| Paletten | Feste Farbstimmungen, Hauptfarben und Harmonie-Paletten aus dem Foto | – |
| Zufall | Eigenwilligkeit (globaler Zufallsfaktor) und Variante (Seed) | – |
| Bedienung | Stärke, Farbtreue, Mischen bis 3 Stile, Vergleich per Schieberegler, Nebeneinander, Leertaste | Zoom, Verlauf, Masken, Formtreue, Projektdateien |
| Export | PNG 8 Bit, TIFF 16 Bit in voller Auflösung | Farbprofil übernehmen, PSD |
| Stapel | Kommandozeile `photoart-cli` mit allen Reglern | Stapel in der Oberfläche |
| Render-Stufen 2 und 3 | – | ONNX-Stiltransfer, Diffusion, Cloud-Backend |
| Auslieferung | Windows-Installer (NSIS) aus der CI bei jedem Pull Request | Signatur, Linux- und macOS-Builds |

## Zielgruppe und Use Cases

Die Hauptzielgruppe sind Menschen, die eigene Fotos künstlerisch aufwerten wollen, ohne Photoshop oder Malkenntnisse.

| Zielgruppe | Typischer Einsatz | Wichtig für sie |
| --- | --- | --- |
| Hobbyfotografen | Urlaubs- und Familienfotos als Aquarell oder Skizze | Einfache Bedienung, schöne Voreinstellungen |
| Geschenk- und Druckkunden | Porträt oder Haustier als Leinwand, Poster, Karte | Hohe Auflösung, Druckexport |
| Kreative und Social-Media-Nutzer | Einheitlicher Look für eine Bildserie | Eigene Stile, Stapelverarbeitung |
| Künstler und Illustratoren | Vorlage oder Skizze als Malgrundlage | Linienzeichnung, Ebenen-Export |
| Datenschutzbewusste Nutzer | Private Fotos ohne Upload | Lokale Verarbeitung |

**Kern-Use-Case:** Foto öffnen, Stil antippen, Live-Vorschau sehen, Stärke anpassen, optional einen zweiten Stil beimischen, mit dem Original vergleichen, in Endqualität rendern und exportieren. Das soll ohne Anleitung in unter einer Minute gelingen.

## Funktionsumfang

Vier Kernfunktionen tragen das Produkt: Stilbibliothek, Stilstärke, Stilmischung und Vorher/Nachher-Vergleich.

### Stilbibliothek

- 22 Stile in vier Gruppen (Stand Prototyp 0.3):

| Gruppe | Stile |
| --- | --- |
| Zeichnung | Bleistift, Kohle, Buntstift, Rötel & Kreide, Tusche (Feder, Lavierung), Radierung |
| Malerei | Aquarell, Gouache, Öl (pastos), Spachtel, Pastell, Tuschmalerei (Sumi-e) |
| Kunstrichtungen | Impressionismus, Postimpressionismus, Pointillismus, Expressionismus, Fauvismus, Kubismus, Alte Meister |
| Grafik | Comic, Holzschnitt, Pop-Art |

- Malerei und Kunstrichtungen sind die wichtigsten Gruppen. Neue Stile kommen bevorzugt dort dazu.
- Jeder Stil hat eine Stilkachel mit dem eigenen Foto, einen Namen und eigene Regler, z. B. Pinselgröße, Strichdichte, Pastosität, Lavierung.
- Favoriten, zuletzt benutzt und eigene Presets (Stil plus alle Regler gespeichert).
- Ab Version 2: eigene Stile aus Referenzbildern trainieren oder importieren.

### Malgrund, Pinselführung und Farbverhalten

Diese drei Ebenen machen aus einem Filter eine glaubwürdige Malerei. Sie gelten stilübergreifend und lassen sich pro Stil einstellen.

- **Malgrund:** Papiere (u. a. Aquarell-, Pastell-, Japanpapier), Leinwände und Holztafel als Höhenfeld, im Streiflicht sichtbar. Das Medium reagiert darauf: Grafit, Kohle und Kreide haften auf den Erhebungen, Aquarellpigment sammelt sich in den Tälern, dünne Farbe lässt die Leinwand durchscheinen. Reliefstärke und Papierton sind frei wählbar.
- **Pinselführung:** Ein Pinselstrich-Maler setzt einzelne Striche mit Borstenspuren, trockenem Pinsel und verjüngten Enden, beim Spachtel als Malmesser. Die Richtung folgt der Form, einem festen Winkel, beidem, oder läuft kreisend, strahlenförmig, als Wirbel oder chaotisch. Das gilt auch für Zeichenstile und Holzschnitt.
- **Farbverhalten:** Nass in nass (der Pinsel nimmt Farbe auf und verstreicht sie), zweifarbig geladener Pinsel mit ungemischten Schlieren, Farbe türmt sich zu Graten am Strichende, Glanzlichter auf pastoser Farbe.
- **Paletten:** Feste Farbstimmungen (z. B. Warm, Kühl, Erdtöne) oder aus dem Foto abgeleitet: reduziert auf die Hauptfarben oder als Harmonie (komplementär, analog, Triade, split-komplementär) um die Leitfarbe.
- **Eigenwilligkeit und Variante:** Ein globaler Zufallsfaktor verzieht Formen leicht und macht Strichrichtung, -länge, -breite und Farbe unregelmäßiger. „Neue Variante“ zieht bei gleichen Einstellungen eine andere Zufallsfolge, die über den Seed reproduzierbar bleibt.

### Stilstärke

- Globaler Regler 0 bis 100 %: 0 % ist das Original, 100 % der volle Stil.
- Getrennt einstellbar: Formtreue (wie stark Konturen und Gesicht erhalten bleiben) und Farbtreue (Originalfarben oder Stilpalette).
- Lokale Stärke per Maske: Mit einem Pinsel lässt sich die Stilstärke bereichsweise malen, z. B. Gesicht schwächer, Hintergrund stärker. Eine automatische Motiv-Erkennung schlägt die Maske vor.

### Stilmischung

- Bis zu 3 Stile gleichzeitig mit eigenen Gewichten, z. B. 60 % Aquarell und 40 % Tusche.
- Mischmodus „Verschmelzen“: Die KI kombiniert die Stile zu einem neuen Gesamtstil.
- Mischmodus „Ebenen“: Stile werden wie in einer Bildbearbeitung übereinandergelegt, mit Deckkraft und Füllmethode, z. B. Tuschelinien über Aquarellflächen.
- Mischung per Maske: Stil A für das Motiv, Stil B für den Hintergrund.

### Vorher/Nachher-Vergleich

- Schieberegler-Ansicht mit verschiebbarer Trennlinie.
- Nebeneinander-Ansicht mit synchronem Zoom und Verschieben.
- Umschalten per Leertaste gedrückt halten.
- Variantenvergleich: bis zu 4 Ergebnisse im Raster, z. B. derselbe Stil mit 30, 60 und 90 % Stärke.
- Verlauf aller Renderings mit Miniaturen, jedes Ergebnis wiederherstellbar.

### Weitere Funktionen

- Vorbereitung: Zuschneiden, Drehen, Helligkeit und Kontrast vor der Stilisierung.
- Stapelverarbeitung: Ein Preset auf einen ganzen Ordner anwenden.
- Export: PNG und TIFF (16 Bit, Farbprofil erhalten) im MVP. In der 2. Iteration PSD mit je einer Ebene pro Stil und Maske sowie Upscaling bis 4x für Druck.
- Video (2. Iteration): Clips Bild für Bild stilisieren, mit Maßnahmen gegen Flackern zwischen den Bildern (gleicher Seed, Bewegungsabgleich per optischem Fluss). Ausgabe als MP4 oder Bildsequenz.
- Seed sperren, damit ein KI-Ergebnis reproduzierbar bleibt.
- Nicht-destruktiv: Das Original wird nie überschrieben, Projekte werden als eigene Datei gespeichert.
- Backend-Wahl: lokal (Standard) oder Cloud, pro Rendering umschaltbar.

## UI/UX-Konzept

Das Fenster folgt dem bekannten Aufbau von Fotoprogrammen: Stile links, Bild in der Mitte, Regler rechts, Verlauf unten.

| Bereich | Inhalt |
| --- | --- |
| Links: Stilbibliothek | Kacheln mit Vorschau auf dem eigenen Foto, Suche, Kategorien, Favoriten |
| Mitte: Arbeitsfläche | Bild mit Zoom, Vergleichsmodus-Umschalter oben (Schieberegler, Nebeneinander, Raster) |
| Rechts: Einstellungen | Stilstärke, Formtreue, Farbtreue, stilspezifische Regler, Mischliste mit Gewichten, Maskenpinsel |
| Unten: Verlauf | Miniaturen aller Ergebnisse, Klick stellt den Stand wieder her |
| Kopfleiste | Öffnen, Qualitätsmodus (Vorschau oder Final), Backend (lokal oder Cloud), Rendern, Exportieren |

**Bedienprinzipien**

- Sofortiges Feedback: Jede Regleränderung zeigt innerhalb von 300 ms eine Vorschau in reduzierter Auflösung. Das teure KI-Rendering startet erst auf Knopfdruck oder nach 1 Sekunde Ruhe.
- Stilkacheln zeigen das eigene Foto im jeweiligen Stil, nicht ein Beispielbild. Sie werden im Hintergrund berechnet.
- Fortschrittsanzeige mit Zwischenbildern beim KI-Rendering und Abbrechen-Knopf.
- Alles rückgängig machbar (Strg+Z), Drag-and-Drop zum Öffnen, Dunkel- und Hellmodus.
- Einsteigermodus mit nur Stil und Stärke, Expertenmodus blendet alle Regler ein.

## Technische Architektur und KI-Verfahren

Die App wird mit Tauri gebaut: eine schlanke Web-Oberfläche und ein Kern in Rust, der Bilder verwaltet, Filter rechnet und KI-Modelle über ONNX Runtime ausführt. Nur die Diffusion-Stufe braucht vorerst Python, als optionales Zusatzmodul. Alle Render-Stufen sprechen eine gemeinsame Backend-Schnittstelle an, hinter der lokal oder in der Cloud gerechnet wird.

```mermaid
flowchart LR
    UI["Desktop-Oberfläche<br/>Tauri, TypeScript<br/>Vorschau, Regler, Masken<br/>Vergleich, Ebenen-Mischung"]
    PD["Projektdatei<br/>Original, Einstellungen (JSON),<br/>Masken, Ergebnisse"]
    subgraph KERN["Rust-Kern (Backend lokal oder Cloud)"]
        S1["Stufe 1: Filter (Rust, wgpu-Shader)<br/>Live-Vorschau unter 0,3 s, auch ohne GPU"]
        S2["Stufe 2: schnelle KI (ONNX Runtime, ort)<br/>Stilkacheln und Vorschau mit echtem Stil"]
        S3["Stufe 3: Diffusion (Python-Modul, später ONNX)<br/>Endergebnis mit ControlNet, lokal oder per Cloud"]
    end
    MO["Modellordner und Stilpakete<br/>Filter-Rezepte, ONNX-Modelle, LoRAs, Vorschaubilder<br/>Download beim ersten Start, mit Prüfsummen"]
    UI <-- "Tauri-Befehle" --> KERN
    UI <--> PD
    MO -- "lädt Modelle und Stile" --> KERN
```

Die Oberfläche ruft den Rust-Kern über Tauri-Befehle auf. Der Kern verteilt jede Aufgabe auf die passende Stufe und auf das gewählte Backend, lokal oder Cloud.

### Drei Render-Stufen

| Stufe | Verfahren | Tempo (Richtwert) | Wofür |
| --- | --- | --- | --- |
| 1 Filter und Pinselstrich-Maler | Bildverarbeitung in Rust: Kanten, Schraffur, Richtungsfeld, Pinselstrich-Maler, Malgrund als Höhenfeld, Farbverhalten. Im Prototyp auf der CPU, später rechenintensive Teile als GPU-Shader (wgpu) | Vorschau 1400 px: Messung offen | Live-Vorschau und Endergebnis, Rechner ohne GPU |
| 2 Schnelle KI | Feed-forward-Stiltransfer, z. B. AdaIN-Netze als ONNX-Modell | 0,1 bis 1 s auf GPU | Stilkacheln, schnelle Vorschau mit echtem Stil |
| 3 Qualitäts-KI | Diffusionsmodell als Bild-zu-Bild (z. B. SDXL-Klasse) mit ControlNet für Konturen/Tiefe und Stil-Adaptern (LoRA oder IP-Adapter) | 5 bis 30 s auf GPU | Endergebnis in hoher Qualität |

### So werden Stärke und Mischung umgesetzt

- **Stilstärke:** In Stufe 1 und 2 als Überblendung zwischen Original- und Stilmerkmalen (bei AdaIN ein Alpha-Wert). In Stufe 3 über die Rauschstärke des Bild-zu-Bild-Verfahrens und das Gewicht des Stil-Adapters.
- **Formtreue:** Gewicht des ControlNet, das Konturen und Tiefe des Fotos festhält.
- **Farbtreue:** Nachträgliche Farbübertragung vom Original (Farbraum-Abgleich).
- **Verschmelzen:** Mehrere Stil-LoRAs oder Stil-Merkmale werden mit ihren Gewichten gleichzeitig geladen.
- **Ebenen und Masken:** Jeder Stil wird einzeln gerendert und in der App per Maske und Deckkraft zusammengesetzt.

### Technologie-Vorschlag

| Baustein | Empfehlung | Alternative |
| --- | --- | --- |
| App-Rahmen | Tauri 2 (kleine Installer, Windows, Linux, macOS) | – |
| Oberfläche | Svelte oder React mit TypeScript im Tauri-Fenster | – |
| Kern | Rust: Bildverwaltung, Projektdateien, Job-Warteschlange, Kachel-Rendering | – |
| Stufe 1 Filter | Rust mit GPU-Shadern über wgpu (DirectX 12, Vulkan, Metal) | OpenCV-Bindings für Rust |
| Stufe 2 schnelle KI | ONNX Runtime über das Rust-Crate `ort` (DirectML unter Windows, CUDA, CoreML auf dem Mac) | candle (Rust-ML-Framework) |
| Stufe 3 Diffusion | Zum Start: Python-Zusatzmodul mit PyTorch und diffusers, als eigener Prozess vom Rust-Kern gesteuert | Ziel: Diffusion als ONNX-Modell oder mit candle direkt in Rust, dann ganz ohne Python |
| Cloud-Backend | Gleiche Schnittstelle wie lokal: eigener Render-Server (Docker) oder Anbieter-API mit eigenem Schlüssel des Nutzers | – |
| Modellverwaltung | Download beim ersten Start in einen lokalen Modellordner, Prüfsummen | Modelle im Installer (sehr groß) |
| Projektdatei | ZIP-Container mit Original, Einstellungen als JSON, Masken und Ergebnissen | SQLite |

Der Python-Teil ist der einzige Bruch in der Portabilität. Der Prototyp misst deshalb, ob Diffusion über ONNX in Rust schnell genug ist. Wenn ja, entfällt Python ganz.

### Lokal und Cloud

- Lokal ist immer der Standard, die App funktioniert vollständig offline.
- Cloud ist ein zweites Backend hinter derselben Schnittstelle. Unterstützt werden ein selbst betriebener Render-Server (derselbe Render-Code als Docker-Image) und externe Bild-APIs mit dem eigenen Schlüssel des Nutzers.
- Ein Bild verlässt den Rechner nur nach ausdrücklicher Wahl des Cloud-Backends, sichtbar in der Kopfleiste.
- Als Open-Source-Projekt betreibt das Projekt selbst keinen kostenpflichtigen Dienst.

Die Stile rechnen auflösungsunabhängig: Der Pinselstrich-Maler plant die Striche auf einer Analysefassung und rastert sie im Export nur feiner, daher sieht die Vorschau wie das Endergebnis aus.

Stile werden als Paket beschrieben: Name, Vorschaubild, Verfahren je Stufe (Filter-Rezept, ONNX-Modell, LoRA, Prompt) und Standardwerte der Regler. So kommen neue Stile ohne App-Update dazu.

## Hardware-Anforderungen und Performance

Die App läuft auf jedem aktuellen Rechner, der Qualitätsmodus braucht aber eine Grafikkarte mit mindestens 8 GB Grafikspeicher oder einen Apple-Silicon-Mac mit 16 GB. Die Werte sind Richtwerte und werden im Prototyp gemessen.

| Ausstattung | Verfügbar | Endbild 2048 px (Richtwert) |
| --- | --- | --- |
| Nur CPU, 8 GB RAM | Filter und schnelle KI | Qualitäts-KI lokal nicht sinnvoll (mehrere Minuten), dafür Cloud-Backend |
| GPU mit 8 GB (z. B. RTX 3060/4060) | Alle Stufen | ca. 15 bis 30 s |
| GPU mit 12 bis 16 GB und mehr | Alle Stufen, höhere Auflösung | ca. 5 bis 15 s |
| Mac M1 bis M4 mit 16 GB und mehr | Alle Stufen | ca. 20 bis 60 s |

- Speicherbedarf: App dank Tauri voraussichtlich unter 50 MB, das optionale Python-Modul mehrere GB, Modelle 2 bis 10 GB je nach installierten Stilen.
- Große Bilder werden in überlappenden Kacheln gerendert, damit auch 6000 px und mehr ohne Speichermangel klappen.
- Beim ersten Start misst die App die Hardware und wählt passende Voreinstellungen (Modellgröße, Kachelgröße, Halbpräzision).

## Lizenzen, Recht und Open Source

Als Open-Source-Projekt muss jedes mitgelieferte Modell frei weitergegeben werden dürfen. Viele offene Bildmodelle erlauben das nur eingeschränkt, z. B. ist FLUX.2 [dev] unter einer [nicht-kommerziellen Lizenz](https://huggingface.co/black-forest-labs/FLUX.2-dev/blob/main/LICENSE.txt) veröffentlicht. Solche Modelle werden nicht mitgeliefert, Nutzer können sie aber selbst nachladen und tragen dann die Verantwortung für die Lizenz.

**Rechtliche Punkte**

- Stile werden als Stilrichtungen und Techniken benannt („Aquarell“, „Impressionismus“), nicht nach lebenden Künstlern. Stil-Modelle werden nur aus gemeinfreien oder lizenzierten Bildern trainiert.
- Eigene Stile aus Referenzbildern: Nutzer bestätigen, dass sie die Rechte an den Vorlagen haben.
- Lokale Verarbeitung vermeidet DSGVO-Aufwand für Bilddaten. Telemetrie nur mit Zustimmung.
- Optionaler Hinweis in den Metadaten, dass das Bild KI-bearbeitet ist.

**Open-Source-Aufstellung**

| Thema | Vorschlag |
| --- | --- |
| Code-Lizenz | GPL-3.0: Weiterentwicklungen müssen ebenfalls offen bleiben. Lizenzdatei und Hinweis in jeder Quelldatei ab dem ersten öffentlichen Commit. Abhängigkeiten (Crates, Python-Pakete) auf GPL-Verträglichkeit prüfen. |
| Modelle und Stile | Nur Modelle mit Lizenz, die Weitergabe erlaubt (z. B. Apache-2.0, MIT, OpenRAIL). Lizenz steht in jedem Stilpaket. |
| Hosting | GitHub: Code, Releases mit Installern für Windows, Linux, macOS. Modelle auf Hugging Face. |
| Stilpakete | Offenes Format, Community kann eigene Stile beitragen, Prüfung per Pull Request |
| Finanzierung | Optional Spenden (GitHub Sponsors, Open Collective) für Build-Server und Code-Signatur |
| Code-Signatur | Windows-Installer signieren, damit SmartScreen nicht warnt. Kosten pro Jahr prüfen. |

## Roadmap und Risiken

Der Weg zur ersten Version führt über einen kurzen Technik-Prototyp, der das größte Risiko zuerst klärt: ob die lokale KI schnell und gut genug ist. Die Dauern sind Richtwerte für eine Person in Vollzeit.

| Phase | Inhalt | Gate zur nächsten Phase |
| --- | --- | --- |
| **1a: Filter-Prototyp** (erledigt, 0.1 bis 0.3) | Rust-Kern mit Stufe 1, 22 Stile, Malgründe, Pinselführung, Farbverhalten, Tauri-Oberfläche, CLI, Windows-Installer aus der CI | Abgenommen am 11.12.2026 |
| **1b: KI-Prototyp** (ca. 3 bis 4 Wochen) | Stufe 2 (ONNX-Stiltransfer über `ort`) und Stufe 3 (Diffusion) mit 3 Stilen. Tempo auf Windows mit 8-GB-GPU messen, Diffusion über ONNX in Rust testen. Prüfen, wo KI die Stufe-1-Stile sichtbar übertrifft. | Qualitäts-KI liefert überzeugende Ergebnisse in unter 30 s und lohnt den Aufwand |
| **2: MVP** (ca. 3 Monate) | Stufe-1-Stile aus dem Prototyp plus KI-Stile, Presets, Zoom, Verlauf, Export PNG/TIFF mit Farbprofil. Windows-Installer, Modell-Download, Stapelverarbeitung, Testgruppe mit 10 bis 20 Nutzern. | Testnutzer schaffen den Kern-Use-Case ohne Hilfe |
| **3: Version 1.0** (ca. 2 Monate) | Masken, Ebenen-Mischung, Presets, Verlauf, Cloud-Backend. Linux- und macOS-Builds, öffentliches Release auf GitHub, Doku für Mitwirkende. | Stabile Version, Lizenzen aller Modelle geklärt |
| **4: 2. Iteration** | Eigene Stile aus Referenzbildern, PSD-Export mit Ebenen, Video, Upscaling für Druck. Community-Stilpakete, Diffusion ohne Python. | – |

Jede Phase startet erst, wenn das Gate davor erfüllt ist.

### Risiken

| Risiko | Auswirkung | Gegenmaßnahme |
| --- | --- | --- |
| KI-Rendering zu langsam auf verbreiteter Hardware | Schlechte Nutzererfahrung | Drei Render-Stufen, Kachel-Rendering, kleinere Modelle, Cloud-Backend, Prototyp misst früh |
| Modelllizenzen verbieten freie Weitergabe | Gute Modelle nicht mitlieferbar | Lizenzprüfung vor Modellwahl, solche Modelle nur als optionaler Download durch den Nutzer |
| Gesichter und Details werden verfälscht | Porträts unbrauchbar | Formtreue-Regler, ControlNet, Motivmaske mit geringerer Stärke |
| Python-Modul bricht Portabilität und Installer-Größe | Installationsprobleme, große Downloads | Python nur optional, Diffusion über ONNX in Rust als Ziel |
| GPU-Unterstützung je Plattform unterschiedlich (DirectML, CUDA, CoreML, Vulkan) | Fehler auf einzelnen Systemen | Automatische Erkennung mit CPU-Rückfall, Tests auf allen drei Plattformen im Build |
| Video flackert von Bild zu Bild | Unbrauchbare Videos | Fester Seed, optischer Fluss, zeitlich konsistente Modelle in Iteration 2 prüfen |
| Wenig Mitwirkende im Open-Source-Projekt | Langsame Weiterentwicklung | Klare Architektur, gute Doku, Stilpakete als einfachen Einstieg für Beiträge |

## Nächste Konzeptschritte

Nach der Abnahme von Stufe 1 sind vier Punkte als Nächstes zu klären. Die ersten beiden waren offen, die Vorschläge stehen zur Entscheidung.

### 1. Cloud-Anbieter (Vorschlag)

Stufe 1 läuft auf jedem Rechner, die Cloud lohnt sich nur für Stufe 3 (Diffusion) auf Rechnern ohne passende GPU.

| Option | Was | Bewertung |
| --- | --- | --- |
| A: Eigener Render-Server | Derselbe Rust-Kern plus KI-Modul als Docker-Image, auf eigenem Rechner im Netz oder gemietetem GPU-Server | Volle Kontrolle, gleiche Ergebnisse wie lokal, passt zu Open Source |
| B: Allgemeiner API-Adapter | Ein Adapter für gehostete Bildmodell-Dienste mit eigenem Schlüssel des Nutzers | Kein Server nötig, Ergebnisse und Lizenzen hängen am Dienst |
| C: Beides | A als Referenz, B als Erweiterung | Empfehlung: A zuerst in Version 1.0, B in der 2. Iteration |

Konkrete Dienste für Option B werden erst ausgewählt, wenn Stufe 3 steht, weil sich Angebot und Lizenzen schnell ändern.

### 2. Video-Umfang (Vorschlag)

Empfehlung für die 2. Iteration: kurze Clips, Stufe-1-Stile, ruhiges Bild.

- Clips bis ca. 60 s und Full HD, Eingabe und Ausgabe als MP4 oder Bildsequenz.
- Zuerst nur Stufe-1-Stile, weil sie deterministisch und schnell sind. KI-Stile für Video folgen später.
- Gegen Flackern: fester Seed, Striche per optischem Fluss von Bild zu Bild mitführen, Richtungsfeld zeitlich glätten.
- Der Malgrund bleibt fest auf dem Bildausschnitt (wie eine echte Leinwand), das Motiv bewegt sich darüber.
- Längere Videos und 4K erst, wenn Tempo und Ruhe bei kurzen Clips stimmen.

### 3. Weitere Schritte

1. **KI-Prototyp (Phase 1b):** festlegen, welche 3 Stile KI zuerst bekommen und woran „lohnt sich“ gemessen wird.
2. **Presets und Stilpaket-Format:** Stil, Regler, Malgrund, Palette und Seed als Datei speichern und teilen. Grundlage für Community-Stile.
3. **Masken und Formtreue:** Gesicht und Motiv schonen, Hintergrund freier malen. Wichtig für Porträts.
4. **Tempo messen:** Vorschau- und Exportzeiten der 22 Stile auf typischer Hardware, danach entscheiden, welche Teile auf die GPU (wgpu) wandern.
