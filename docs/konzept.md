# Konzept: Foto-zu-Kunst Desktop-App

> Stand: 17.12.2026 (Prototyp 0.4 mit KI-Stufe, Messung läuft) · Diese Datei ist die maßgebliche Fassung des Konzepts. Die frühere Fassung in Claude Docs wird nicht mehr gepflegt.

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
| KI-Ausführung | Lokal als Standard, Cloud als optionales Backend. Zuerst eigener Render-Server (Docker), lokal und in der Cloud derselbe. Adapter für gehostete Bild-Dienste erst in der 2. Iteration | Konkrete Dienste für den Adapter |
| Projektform | Open Source unter GPL-3.0 | – |
| Qualität | Schnelle Filter und KI-Qualitätsmodus, Schwerpunkt auf hochwertigen lokalen Verfahren | – |
| Eigene Stile | In der 2. Iteration | – |
| Technik | Tauri mit Rust, Python nur wo nötig, performant und portabel. Diffusion läuft im Prototyp als Python-Render-Server | Diffusion ohne Python, nach der Messung |
| Export | PNG und TIFF im MVP, PSD mit Ebenen in der 2. Iteration | – |
| Video | 2. Iteration: Clips bis ca. 60 s in Full HD, zuerst nur Stufe-1-Stile, Striche per optischem Fluss gegen Flackern | Längere Videos und 4K später |
| Stapelverarbeitung | Im MVP enthalten, im Prototyp über `photoart-cli` umgesetzt | Stapelverarbeitung auch in der Oberfläche? |
| Stilnamen | Nach Techniken und Epochen, nicht nach einzelnen Künstlern | – |

## Stand des Prototyps (0.4)

Stufe 1 ist seit Prototyp 0.3 (abgenommen am 11.12.2026) vollständig in Rust umgesetzt, ohne KI und ohne GPU. Prototyp 0.4 ergänzt die KI-Veredelung (Stufe 3) als Render-Server. Ob sie sich lohnt, klärt die laufende Messung (siehe [KI-Prototyp](ki-prototyp.md)). Die Erkenntnis daraus: Mit Malgrund, Pinselstrich-Maler und Farbverhalten liefert Stufe 1 schon Malerei-Ergebnisse, die das Konzept ursprünglich erst von der KI erwartet hat.

| Bereich | Umgesetzt in 0.3 | Noch offen |
| --- | --- | --- |
| Stile | 22 Stile in vier Gruppen, jeder mit eigenen Reglern | Eigene Presets, Stilpaket-Format |
| Malgrund | 10 Papiere, Leinwände, Holztafel als Höhenfeld mit Streiflicht, Papierton frei wählbar | – |
| Pinsel und Farbe | Pinselstrich-Maler, 7 Modi der Pinselführung, Nass in nass, Farbstruktur, Relief und Glanz | – |
| Paletten | Feste Farbstimmungen, Hauptfarben und Harmonie-Paletten aus dem Foto | – |
| Zufall | Eigenwilligkeit (globaler Zufallsfaktor) und Variante (Seed) | – |
| Bedienung | Stärke, Farbtreue, Mischen bis 3 Stile, Vergleich per Schieberegler, Nebeneinander, Leertaste | Zoom, Verlauf, Masken, Projektdateien |
| Export | PNG 8 Bit, TIFF 16 Bit in voller Auflösung | Farbprofil übernehmen, PSD |
| Stapel | Kommandozeile `photoart-cli` mit allen Reglern, mit `--ki` auch über den Render-Server | Stapel in der Oberfläche |
| KI-Veredelung (Stufe 3) | Render-Server mit SDXL Bild-zu-Bild und ControlNet, übermalt die Stufe-1-Untermalung. Regler Übermalen und Formtreue, Zwischenbilder, Abbrechen, Blindtest in der App, Messreihe `photoart-ki-bench` | Messergebnisse, Hochskalieren, Masken |
| Lokal und Cloud | Derselbe Render-Server lokal oder im Netz, Docker-Image `ghcr.io/h3153nb3rg/photoart-render`, Zugangsschlüssel, Anzeige wenn ein Foto den Rechner verlässt | Adapter für gehostete Dienste |
| Stufe 2 | – | ONNX-Stiltransfer für Stilkacheln, erst wenn Stufe 3 sich lohnt |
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

