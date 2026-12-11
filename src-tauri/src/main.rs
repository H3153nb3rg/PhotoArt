// SPDX-License-Identifier: GPL-3.0-or-later
//! PhotoArt Desktop-App: Tauri-Befehle zwischen Oberfläche und Rust-Kern.
//!
//! Die Oberfläche arbeitet auf einer verkleinerten Vorschau (lange Kante
//! höchstens [`PREVIEW_EDGE`] px). Stilergebnisse werden je Stil, Parameter
//! und Malgrund zwischengespeichert, sodass Stärke, Farbtreue und
//! Mischgewichte sofort reagieren. Der Export rechnet dieselben
//! Einstellungen in voller Auflösung.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ki;

use photoart_core::io::encode_jpeg;
use photoart_core::{
    compose, find_style, load_image, render, save_image, ExportFormat, Image, RenderSettings,
    StyleDef, Substrate, SubstrateKind, STYLES, TONES,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::ipc::Response;
use tauri::State;

const PREVIEW_EDGE: usize = 1400;
const THUMB_EDGE: usize = 240;
const CACHE_LIMIT: usize = 24;

struct Session {
    id: u64,
    original: Arc<Image>,
    preview: Arc<Image>,
    thumb: Arc<Image>,
    /// Stilergebnisse der Vorschau, Schlüssel: Stil, Parameter, Malgrund
    cache: HashMap<String, Arc<Image>>,
    /// Malgrund der Vorschau, Schlüssel: Art, Ton, Relief
    substrate: Option<(String, Arc<Substrate>)>,
}

#[derive(Default)]
struct AppState {
    session: Mutex<Option<Session>>,
    next_id: AtomicU64,
    ki: Mutex<Option<ki::KiRun>>,
}

pub(crate) type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenInfo {
    name: String,
    width: usize,
    height: usize,
    preview_width: usize,
    preview_height: usize,
    millis: u128,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportInfo {
    path: String,
    width: usize,
    height: usize,
    millis: u128,
}

#[derive(Serialize)]
struct SubstrateInfo {
    key: SubstrateKind,
    label: &'static str,
}

#[derive(Serialize)]
struct ToneInfo {
    name: &'static str,
    rgb: [f32; 3],
}

#[derive(Serialize)]
struct Catalog {
    styles: &'static [StyleDef],
    substrates: Vec<SubstrateInfo>,
    tones: Vec<ToneInfo>,
}

pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Interner Fehler: {e}"))?
}

/// Momentaufnahme der geöffneten Bilder, damit nicht unter der Sperre gerechnet wird.
pub(crate) struct Snapshot {
    id: u64,
    original: Arc<Image>,
    preview: Arc<Image>,
    thumb: Arc<Image>,
}

pub(crate) fn current(state: &AppState) -> CmdResult<Snapshot> {
    let guard = state.session.lock().map_err(|_| "Sperre defekt")?;
    let s = guard.as_ref().ok_or("Noch kein Bild geöffnet")?;
    Ok(Snapshot {
        id: s.id,
        original: s.original.clone(),
        preview: s.preview.clone(),
        thumb: s.thumb.clone(),
    })
}

/// Datei, die beim Start übergeben wurde (z. B. über "Öffnen mit" im Explorer).
#[tauri::command]
fn startup_file() -> Option<String> {
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .map(|p| p.display().to_string())
}

/// Stile mit Parametern, Malgründe und Papiertöne für die Oberfläche.
#[tauri::command]
fn catalog() -> Catalog {
    Catalog {
        styles: &STYLES,
        substrates: SubstrateKind::ALL
            .iter()
            .map(|k| SubstrateInfo {
                key: *k,
                label: k.label(),
            })
            .collect(),
        tones: TONES
            .iter()
            .map(|(name, rgb)| ToneInfo { name, rgb: *rgb })
            .collect(),
    }
}

#[tauri::command]
async fn open_image(path: PathBuf, state: State<'_, Arc<AppState>>) -> CmdResult<OpenInfo> {
    let state = state.inner().clone();
    blocking(move || {
        let start = Instant::now();
        let original = load_image(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let preview = original.fit_within(PREVIEW_EDGE);
        let thumb = preview.fit_within(THUMB_EDGE);
        let info = OpenInfo {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            width: original.width,
            height: original.height,
            preview_width: preview.width,
            preview_height: preview.height,
            millis: start.elapsed().as_millis(),
        };
        let id = state.next_id.fetch_add(1, Ordering::SeqCst);
        *state.session.lock().map_err(|_| "Sperre defekt")? = Some(Session {
            id,
            original: Arc::new(original),
            preview: Arc::new(preview),
            thumb: Arc::new(thumb),
            cache: HashMap::new(),
            substrate: None,
        });
        Ok(info)
    })
    .await
}

/// Vorschau des Originals als JPEG.
#[tauri::command]
async fn original_preview(state: State<'_, Arc<AppState>>) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let preview = current(&state)?.preview;
        Ok(Response::new(
            encode_jpeg(&preview, 92).map_err(|e| e.to_string())?,
        ))
    })
    .await
}

