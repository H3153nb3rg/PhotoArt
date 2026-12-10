// SPDX-License-Identifier: GPL-3.0-or-later
//! PhotoArt Desktop-App: Tauri-Befehle zwischen Oberfläche und Rust-Kern.
//!
//! Die Oberfläche arbeitet auf einer verkleinerten Vorschau (lange Kante
//! höchstens [`PREVIEW_EDGE`] px). Stilergebnisse werden je Stil zwischen-
//! gespeichert, sodass Stärke, Farbtreue und Mischgewichte sofort reagieren.
//! Der Export rechnet dieselben Einstellungen in voller Auflösung.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use photoart_core::io::encode_jpeg;
use photoart_core::{
    compose, load_image, render, save_image, ExportFormat, Image, RenderSettings, StyleId,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::ipc::Response;
use tauri::State;

const PREVIEW_EDGE: usize = 1600;
const THUMB_EDGE: usize = 240;

struct Session {
    id: u64,
    original: Arc<Image>,
    preview: Arc<Image>,
    thumb: Arc<Image>,
    cache: HashMap<StyleId, Arc<Image>>,
}

#[derive(Default)]
struct AppState {
    session: Mutex<Option<Session>>,
    next_id: AtomicU64,
}

type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StyleInfo {
    key: &'static str,
    label: &'static str,
    group: &'static str,
}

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

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Interner Fehler: {e}"))?
}

/// Momentaufnahme der geöffneten Bilder, damit nicht unter der Sperre gerechnet wird.
struct Snapshot {
    id: u64,
    original: Arc<Image>,
    preview: Arc<Image>,
    thumb: Arc<Image>,
}

fn current(state: &AppState) -> CmdResult<Snapshot> {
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

#[tauri::command]
fn list_styles() -> Vec<StyleInfo> {
    StyleId::ALL
        .iter()
        .map(|s| StyleInfo {
            key: s.key(),
            label: s.label(),
            group: s.group(),
        })
        .collect()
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
async fn style_thumbnail(style: StyleId, state: State<'_, Arc<AppState>>) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let thumb = current(&state)?.thumb;
        let out = style.apply(&thumb);
        Ok(Response::new(
            encode_jpeg(&out, 85).map_err(|e| e.to_string())?,
        ))
    })
    .await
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
        let mut styled: Vec<(Arc<Image>, f32)> = Vec::new();
        for layer in settings.active_layers() {
            let cached = state
                .session
                .lock()
                .map_err(|_| "Sperre defekt")?
                .as_ref()
                .and_then(|s| s.cache.get(&layer.style).cloned());
            let img = match cached {
                Some(img) => img,
                None => {
                    let img = Arc::new(layer.style.apply(&preview));
                    if let Some(s) = state.session.lock().map_err(|_| "Sperre defekt")?.as_mut() {
                        if s.id == id {
                            s.cache.insert(layer.style, img.clone());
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
            list_styles,
            open_image,
            original_preview,
            style_thumbnail,
            render_preview,
            export_image
        ])
        .run(tauri::generate_context!())
        .expect("PhotoArt konnte nicht gestartet werden");
}
