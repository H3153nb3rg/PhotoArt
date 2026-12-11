// SPDX-License-Identifier: GPL-3.0-or-later
//! Client für den PhotoArt-Render-Server (Render-Stufe 3, Diffusion).
//!
//! Lokal und in der Cloud spricht die App denselben Server an, nur die
//! Adresse unterscheidet sich. Der Server übermalt die Stufe-1-Untermalung
//! mit einem Diffusionsmodell, geführt von den Konturen des Fotos.
//!
//! Bilder gehen als Base64-JPEG im JSON-Körper hin, das Ergebnis kommt als PNG.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{Duration, Instant};

/// Standardadresse eines Servers auf demselben Rechner.
pub const DEFAULT_URL: &str = "http://127.0.0.1:8765";

const MAX_RESULT_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct KiError(pub String);

impl fmt::Display for KiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for KiError {}

pub type Result<T> = std::result::Result<T, KiError>;

/// Informationen über den Server und sein Modell.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub api: u32,
    pub backend: String,
    pub model: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub vram_mb: Option<u64>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub busy: u32,
    #[serde(default)]
    pub error: Option<String>,
}

/// KI-Rezept eines Stils, wie der Server es kennt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub key: String,
    pub label: String,
    pub prompt: String,
    pub strength: f32,
    pub form: f32,
    pub guidance: f32,
    pub steps: u32,
    #[serde(default)]
    pub focus: bool,
}

/// Was übermalt wird.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Stufe-1-Ergebnis mit allen Einstellungen (Malgrund, Palette, Pinselführung)
    #[default]
    Untermalung,
    /// direkt das Foto, die KI entscheidet alles selbst
    Foto,
}

/// Regler der KI-Stufe. `None` = Wert aus dem Rezept des Servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KiOptions {
    pub style: String,
    #[serde(default)]
    pub source: Source,
    /// Übermalen 0..1 (Rauschstärke des Bild-zu-Bild-Verfahrens)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<f32>,
    /// Formtreue 0..1.5 (Gewicht der Konturführung)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance: Option<f32>,
    #[serde(default)]
    pub chaos: f32,
    #[serde(default)]
    pub seed: u32,
    #[serde(default)]
    pub prompt_extra: String,
    /// Lange Kante des KI-Bilds in Pixeln
    #[serde(default = "default_edge")]
    pub long_edge: u32,
}

fn default_edge() -> u32 {
    1152
}

