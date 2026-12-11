// SPDX-License-Identifier: GPL-3.0-or-later
//! Kommandozeile: wendet eine Stilmischung auf ein oder mehrere Fotos an.

use photoart_core::io::encode_jpeg;
use photoart_core::params::ParamKind;
use photoart_core::{
    decode_image, find_style, load_image, render, save_image, ExportFormat, Image, RenderSettings,
    StyleLayer, SubstrateKind, SubstrateSettings, STYLES, TONES,
};
use photoart_ki::{KiOptions, Source};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
PhotoArt – Fotos in Zeichnungen und Malereien verwandeln

Aufruf:
  photoart-cli [Optionen] BILD...

Optionen:
  -s, --style STIL[:GEWICHT]  Stil hinzufügen, bis zu 3 (z. B. -s aquarell:60 -s tusche:40)
  -p, --param NAME=WERT       Parameter für den zuletzt genannten Stil (z. B. -p impasto=80)
  -u, --paper GRUND           Malgrund (siehe --list), Standard: passend zum Stil
      --tone TON              Papierton: Name aus --list oder #rrggbb
  -r, --relief PROZENT        Reliefstärke des Malgrunds (Standard 60)
  -t, --strength PROZENT      Stilstärke 0–100 (Standard 100)
  -c, --color PROZENT         Farbtreue zum Original 0–100 (Standard 0)
  -x, --chaos PROZENT         Eigenwilligkeit: unregelmäßigere Hand 0–100 (Standard 0)
      --seed ZAHL             Variante: andere Zufallsfolge (Standard 0)
  -f, --format png|png16|tiff Ausgabeformat (Standard png)
  -o, --out ORDNER            Zielordner (Standard: neben dem Original)
  -O, --output DATEI          Genaue Zieldatei (nur bei einem Bild)
      --settings DATEI.json   Alle Stufe-1-Einstellungen aus einer JSON-Datei (wie in der App)
      --max-edge PX           Foto vorher auf diese lange Kante verkleinern

KI-Stufe (Render-Server, siehe server/README.md):
      --ki URL                Nach Stufe 1 mit dem Render-Server übermalen, z. B. http://127.0.0.1:8765
      --ki-token TOKEN        Zugangsschlüssel (oder Umgebungsvariable PHOTOART_TOKEN)
      --ki-style STIL         KI-Rezept (Standard: erster Stil der Mischung)
      --ki-strength PROZENT   Übermalen 0–100 (Standard: aus dem Rezept)
      --ki-form PROZENT       Formtreue 0–150 (Standard: aus dem Rezept)
      --ki-steps N            Schritte (Standard: aus dem Rezept)
      --ki-prompt TEXT        Zusatz zur Stilbeschreibung (englisch), z. B. \"autumn evening light\"
      --ki-edge PX            Lange Kante des KI-Bilds (Standard 1152)
      --ki-from-photo         Foto statt Stufe-1-Untermalung übermalen
  -l, --list                  Stile, Parameter, Malgründe und Papiertöne anzeigen
  -h, --help                  Diese Hilfe

Mehrere Bilder werden nacheinander verarbeitet (Stapelverarbeitung).
Das Original wird nie überschrieben.";

struct Args {
    settings: RenderSettings,
    format: ExportFormat,
    out: Option<PathBuf>,
    output: Option<PathBuf>,
    max_edge: Option<usize>,
    ki: Option<KiArgs>,
    files: Vec<PathBuf>,
}

struct KiArgs {
    url: String,
    token: Option<String>,
    options: KiOptions,
}