/// Kleines Vorschaubild des eigenen Fotos im jeweiligen Stil (für die Stilkacheln).
#[tauri::command]
async fn style_thumbnail(style: String, state: State<'_, Arc<AppState>>) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let def = find_style(&style).ok_or(format!("Unbekannter Stil '{style}'"))?;
        let thumb = current(&state)?.thumb;
        let out = def.apply_default(&thumb);
        Ok(Response::new(
            encode_jpeg(&out, 85).map_err(|e| e.to_string())?,
        ))
    })
    .await
}

fn preview_substrate(
    state: &AppState,
    id: u64,
    settings: &RenderSettings,
    preview: &Image,
) -> CmdResult<Arc<Substrate>> {
    let (kind, tone, relief) = settings.resolve_substrate();
    let key = format!("{kind:?}|{tone:?}|{relief}");
    if let Some(s) = state.session.lock().map_err(|_| "Sperre defekt")?.as_ref() {
        if let Some((k, sub)) = &s.substrate {
            if *k == key {
                return Ok(sub.clone());
            }
        }
    }
    let sub = Arc::new(Substrate::new(
        kind,
        tone,
        relief,
        preview.width,
        preview.height,
    ));
    if let Some(s) = state.session.lock().map_err(|_| "Sperre defekt")?.as_mut() {
        if s.id == id {
            s.substrate = Some((key, sub.clone()));
            // anderer Malgrund: alte Stilergebnisse passen nicht mehr
            s.cache.clear();
        }
    }
    Ok(sub)
}

/// Rendert die Vorschau mit den aktuellen Einstellungen und liefert ein JPEG.
#[tauri::command]
async fn render_preview(
    settings: RenderSettings,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let Snapshot { id, preview, .. } = current(&state)?;
        let sub = preview_substrate(&state, id, &settings, &preview)?;
        let mut styled: Vec<(Arc<Image>, f32)> = Vec::new();
        for (def, layer) in settings.active_layers() {
            let var = settings.variation();
            let key = format!(
                "{}|{}|{}|{}",
                def.key,
                serde_json::to_string(&layer.params).unwrap_or_default(),
                var.chaos,
                var.seed
            );
            let cached = state
                .session
                .lock()
                .map_err(|_| "Sperre defekt")?
                .as_ref()
                .and_then(|s| s.cache.get(&key).cloned());
            let img = match cached {
                Some(img) => img,
                None => {
                    let img = Arc::new(def.apply(&preview, &layer.params, &sub, var));
                    if let Some(s) = state.session.lock().map_err(|_| "Sperre defekt")?.as_mut() {
                        if s.id == id {
                            if s.cache.len() >= CACHE_LIMIT {
                                s.cache.clear();
                            }
                            s.cache.insert(key, img.clone());
                        }
                    }
                    img
                }
            };
            styled.push((img, layer.weight));
        }
        let refs: Vec<(&Image, f32)> = styled.iter().map(|(i, w)| (i.as_ref(), *w)).collect();
        let out = compose(&preview, &refs, &settings);
        Ok(Response::new(
            encode_jpeg(&out, 90).map_err(|e| e.to_string())?,
        ))
    })
    .await
}

/// Rendert in voller Auflösung und speichert als PNG (8 Bit) oder TIFF (16 Bit).
#[tauri::command]
async fn export_image(
    path: PathBuf,
    settings: RenderSettings,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<ExportInfo> {
    let state = state.inner().clone();
    blocking(move || {
        let format =
            ExportFormat::from_path(&path).ok_or("Bitte als .png, .tif oder .tiff speichern")?;
        let original = current(&state)?.original;
        let start = Instant::now();
        let out = render(&original, &settings);
        save_image(&out, &path, format).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(ExportInfo {
            path: path.display().to_string(),
            width: out.width,
            height: out.height,
            millis: start.elapsed().as_millis(),
        })
    })
    .await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(AppState::default()))
        .invoke_handler(tauri::generate_handler![
            startup_file,
            catalog,
            open_image,
            original_preview,
            style_thumbnail,
            render_preview,
            export_image,
            ki::ki_connect,
            ki::ki_start,
            ki::ki_poll,
            ki::ki_preview,
            ki::ki_cancel,
            ki::ki_image,
            ki::ki_export,
            ki::ki_vote,
            ki::ki_votes
        ])
        .run(tauri::generate_context!())
        .expect("PhotoArt konnte nicht gestartet werden");
}