Die App wird mit Tauri gebaut: eine schlanke Web-Oberfläche und ein Kern in Rust, der Bilder verwaltet und Stufe 1 rechnet. Die Diffusion-Stufe läuft als eigener Render-Server in Python, den die App über HTTP anspricht. Ob er auf demselben Rechner, auf einem zweiten Rechner im Netz oder in der Cloud läuft, macht für die App keinen Unterschied.

```mermaid
flowchart LR
    UI["Desktop-Oberfläche<br/>Tauri, TypeScript<br/>Vorschau, Regler, Masken<br/>Vergleich, Ebenen-Mischung"]
    PD["Projektdatei<br/>Original, Einstellungen (JSON),<br/>Masken, Ergebnisse"]
    subgraph KERN["Rust-Kern (Backend lokal oder Cloud)"]
        S1["Stufe 1: Filter (Rust, wgpu-Shader)<br/>Live-Vorschau unter 0,3 s, auch ohne GPU"]
        S2["Stufe 2: schnelle KI (ONNX Runtime, ort)<br/>Stilkacheln und Vorschau mit echtem Stil"]
    end
    RS["Render-Server (Python, diffusers)<br/>Stufe 3: SDXL Bild-zu-Bild + ControlNet<br/>lokal, im Netz oder in der Cloud"]
    MO["Modellordner und Stilpakete<br/>Filter-Rezepte, ONNX-Modelle, LoRAs, Vorschaubilder<br/>Download beim ersten Start, mit Prüfsummen"]
    UI <-- "Tauri-Befehle" --> KERN
    UI <--> PD
    MO -- "lädt Modelle und Stile" --> KERN
    KERN -- "Foto + Untermalung + Stilrezept (HTTP)" --> RS
    RS -- "Ergebnis, Zwischenbilder" --> KERN
```

Die Oberfläche ruft den Rust-Kern über Tauri-Befehle auf. Für die KI-Veredelung rechnet der Kern zuerst Stufe 1 als Untermalung und schickt sie mit dem Foto und dem Stilrezept an den Render-Server.

### Drei Render-Stufen

| Stufe | Verfahren | Tempo (Richtwert) | Wofür |
| --- | --- | --- | --- |
| 1 Filter und Pinselstrich-Maler | Bildverarbeitung in Rust: Kanten, Schraffur, Richtungsfeld, Pinselstrich-Maler, Malgrund als Höhenfeld, Farbverhalten. Im Prototyp auf der CPU, später rechenintensive Teile als GPU-Shader (wgpu) | Vorschau 1400 px: Messung offen | Live-Vorschau und Endergebnis, Rechner ohne GPU |
| 2 Schnelle KI | Feed-forward-Stiltransfer, z. B. AdaIN-Netze als ONNX-Modell | 0,1 bis 1 s auf GPU | Stilkacheln, schnelle Vorschau mit echtem Stil |
| 3 KI-Veredelung | SDXL 1.0 als Bild-zu-Bild übermalt die Stufe-1-Untermalung, ControlNet Canny hält die Kanten des Fotos. Stilrezepte (Prompt, Übermalen, Formtreue, Schritte) je Stil im Server. Stil-Adapter (LoRA, IP-Adapter) in der 2. Iteration | Ziel unter 30 s auf 8-GB-GPU, Messung offen | Endergebnis in hoher Qualität |

### KI übermalt die Untermalung