fn parse_percent(v: &str, what: &str) -> Result<f32, String> {
    let n: f32 = v
        .trim_end_matches('%')
        .parse()
        .map_err(|_| format!("{what}: '{v}' ist keine Zahl"))?;
    if !(0.0..=100.0).contains(&n) {
        return Err(format!("{what}: {n} liegt nicht zwischen 0 und 100"));
    }
    Ok(n / 100.0)
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut layers: Vec<StyleLayer> = Vec::new();
    let mut substrate = SubstrateSettings::default();
    let mut strength = 1.0;
    let mut color = 0.0;
    let mut chaos = 0.0;
    let mut seed = 0u32;
    let mut format = ExportFormat::Png8;
    let mut out = None;
    let mut output = None;
    let mut max_edge = None;
    let mut from_file: Option<RenderSettings> = None;
    let mut ki_url: Option<String> = None;
    let mut ki_token = std::env::var("PHOTOART_TOKEN").ok();
    let mut ki = KiOptions::default();
    let mut files = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} braucht einen Wert"));
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "-l" | "--list" => {
                print_list();
                return Ok(None);
            }
            "-s" | "--style" => {
                let v = value(&a)?;
                let (name, weight) = match v.split_once(':') {
                    Some((n, w)) => (n, parse_percent(w, "Gewicht")?),
                    None => (v.as_str(), 1.0),
                };
                let def =
                    find_style(name).ok_or(format!("Unbekannter Stil '{name}' (siehe --list)"))?;
                layers.push(StyleLayer::new(def.key, weight));
            }
            "-p" | "--param" => {
                let v = value(&a)?;
                let layer = layers
                    .last_mut()
                    .ok_or("-p braucht vorher einen Stil (-s)")?;
                set_param(layer, &v)?;
            }
            "-u" | "--paper" => {
                let v = value(&a)?;
                let kind = SubstrateKind::from_key(&v)
                    .ok_or(format!("Unbekannter Malgrund '{v}' (siehe --list)"))?;
                substrate.kind = Some(kind);
            }
            "--tone" => substrate.tone = Some(parse_tone(&value(&a)?)?),
            "-r" | "--relief" => substrate.relief = parse_percent(&value(&a)?, "Relief")?,
            "-t" | "--strength" => strength = parse_percent(&value(&a)?, "Stärke")?,
            "-c" | "--color" => color = parse_percent(&value(&a)?, "Farbtreue")?,
            "-x" | "--chaos" => chaos = parse_percent(&value(&a)?, "Eigenwilligkeit")?,
            "--seed" => {
                let v = value(&a)?;
                seed = v
                    .parse()
                    .map_err(|_| format!("Variante: '{v}' ist keine ganze Zahl ≥ 0"))?;
            }
            "-f" | "--format" => {
                format = match value(&a)?.to_lowercase().as_str() {
                    "png" => ExportFormat::Png8,
                    "png16" => ExportFormat::Png16,
                    "tif" | "tiff" => ExportFormat::Tiff16,
                    other => return Err(format!("Unbekanntes Format '{other}'")),
                }
            }
            "-o" | "--out" => out = Some(PathBuf::from(value(&a)?)),
            "-O" | "--output" => output = Some(PathBuf::from(value(&a)?)),
            "--settings" => {
                let path = value(&a)?;
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                let parsed: RenderSettings =
                    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
                for l in &parsed.layers {
                    find_style(&l.style)
                        .ok_or(format!("{path}: unbekannter Stil '{}'", l.style))?;
                }
                from_file = Some(parsed);
            }
            "--max-edge" => {
                let v = value(&a)?;
                max_edge = Some(
                    v.parse::<usize>()
                        .ok()
                        .filter(|n| *n >= 16)
                        .ok_or(format!("--max-edge: '{v}' ist keine Pixelzahl"))?,
                );
            }
            "--ki" => ki_url = Some(value(&a)?),
            "--ki-token" => ki_token = Some(value(&a)?),
            "--ki-style" => {
                let v = value(&a)?;
                ki.style = find_style(&v)
                    .ok_or(format!("Unbekannter Stil '{v}' (siehe --list)"))?
                    .key
                    .to_string();
            }
            "--ki-strength" => ki.strength = Some(parse_percent(&value(&a)?, "KI-Übermalen")?),
            "--ki-form" => {
                let v = value(&a)?;
                let n: f32 = v
                    .trim_end_matches('%')
                    .parse()
                    .map_err(|_| format!("Formtreue: '{v}' ist keine Zahl"))?;
                ki.form = Some((n / 100.0).clamp(0.0, 1.5));
            }
            "--ki-steps" => {
                let v = value(&a)?;
                ki.steps = Some(
                    v.parse()
                        .map_err(|_| format!("KI-Schritte: '{v}' ist keine Zahl"))?,
                );
            }
            "--ki-prompt" => ki.prompt_extra = value(&a)?,
            "--ki-edge" => {
                let v = value(&a)?;
                ki.long_edge = v
                    .parse()
                    .map_err(|_| format!("--ki-edge: '{v}' ist keine Pixelzahl"))?;
            }
            "--ki-from-photo" => ki.source = Source::Foto,
            s if s.starts_with('-') && s.len() > 1 => {
                return Err(format!("Unbekannte Option '{s}'"))
            }
            _ => files.push(PathBuf::from(a)),
        }
    }
    if files.is_empty() {
        return Err("Keine Bilder angegeben (siehe --help)".into());
    }
    if output.is_some() && files.len() > 1 {
        return Err("--output geht nur mit einem Bild, sonst --out ORDNER".into());
    }
    let ki = ki_url.map(|url| KiArgs {
        url,
        token: ki_token,
        options: ki,
    });
    if let Some(settings) = from_file {
        return Ok(Some(Args {
            settings,
            format,
            out,
            output,
            max_edge,
            ki,
            files,
        }));
    }
    if layers.is_empty() {
        return Err("Mindestens ein Stil nötig, z. B. -s bleistift (siehe --list)".into());
    }
    if layers.len() > RenderSettings::MAX_LAYERS {
        return Err("Höchstens 3 Stile lassen sich mischen".into());
    }
    let settings = RenderSettings {
        layers,
        strength,
        color_fidelity: color,
        substrate,
        chaos,
        seed,
    };
    Ok(Some(Args {
        settings,
        format,
        out,
        output,
        max_edge,
        ki,
        files,
    }))
}

