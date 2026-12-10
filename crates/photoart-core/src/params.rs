// SPDX-License-Identifier: GPL-3.0-or-later
//! Beschreibung und Auswertung stilspezifischer Parameter.

use serde::Serialize;
use std::collections::BTreeMap;

/// Art eines Parameters: Schieberegler oder Auswahlliste.
#[derive(Copy, Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ParamKind {
    Range { min: f32, max: f32, step: f32 },
    Choice { options: &'static [&'static str] },
}

#[derive(Copy, Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub default: f32,
    #[serde(flatten)]
    pub kind: ParamKind,
}

impl ParamSpec {
    /// Prozent-Regler 0–100.
    pub const fn pct(
        key: &'static str,
        label: &'static str,
        default: f32,
        hint: &'static str,
    ) -> Self {
        ParamSpec {
            key,
            label,
            hint,
            default,
            kind: ParamKind::Range {
                min: 0.0,
                max: 100.0,
                step: 1.0,
            },
        }
    }

    /// Winkel in Grad 0–180.
    pub const fn angle(
        key: &'static str,
        label: &'static str,
        default: f32,
        hint: &'static str,
    ) -> Self {
        ParamSpec {
            key,
            label,
            hint,
            default,
            kind: ParamKind::Range {
                min: 0.0,
                max: 180.0,
                step: 1.0,
            },
        }
    }

    /// Auswahlliste; der Wert ist der Index der Option.
    pub const fn choice(
        key: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        default: usize,
        hint: &'static str,
    ) -> Self {
        ParamSpec {
            key,
            label,
            hint,
            default: default as f32,
            kind: ParamKind::Choice { options },
        }
    }

    pub fn clamp(&self, v: f32) -> f32 {
        match self.kind {
            ParamKind::Range { min, max, .. } => v.clamp(min, max),
            ParamKind::Choice { options } => v.round().clamp(0.0, (options.len() - 1) as f32),
        }
    }
}

/// Werte, wie sie aus Oberfläche oder Kommandozeile kommen.
pub type ParamValues = BTreeMap<String, f32>;

/// Parameter eines Stils mit Standardwerten für fehlende Einträge.
#[derive(Copy, Clone)]
pub struct Params<'a> {
    pub specs: &'static [ParamSpec],
    pub values: &'a ParamValues,
}

impl<'a> Params<'a> {
    pub fn new(specs: &'static [ParamSpec], values: &'a ParamValues) -> Self {
        Params { specs, values }
    }

    pub fn has(&self, key: &str) -> bool {
        self.specs.iter().any(|p| p.key == key)
    }

    pub fn get(&self, key: &str) -> f32 {
        let spec = self
            .specs
            .iter()
            .find(|p| p.key == key)
            .unwrap_or_else(|| panic!("Unbekannter Parameter '{key}'"));
        spec.clamp(self.values.get(key).copied().unwrap_or(spec.default))
    }

    /// Prozentwert als 0..1.
    pub fn pct(&self, key: &str) -> f32 {
        self.get(key) / 100.0
    }

    pub fn choice(&self, key: &str) -> usize {
        self.get(key) as usize
    }
}
