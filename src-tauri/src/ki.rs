// SPDX-License-Identifier: GPL-3.0-or-later
//! KI-Stufe (Render-Stufe 3): Anbindung an den Render-Server.
//!
//! Die App rechnet die Stufe-1-Untermalung mit allen Einstellungen in der
//! Größe des KI-Bilds und schickt sie mit dem Foto an den Server. Der Server
//! übermalt sie mit einem Diffusionsmodell. Lokal oder Cloud ist nur eine
//! Frage der Adresse.
//!
//! Für die Messung im KI-Prototyp gibt es einen Blindtest: Stufe 1 und KI in
//! zufälliger Reihenfolge, die Wahl landet in `ki-blindtest.jsonl` im
//! App-Datenordner.

use crate::{blocking, current, AppState, CmdResult};
use photoart_core::io::encode_jpeg;
use photoart_core::{decode_image, render, save_image, ExportFormat, Image, RenderSettings};
use photoart_ki::{Client, JobStatus, KiOptions, Recipe, ServerInfo};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tauri::ipc::Response;
use tauri::{Manager, State};

/// Laufender oder letzter KI-Auftrag.
pub struct KiRun {
    session: u64,
    url: String,
    token: Option<String>,
    job: String,
    options: KiOptions,
    /// Untermalung in KI-Größe (für Blindtest und Vergleich)
    stage1: Arc<Image>,
    result: Option<Arc<Image>>,
    preview_size: (usize, usize),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerAccess {
    url: String,
    #[serde(default)]
    token: Option<String>,
}

impl ServerAccess {
    fn client(&self) -> CmdResult<Client> {
        Client::new(&self.url, self.token.as_deref()).map_err(|e| e.to_string())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    info: ServerInfo,
    styles: Vec<Recipe>,
    local: bool,
    millis: u128,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    status: JobStatus,
    /// Ergebnis liegt vor und kann mit `ki_image` geholt werden
    ready: bool,
}

fn lock_ki(state: &AppState) -> CmdResult<std::sync::MutexGuard<'_, Option<KiRun>>> {
    state.ki.lock().map_err(|_| "Sperre defekt".to_string())
}

fn run_client(run: &KiRun) -> CmdResult<Client> {
    Client::new(&run.url, run.token.as_deref()).map_err(|e| e.to_string())
}

/// Verbindung prüfen, Modell und KI-Rezepte holen.
#[tauri::command]
pub async fn ki_connect(server: ServerAccess) -> CmdResult<Connection> {
    blocking(move || {
        let start = Instant::now();
        let client = server.client()?;
        let info = client.info().map_err(|e| e.to_string())?;
        if info.api != 1 {
            return Err(format!(
                "Render-Server spricht API-Version {}, die App erwartet 1",
                info.api
            ));
        }
        let styles = client.styles().map_err(|e| e.to_string())?;
        Ok(Connection {
            info,
            styles,
            local: photoart_ki::is_local(client.url()),
            millis: start.elapsed().as_millis(),
        })
    })
    .await
}

/// Untermalung rechnen und KI-Auftrag anlegen.
#[tauri::command]
pub async fn ki_start(
    server: ServerAccess,
    settings: RenderSettings,
    options: KiOptions,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<JobStatus> {
    let state = state.inner().clone();
    blocking(move || {
        let snap = current(&state)?;
        let client = server.client()?;
        let small = snap.original.fit_within(options.long_edge as usize);
        let stage1 = Arc::new(render(&small, &settings));
        let photo = encode_jpeg(&small, 95).map_err(|e| e.to_string())?;
        let under = match options.source {
            photoart_ki::Source::Untermalung => {
                Some(encode_jpeg(&stage1, 95).map_err(|e| e.to_string())?)
            }
            photoart_ki::Source::Foto => None,
        };
        // alten Auftrag abbrechen, falls er noch läuft
        if let Some(old) = lock_ki(&state)?.take() {
            if old.result.is_none() {
                if let Ok(c) = run_client(&old) {
                    c.cancel(&old.job).ok();
                }
            }
        }
        let status = client
            .submit(&options, &photo, under.as_deref())
            .map_err(|e| e.to_string())?;
        *lock_ki(&state)? = Some(KiRun {
            session: snap.id,
            url: server.url.clone(),
            token: server.token.clone(),
            job: status.id.clone(),
            options,
            stage1,
            result: None,
            preview_size: (snap.preview.width, snap.preview.height),
        });
        Ok(status)
    })
    .await
}

/// Fortschritt abfragen; ist der Auftrag fertig, wird das Ergebnis geladen.
#[tauri::command]
pub async fn ki_poll(state: State<'_, Arc<AppState>>) -> CmdResult<Poll> {
    let state = state.inner().clone();
    blocking(move || {
        let (client, job, done) = {
            let guard = lock_ki(&state)?;
            let run = guard.as_ref().ok_or("Kein KI-Auftrag")?;
            (run_client(run)?, run.job.clone(), run.result.is_some())
        };
        let status = client.status(&job).map_err(|e| e.to_string())?;
        if status.state == "done" && !done {
            let png = client.result(&job).map_err(|e| e.to_string())?;
            let img = decode_image(&png).map_err(|e| e.to_string())?;
            let mut guard = lock_ki(&state)?;
            if let Some(run) = guard.as_mut().filter(|r| r.job == job) {
                run.result = Some(Arc::new(img));
            }
        }
        let ready = lock_ki(&state)?
            .as_ref()
            .is_some_and(|r| r.job == job && r.result.is_some());
        Ok(Poll { status, ready })
    })
    .await
}

/// Letztes Zwischenbild als JPEG (leer, solange es keins gibt).
#[tauri::command]
pub async fn ki_preview(state: State<'_, Arc<AppState>>) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let (client, job) = {
            let guard = lock_ki(&state)?;
            let run = guard.as_ref().ok_or("Kein KI-Auftrag")?;
            (run_client(run)?, run.job.clone())
        };
        let bytes = client.preview(&job).map_err(|e| e.to_string())?;
        Ok(Response::new(bytes.unwrap_or_default()))
    })
    .await
}