fn target_path(
    input: &Path,
    out: Option<&Path>,
    settings: &RenderSettings,
    format: ExportFormat,
    suffix: &str,
) -> PathBuf {
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("bild");
    let styles: Vec<&str> = settings
        .active_layers()
        .iter()
        .map(|(d, _)| d.key)
        .collect();
    let ext = if format == ExportFormat::Tiff16 {
        "tiff"
    } else {
        "png"
    };
    let variant = if settings.seed > 0 {
        format!("_v{}", settings.seed)
    } else {
        String::new()
    };
    let name = format!("{stem}_{}{variant}{suffix}.{ext}", styles.join("+"));
    let dir = out
        .map(Path::to_path_buf)
        .or_else(|| input.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    dir.join(name)
}

fn set_param(layer: &mut StyleLayer, v: &str) -> Result<(), String> {
    let def = find_style(&layer.style).expect("Stil geprüft");
    let (key, val) = v
        .split_once('=')
        .ok_or(format!("'{v}': Format NAME=WERT erwartet"))?;
    let spec = def
        .params
        .iter()
        .find(|p| p.key.eq_ignore_ascii_case(key) || p.label.eq_ignore_ascii_case(key))
        .ok_or(format!(
            "{} hat keinen Parameter '{key}' (siehe --list)",
            def.label
        ))?;
    let num = match spec.kind {
        ParamKind::Choice { options } => options
            .iter()
            .position(|o| o.eq_ignore_ascii_case(val))
            .map(|i| i as f32)
            .or_else(|| val.parse().ok())
            .ok_or(format!("{key}: '{val}' ist keine Option"))?,
        ParamKind::Range { .. } => val
            .parse()
            .map_err(|_| format!("{key}: '{val}' ist keine Zahl"))?,
    };
    layer.params.insert(spec.key.to_string(), spec.clamp(num));
    Ok(())
}

fn parse_tone(v: &str) -> Result<[f32; 3], String> {
    if let Some(hex) = v.strip_prefix('#') {
        if hex.len() == 6 {
            if let Ok(n) = u32::from_str_radix(hex, 16) {
                return Ok([(n >> 16) & 255, (n >> 8) & 255, n & 255].map(|c| c as f32 / 255.0));
            }
        }
        return Err(format!("Papierton '{v}': #rrggbb erwartet"));
    }
    TONES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(v))
        .map(|(_, c)| *c)
        .ok_or(format!("Unbekannter Papierton '{v}' (siehe --list)"))
}