impl Default for KiOptions {
    fn default() -> Self {
        KiOptions {
            style: String::new(),
            source: Source::default(),
            strength: None,
            form: None,
            steps: None,
            guidance: None,
            chaos: 0.0,
            seed: 0,
            prompt_extra: String::new(),
            long_edge: default_edge(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JobRequest<'a> {
    #[serde(flatten)]
    options: &'a KiOptions,
    photo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    underpainting: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStatus {
    pub id: String,
    /// queued | running | done | failed | cancelled
    pub state: String,
    pub step: u32,
    pub steps: u32,
    #[serde(default)]
    pub queue_position: Option<u32>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub preview_seq: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub params: serde_json::Value,
    #[serde(default)]
    pub stats: serde_json::Value,
}

impl JobStatus {
    pub fn finished(&self) -> bool {
        matches!(self.state.as_str(), "done" | "failed" | "cancelled")
    }
}

/// Liegt die Adresse auf diesem Rechner? Sonst verlässt das Foto den Rechner.
pub fn is_local(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split('/').next().unwrap_or("");
    let host = if let Some(h) = host.strip_prefix('[') {
        h.split(']').next().unwrap_or("")
    } else {
        host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host)
    };
    host.eq_ignore_ascii_case("localhost") || host.starts_with("127.") || host == "::1"
}

#[derive(Deserialize)]
struct ErrorBody {
    detail: serde_json::Value,
}

pub struct Client {
    agent: ureq::Agent,
    base: String,
    token: Option<String>,
}

impl Client {
    pub fn new(url: &str, token: Option<&str>) -> Result<Self> {
        let base = url.trim().trim_end_matches('/').to_string();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(KiError(format!(
                "Server-Adresse '{base}' muss mit http:// oder https:// beginnen"
            )));
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .into();
        Ok(Client {
            agent,
            base,
            token: token
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from),
        })
    }

    pub fn url(&self) -> &str {
        &self.base
    }

    fn auth<B>(&self, req: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        match &self.token {
            Some(t) => req.header("Authorization", &format!("Bearer {t}")),
            None => req,
        }
    }

    fn net(&self, e: ureq::Error) -> KiError {
        KiError(format!("Render-Server {} nicht erreichbar: {e}", self.base))
    }

    fn check(
        &self,
        mut resp: ureq::http::Response<ureq::Body>,
    ) -> Result<ureq::http::Response<ureq::Body>> {
        let status = resp.status().as_u16();
        if status < 400 {
            return Ok(resp);
        }
        let detail = resp
            .body_mut()
            .read_json::<ErrorBody>()
            .ok()
            .map(|b| match b.detail {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            })
            .unwrap_or_default();
        Err(KiError(match status {
            401 => "Render-Server: Zugangsschlüssel fehlt oder ist falsch".into(),
            _ if detail.is_empty() => format!("Render-Server antwortet mit Fehler {status}"),
            _ => format!("Render-Server: {detail}"),
        }))
    }

    fn get(&self, path: &str) -> Result<ureq::http::Response<ureq::Body>> {
        let resp = self
            .auth(self.agent.get(format!("{}{path}", self.base)))
            .call()
            .map_err(|e| self.net(e))?;
        self.check(resp)
    }

    fn json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.get(path)?
            .body_mut()
            .read_json()
            .map_err(|e| KiError(format!("Antwort des Render-Servers unlesbar: {e}")))
    }

    pub fn info(&self) -> Result<ServerInfo> {
        self.json("/v1/info")
    }

    pub fn styles(&self) -> Result<Vec<Recipe>> {
        self.json("/v1/styles")
    }

    /// Legt einen Auftrag an. `photo` und `underpainting` sind kodierte Bilder (JPEG/PNG).
    pub fn submit(
        &self,
        options: &KiOptions,
        photo: &[u8],
        underpainting: Option<&[u8]>,
    ) -> Result<JobStatus> {
        let body = JobRequest {
            options,
            photo: B64.encode(photo),
            underpainting: underpainting.map(|u| B64.encode(u)),
        };
        let resp = self
            .auth(self.agent.post(format!("{}/v1/jobs", self.base)))
            .send_json(&body)
            .map_err(|e| self.net(e))?;
        self.check(resp)?
            .body_mut()
            .read_json()
            .map_err(|e| KiError(format!("Antwort des Render-Servers unlesbar: {e}")))
    }

    pub fn status(&self, id: &str) -> Result<JobStatus> {
        self.json(&format!("/v1/jobs/{id}"))
    }

    /// Letztes Zwischenbild als JPEG, `None` solange es keins gibt.
    pub fn preview(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let mut resp = self.get(&format!("/v1/jobs/{id}/preview"))?;
        if resp.status().as_u16() == 204 {
            return Ok(None);
        }
        resp.body_mut()
            .with_config()
            .limit(MAX_RESULT_BYTES)
            .read_to_vec()
            .map(Some)
            .map_err(|e| self.net(e))
    }

    /// Ergebnis als PNG.
    pub fn result(&self, id: &str) -> Result<Vec<u8>> {
        self.get(&format!("/v1/jobs/{id}/result"))?
            .body_mut()
            .with_config()
            .limit(MAX_RESULT_BYTES)
            .read_to_vec()
            .map_err(|e| self.net(e))
    }

    pub fn cancel(&self, id: &str) -> Result<()> {
        let resp = self
            .auth(self.agent.delete(format!("{}/v1/jobs/{id}", self.base)))
            .call()
            .map_err(|e| self.net(e))?;
        self.check(resp).map(|_| ())
    }

    /// Auftrag anlegen und bis zum Ende abfragen. `on_progress` liefert
    /// `true`, um abzubrechen. Gibt Endstatus und PNG zurück.
    pub fn run(
        &self,
        options: &KiOptions,
        photo: &[u8],
        underpainting: Option<&[u8]>,
        mut on_progress: impl FnMut(&JobStatus) -> bool,
    ) -> Result<(JobStatus, Vec<u8>)> {
        let mut st = self.submit(options, photo, underpainting)?;
        let start = Instant::now();
        let mut cancelled = false;
        while !st.finished() {
            std::thread::sleep(Duration::from_millis(250));
            st = self.status(&st.id)?;
            if !cancelled && on_progress(&st) {
                self.cancel(&st.id)?;
                cancelled = true;
            }
            if start.elapsed() > Duration::from_secs(30 * 60) {
                self.cancel(&st.id).ok();
                return Err(KiError("KI-Rendering nach 30 Minuten abgebrochen".into()));
            }
        }
        match st.state.as_str() {
            "done" => {
                let png = self.result(&st.id)?;
                Ok((st, png))
            }
            "cancelled" => Err(KiError("KI-Rendering abgebrochen".into())),
            _ => Err(KiError(format!(
                "KI-Rendering fehlgeschlagen: {}",
                st.error.clone().unwrap_or_default()
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_detection() {
        assert!(is_local("http://127.0.0.1:8765"));
        assert!(is_local("http://localhost:8765/"));
        assert!(is_local("http://[::1]:8765"));
        assert!(!is_local("https://render.example.org"));
        assert!(!is_local("http://192.168.1.20:8765"));
    }

    #[test]
    fn options_serialize_camel_case_and_skip_defaults() {
        let o = KiOptions {
            style: "watercolor".into(),
            strength: Some(0.4),
            long_edge: 1024,
            prompt_extra: "abend".into(),
            ..Default::default()
        };
        let v = serde_json::to_value(&o).unwrap();
        assert_eq!(v["longEdge"], 1024);
        assert_eq!(v["promptExtra"], "abend");
        assert_eq!(v["source"], "untermalung");
        assert!(v.get("form").is_none());
    }

    #[test]
    fn rejects_bad_url() {
        assert!(Client::new("127.0.0.1:8765", None).is_err());
        assert!(Client::new("http://127.0.0.1:8765/", Some(" "))
            .unwrap()
            .token
            .is_none());
    }

    #[test]
    fn unreachable_server_gives_german_error() {
        let c = Client::new("http://127.0.0.1:9", None).unwrap();
        let e = c.info().unwrap_err().to_string();
        assert!(e.contains("nicht erreichbar"), "{e}");
    }
}