#[tauri::command]
pub async fn ki_cancel(state: State<'_, Arc<AppState>>) -> CmdResult<()> {
    let state = state.inner().clone();
    blocking(move || {
        let (client, job) = {
            let guard = lock_ki(&state)?;
            let Some(run) = guard.as_ref() else {
                return Ok(());
            };
            (run_client(run)?, run.job.clone())
        };
        client.cancel(&job).map_err(|e| e.to_string())
    })
    .await
}

fn resize(img: &Image, w: usize, h: usize) -> Image {
    if img.width == w && img.height == h {
        return img.clone();
    }
    let rgb = image::imageops::resize(
        &img.to_rgb32f(),
        w as u32,
        h as u32,
        image::imageops::FilterType::Lanczos3,
    );
    Image::from_dynamic(&image::DynamicImage::ImageRgb32F(rgb))
}

/// KI-Ergebnis (`which` = "ki") oder die Untermalung (`which` = "stufe1"),
/// skaliert auf die Größe der Vorschau, als JPEG.
#[tauri::command]
pub async fn ki_image(which: String, state: State<'_, Arc<AppState>>) -> CmdResult<Response> {
    let state = state.inner().clone();
    blocking(move || {
        let (img, size) = {
            let guard = lock_ki(&state)?;
            let run = guard.as_ref().ok_or("Kein KI-Auftrag")?;
            let img = match which.as_str() {
                "ki" => run
                    .result
                    .clone()
                    .ok_or("KI-Ergebnis liegt noch nicht vor")?,
                _ => run.stage1.clone(),
            };
            (img, run.preview_size)
        };
        let out = resize(&img, size.0, size.1);
        Ok(Response::new(
            encode_jpeg(&out, 92).map_err(|e| e.to_string())?,
        ))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KiExport {
    path: String,
    width: usize,
    height: usize,
}

/// Speichert das KI-Ergebnis in seiner Auflösung (lange Kante des KI-Laufs).
#[tauri::command]
pub async fn ki_export(path: PathBuf, state: State<'_, Arc<AppState>>) -> CmdResult<KiExport> {
    let state = state.inner().clone();
    blocking(move || {
        let format =
            ExportFormat::from_path(&path).ok_or("Bitte als .png, .tif oder .tiff speichern")?;
        let img = {
            let guard = lock_ki(&state)?;
            let run = guard.as_ref().ok_or("Kein KI-Auftrag")?;
            if run.session != current(&state)?.id {
                return Err("Das KI-Ergebnis gehört zu einem anderen Bild".into());
            }
            run.result
                .clone()
                .ok_or("KI-Ergebnis liegt noch nicht vor")?
        };
        save_image(&img, &path, format).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(KiExport {
            path: path.display().to_string(),
            width: img.width,
            height: img.height,
        })
    })
    .await
}

// ---------- Blindtest ----------

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vote {
    /// "ki", "stufe1" oder "gleich"
    winner: String,
    /// Die KI hat das Motiv entstellt (Gesicht, Hände, Form)
    #[serde(default)]
    form_defect: bool,
    #[serde(default)]
    image: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoteRecord {
    time: u64,
    style: String,
    winner: String,
    form_defect: bool,
    image: String,
    options: KiOptions,
    status: serde_json::Value,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    ki: u32,
    stufe1: u32,
    gleich: u32,
    form_defect: u32,
}

fn votes_file(app: &tauri::AppHandle) -> CmdResult<PathBuf> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("ki-blindtest.jsonl"))
}

fn tally(path: &PathBuf) -> BTreeMap<String, Tally> {
    let mut out: BTreeMap<String, Tally> = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return out;
    };
    for rec in text
        .lines()
        .filter_map(|l| serde_json::from_str::<VoteRecord>(l).ok())
    {
        let t = out.entry(rec.style).or_default();
        match rec.winner.as_str() {
            "ki" => t.ki += 1,
            "stufe1" => t.stufe1 += 1,
            _ => t.gleich += 1,
        }
        if rec.form_defect {
            t.form_defect += 1;
        }
    }
    out
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteSummary {
    file: String,
    styles: BTreeMap<String, Tally>,
}

/// Blindtest-Wahl speichern und Auswertung je Stil zurückgeben.
#[tauri::command]
pub async fn ki_vote(
    vote: Vote,
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<VoteSummary> {
    let state = state.inner().clone();
    blocking(move || {
        let path = votes_file(&app)?;
        let rec = {
            let guard = lock_ki(&state)?;
            let run = guard.as_ref().ok_or("Kein KI-Auftrag")?;
            let client = run_client(run)?;
            let status = client
                .status(&run.job)
                .ok()
                .and_then(|s| serde_json::to_value(s).ok())
                .unwrap_or_default();
            VoteRecord {
                time: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
                style: run.options.style.clone(),
                winner: vote.winner,
                form_defect: vote.form_defect,
                image: vote.image,
                options: run.options.clone(),
                status,
            }
        };
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        writeln!(
            f,
            "{}",
            serde_json::to_string(&rec).map_err(|e| e.to_string())?
        )
        .map_err(|e| e.to_string())?;
        Ok(VoteSummary {
            file: path.display().to_string(),
            styles: tally(&path),
        })
    })
    .await
}

/// Bisherige Blindtest-Auswertung.
#[tauri::command]
pub async fn ki_votes(app: tauri::AppHandle) -> CmdResult<VoteSummary> {
    blocking(move || {
        let path = votes_file(&app)?;
        Ok(VoteSummary {
            file: path.display().to_string(),
            styles: tally(&path),
        })
    })
    .await
}