Die KI ersetzt Stufe 1 nicht, sie setzt darauf auf. Komposition, Palette, Pinselführung und Eigenwilligkeit kommen aus Stufe 1, die KI ergänzt Lichtstimmung, Materialität und glaubwürdige Pinselspuren in den Details. „Übermalen“ regelt, wie viel die KI verändern darf, „Formtreue“, wie eng sie den Konturen des Fotos folgt. Als Gegenprobe kann die KI auch direkt vom Foto malen.

### So werden Stärke und Mischung umgesetzt

- **Stilstärke:** In Stufe 1 und 2 als Überblendung zwischen Original- und Stilmerkmalen (bei AdaIN ein Alpha-Wert). In Stufe 3 über die Rauschstärke des Bild-zu-Bild-Verfahrens und das Gewicht des Stil-Adapters.
- **Formtreue:** Gewicht des ControlNet, das die Konturen des Fotos festhält (im Prototyp umgesetzt).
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
| Stufe 3 Diffusion | Render-Server in Python mit PyTorch und diffusers, Rust-Client `photoart-ki` in App und CLI (umgesetzt in 0.4) | Ziel: Diffusion als ONNX-Modell oder mit candle direkt in Rust, dann ganz ohne Python |
| Cloud-Backend | Derselbe Render-Server als Docker-Image, auf einem eigenen Rechner im Netz oder einem gemieteten GPU-Server | Adapter für gehostete Bild-Dienste (2. Iteration) |
| Modellverwaltung | Download beim ersten Start in einen lokalen Modellordner, Prüfsummen | Modelle im Installer (sehr groß) |
| Projektdatei | ZIP-Container mit Original, Einstellungen als JSON, Masken und Ergebnissen | SQLite |

Der Python-Teil ist der einzige Bruch in der Portabilität. Er bleibt bewusst ein getrennter Server, damit die App selbst klein bleibt. Diffusion ohne Python wird erst angegangen, wenn die Messung zeigt, welches Modell bleibt.

### Lokal und Cloud

- Lokal ist immer der Standard, die App funktioniert vollständig offline.
- Lokal und Cloud sind derselbe Render-Server, die App kennt nur seine Adresse und einen Zugangsschlüssel. Er läuft auf demselben Rechner, auf einem zweiten Rechner mit starker GPU im Heimnetz oder auf einem gemieteten GPU-Server.
- Adapter für gehostete Bild-Dienste mit eigenem Schlüssel des Nutzers folgen in der 2. Iteration. Konkrete Dienste werden erst dann ausgewählt, weil sich Angebot und Lizenzen schnell ändern.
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
| GPU mit 12 bis 16 GB und mehr | Alle Stufen, höhere Auflösung | ca. 5 bis 15 s, Ziel unter 10 s |
| Arbeitsrechner ohne passende GPU plus Render-PC im Netz | Stufe 1 lokal, Stufe 3 auf dem Render-PC | wie die GPU des Render-PCs |
| Mac M1 bis M4 mit 16 GB und mehr | Alle Stufen | ca. 20 bis 60 s |

- Speicherbedarf: App dank Tauri voraussichtlich unter 50 MB. Der Render-Server lädt beim ersten Start rund 10 GB Modelldaten und läuft danach offline.
- Erste Messung auf einem Render-PC mit RTX 4060 Ti (16 GB). Die Ergebnisse kommen in den [KI-Prototyp](ki-prototyp.md).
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
| **1b: KI-Prototyp** (umgesetzt in 0.4, Messung läuft) | Render-Server mit Stufe 3, Fokus-Stile Impressionismus, Expressionismus, Aquarell. Blindtest in der App und Messreihe für Tempo und Speicher. Stufe 2 erst, wenn Stufe 3 sich lohnt. | Je Stil: KI gewinnt mindestens 70 % im Blindtest, höchstens 1 von 10 Bildern entstellt, unter 30 s auf 8 GB |
| **2: MVP** (ca. 3 Monate) | Stufe-1-Stile aus dem Prototyp plus KI-Stile, Presets, Zoom, Verlauf, Export PNG/TIFF mit Farbprofil. Windows-Installer, Modell-Download, Stapelverarbeitung, Testgruppe mit 10 bis 20 Nutzern. | Testnutzer schaffen den Kern-Use-Case ohne Hilfe |
| **3: Version 1.0** (ca. 2 Monate) | Masken, Ebenen-Mischung, Presets, Verlauf, Render-Server als Cloud-Backend fertig. Linux- und macOS-Builds, öffentliches Release auf GitHub, Doku für Mitwirkende. | Stabile Version, Lizenzen aller Modelle geklärt |
| **4: 2. Iteration** | Eigene Stile aus Referenzbildern, PSD-Export mit Ebenen, Video (kurze Clips), Upscaling für Druck. Adapter für gehostete Bild-Dienste, Community-Stilpakete, Diffusion ohne Python. | – |