fn print_list() {
    let mut group = "";
    for def in STYLES.iter() {
        if def.group != group {
            group = def.group;
            println!("\n{group}");
        }
        println!("  {:<18} {:<20} {}", def.key, def.label, def.description);
        for p in def.params {
            let range = match p.kind {
                ParamKind::Range { min, max, .. } => format!("{min}–{max}, Standard {}", p.default),
                ParamKind::Choice { options } => {
                    format!(
                        "{} (Standard {})",
                        options.join(" | "),
                        options[p.default as usize]
                    )
                }
            };
            println!("      -p {:<12} {:<24} {range}", p.key, p.label);
        }
    }
    println!("\nMalgründe (--paper)");
    for k in SubstrateKind::ALL {
        println!("  {:<18} {}", k.key(), k.label());
    }
    let tones: Vec<&str> = TONES.iter().map(|(n, _)| *n).collect();
    println!("\nPapiertöne (--tone): {} oder #rrggbb", tones.join(", "));
}

/// Stufe 1 als Untermalung in KI-Größe, dann Stufe 3 auf dem Render-Server.
fn render_ki(
    img: &Image,
    settings: &RenderSettings,
    k: &KiArgs,
    client: &photoart_ki::Client,
) -> Result<Image, String> {
    let mut options = k.options.clone();
    if options.style.is_empty() {
        options.style = settings
            .layers
            .first()
            .map(|l| l.style.clone())
            .ok_or("Kein Stil für die KI-Stufe")?;
    }
    options.chaos = settings.chaos;
    options.seed = settings.seed;
    let small = img.fit_within(options.long_edge as usize);
    let photo = encode_jpeg(&small, 95).map_err(|e| e.to_string())?;
    let under = match options.source {
        Source::Untermalung => {
            Some(encode_jpeg(&render(&small, settings), 95).map_err(|e| e.to_string())?)
        }
        Source::Foto => None,
    };
    let (st, png) = client
        .run(&options, &photo, under.as_deref(), |st| {
            if st.steps > 0 {
                eprint!("\r  KI: Schritt {}/{}   ", st.step, st.steps);
            } else if let Some(p) = st.queue_position {
                eprint!("\r  KI: wartet (Platz {p})   ");
            }
            false
        })
        .map_err(|e| e.to_string())?;
    eprintln!(
        "\r  KI: {} Schritte in {:.1} s     ",
        st.steps,
        st.elapsed_ms as f32 / 1000.0
    );
    decode_image(&png).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(dir) = &args.out {
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("Fehler: Zielordner {}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
    }
    let client = match &args.ki {
        Some(k) => match photoart_ki::Client::new(&k.url, k.token.as_deref()) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("Fehler: {e}");
                return ExitCode::from(2);
            }
        },
        None => None,
    };
    let mut failed = 0;
    let total = args.files.len();
    for (n, file) in args.files.iter().enumerate() {
        let start = Instant::now();
        let suffix = if args.ki.is_some() { "_ki" } else { "" };
        let target = args.output.clone().unwrap_or_else(|| {
            target_path(
                file,
                args.out.as_deref(),
                &args.settings,
                args.format,
                suffix,
            )
        });
        let result = load_image(file)
            .map_err(|e| e.to_string())
            .map(|img| match args.max_edge {
                Some(edge) => img.fit_within(edge),
                None => img,
            })
            .and_then(|img| match (&args.ki, &client) {
                (Some(k), Some(c)) => render_ki(&img, &args.settings, k, c),
                _ => Ok(render(&img, &args.settings)),
            })
            .and_then(|img| {
                save_image(&img, &target, args.format)
                    .map(|_| img)
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok(img) => println!(
                "[{}/{total}] {} → {} ({}×{}, {:.2} s)",
                n + 1,
                file.display(),
                target.display(),
                img.width,
                img.height,
                start.elapsed().as_secs_f32()
            ),
            Err(e) => {
                failed += 1;
                eprintln!("[{}/{total}] {}: {e}", n + 1, file.display());
            }
        }
    }
    if failed > 0 {
        eprintln!("{failed} von {total} Bildern fehlgeschlagen");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