Jede Phase startet erst, wenn das Gate davor erfüllt ist.

### Risiken

| Risiko | Auswirkung | Gegenmaßnahme |
| --- | --- | --- |
| KI-Rendering zu langsam auf verbreiteter Hardware | Schlechte Nutzererfahrung | Drei Render-Stufen, Kachel-Rendering, kleinere Modelle, Cloud-Backend, Prototyp misst früh |
| Modelllizenzen verbieten freie Weitergabe | Gute Modelle nicht mitlieferbar | Lizenzprüfung vor Modellwahl, solche Modelle nur als optionaler Download durch den Nutzer |
| Gesichter und Details werden verfälscht | Porträts unbrauchbar | Formtreue-Regler, ControlNet, Motivmaske mit geringerer Stärke |
| Python-Render-Server bricht Portabilität | Einrichtung aufwendig (Docker, NVIDIA-Treiber) | Fertiges Docker-Image, App läuft auch ohne Server, Diffusion ohne Python als Ziel |
| KI-Stufe übertrifft Stufe 1 nicht deutlich | Aufwand ohne Nutzen | Blindtest mit klarem Ziel vor dem MVP, sonst bleibt Stufe 3 optional |
| GPU-Unterstützung je Plattform unterschiedlich (DirectML, CUDA, CoreML, Vulkan) | Fehler auf einzelnen Systemen | Automatische Erkennung mit CPU-Rückfall, Tests auf allen drei Plattformen im Build |
| Video flackert von Bild zu Bild | Unbrauchbare Videos | Fester Seed, optischer Fluss, zeitlich konsistente Modelle in Iteration 2 prüfen |
| Wenig Mitwirkende im Open-Source-Projekt | Langsame Weiterentwicklung | Klare Architektur, gute Doku, Stilpakete als einfachen Einstieg für Beiträge |

## Nächste Konzeptschritte

Cloud-Weg und Video-Umfang sind entschieden (siehe Rahmenentscheidungen), der KI-Prototyp ist gebaut. Als Nächstes stehen an:

1. **KI-Messung abschließen:** Blindtest und Messreihe für die drei Fokus-Stile auf dem Render-PC, Ergebnisse in den [KI-Prototyp](ki-prototyp.md) eintragen und je Stil entscheiden, ob er die KI-Stufe im MVP bekommt.
2. **Modellwahl nach der Messung:** SDXL ist die Referenz. Danach neuere Modelle mit freier Lizenz vergleichen (Lizenz muss Weitergabe erlauben), bevor Diffusion ohne Python angegangen wird.
3. **Presets und Stilpaket-Format:** Stil, Regler, Malgrund, Palette, Seed und KI-Rezept als Datei speichern und teilen. Grundlage für Community-Stile.
4. **Masken:** Gesicht und Motiv schonen, Hintergrund freier malen. Wichtig für Porträts, in Stufe 1 und Stufe 3.
5. **Tempo von Stufe 1 messen:** Vorschau- und Exportzeiten der 22 Stile, danach entscheiden, welche Teile auf die GPU (wgpu) wandern.
6. **MVP-Umfang festziehen:** Welche Bedienfunktionen (Zoom, Verlauf, Stapel in der Oberfläche) ins MVP gehören.
