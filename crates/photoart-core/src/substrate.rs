// SPDX-License-Identifier: GPL-3.0-or-later
//! Malgründe: Papier, Leinwand und Holztafel als Höhenfeld.
//!
//! Das Höhenfeld (0..1, Mittel 0.5) bestimmt zwei Dinge:
//! * das Relief, das bei Streiflicht sichtbar wird (siehe [`Substrate::shade`]),
//! * wie ein Medium haftet: Trockene Medien bleiben auf den Erhebungen
//!   ([`tooth`]), Aquarellpigment sammelt sich in den Tälern.

use crate::buffer::{smoothstep, Plane};
use crate::noise::{fbm, value, worley};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubstrateKind {
    Smooth,
    DrawingPaper,
    WatercolorPaper,
    RoughPaper,
    LaidPaper,
    PastelPaper,
    Canvas,
    FineLinen,
    Panel,
    JapanPaper,
}

impl SubstrateKind {
    pub const ALL: [SubstrateKind; 10] = [
        SubstrateKind::Smooth,
        SubstrateKind::DrawingPaper,
        SubstrateKind::WatercolorPaper,
        SubstrateKind::RoughPaper,
        SubstrateKind::LaidPaper,
        SubstrateKind::PastelPaper,
        SubstrateKind::Canvas,
        SubstrateKind::FineLinen,
        SubstrateKind::Panel,
        SubstrateKind::JapanPaper,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SubstrateKind::Smooth => "smooth",
            SubstrateKind::DrawingPaper => "drawingPaper",
            SubstrateKind::WatercolorPaper => "watercolorPaper",
            SubstrateKind::RoughPaper => "roughPaper",
            SubstrateKind::LaidPaper => "laidPaper",
            SubstrateKind::PastelPaper => "pastelPaper",
            SubstrateKind::Canvas => "canvas",
            SubstrateKind::FineLinen => "fineLinen",
            SubstrateKind::Panel => "panel",
            SubstrateKind::JapanPaper => "japanPaper",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SubstrateKind::Smooth => "Glattes Papier",
            SubstrateKind::DrawingPaper => "Zeichenpapier",
            SubstrateKind::WatercolorPaper => "Aquarellpapier (matt)",
            SubstrateKind::RoughPaper => "Aquarellpapier (grob)",
            SubstrateKind::LaidPaper => "Büttenpapier (gerippt)",
            SubstrateKind::PastelPaper => "Pastellpapier (Wabe)",
            SubstrateKind::Canvas => "Leinwand",
            SubstrateKind::FineLinen => "Feines Leinen",
            SubstrateKind::Panel => "Holztafel (grundiert)",
            SubstrateKind::JapanPaper => "Japanpapier (Fasern)",
        }
    }

    pub fn from_key(key: &str) -> Option<SubstrateKind> {
        let k = key.to_lowercase();
        SubstrateKind::ALL
            .into_iter()
            .find(|s| s.key().to_lowercase() == k || s.label().to_lowercase().starts_with(&k))
    }

    /// Rohe Höhe an einer Stelle in Referenzpixeln.
    fn raw(self, x: f32, y: f32) -> f32 {
        match self {
            SubstrateKind::Smooth => fbm(x * 0.35, y * 0.35, 2, 41),
            SubstrateKind::DrawingPaper => {
                let tooth = fbm(x * 0.95, y * 0.95, 3, 31);
                let fibers = fbm(x * 0.12 + y * 0.05, y * 0.45, 3, 32);
                0.75 * tooth + 0.25 * fibers
            }
            SubstrateKind::WatercolorPaper => {
                let bumps = 1.0 - worley(x / 5.5, y / 5.5, 1.0, 33).min(1.0);
                let large = fbm(x / 18.0, y / 18.0, 3, 34);
                0.35 * bumps * bumps + 0.4 * large + 0.25 * fbm(x * 0.6, y * 0.6, 3, 35)
            }
            SubstrateKind::RoughPaper => {
                let big = 1.0 - worley(x / 11.0, y / 11.0, 1.0, 36).min(1.0);
                let mid = 1.0 - worley(x / 4.5, y / 4.5, 1.0, 37).min(1.0);
                0.5 * big + 0.3 * mid + 0.2 * fbm(x / 25.0, y / 25.0, 3, 38)
            }
            SubstrateKind::LaidPaper => {
                // handgeschöpft: Rippung und Stege ungleichmäßig, nicht als Raster
                let wobble = fbm(x / 40.0, y / 40.0, 2, 39) * 1.6;
                let depth = 0.4 + 0.6 * fbm(x / 70.0, y / 23.0, 2, 48);
                let laid = 0.5 + 0.5 * depth * ((y + wobble) * 2.0 * PI / 2.4).sin();
                let cx = ((x + (fbm(y / 90.0, x / 300.0, 2, 49) - 0.5) * 14.0) / 64.0).fract();
                let chain = (-(cx - 0.5).powi(2) / 0.0008).exp() * value(x / 64.0, y / 50.0, 50);
                let fibers = fbm(x * 0.25, y * 0.7, 3, 40);
                0.38 * laid + 0.1 * chain + 0.52 * fibers
            }
            SubstrateKind::PastelPaper => {
                let cell = 1.0 - worley(x / 3.4, y / 3.4, 0.25, 42).min(1.0);
                0.65 * cell + 0.35 * fbm(x * 0.5, y * 0.5, 3, 43)
            }
            SubstrateKind::Canvas => weave(x, y, 5.0, 44),
            SubstrateKind::FineLinen => weave(x, y, 2.8, 45),
            SubstrateKind::Panel => {
                // grundierte Tafel: kaum Struktur, leichte Pinselspuren der Grundierung
                0.6 * fbm(x * 0.06, y * 0.6, 3, 46) + 0.4 * fbm(x * 0.4, y * 0.4, 2, 47)
            }
            SubstrateKind::JapanPaper => {
                // lange Fasern in zufälligen Richtungen über einer wolkigen Dicke
                let mut fib = 0.0f32;
                for (k, a) in [0.35f32, 1.45, 2.55, 3.0].into_iter().enumerate() {
                    let (sn, cs) = a.sin_cos();
                    let u = x * cs + y * sn;
                    let v = -x * sn + y * cs;
                    let n = value(u / 26.0, v / 1.3, 51 + k as u32);
                    fib = fib.max(smoothstep(0.62, 0.95, 1.0 - (2.0 * n - 1.0).abs()) * 0.9);
                }
                let cloud = fbm(x / 35.0, y / 35.0, 3, 55);
                0.45 * fib + 0.35 * cloud + 0.2 * fbm(x * 0.5, y * 0.5, 2, 56)
            }
        }
    }

    /// Wie stark das Relief bei voller Reliefstärke wirkt.
    fn relief_gain(self) -> f32 {
        match self {
            SubstrateKind::Smooth | SubstrateKind::Panel => 0.35,
            SubstrateKind::DrawingPaper | SubstrateKind::LaidPaper => 0.45,
            SubstrateKind::PastelPaper | SubstrateKind::FineLinen => 0.7,
            SubstrateKind::WatercolorPaper | SubstrateKind::JapanPaper => 0.5,
            SubstrateKind::RoughPaper | SubstrateKind::Canvas => 1.2,
        }
    }
}

/// Leinwandbindung: Kett- und Schussfäden liegen abwechselnd oben.
fn weave(x: f32, y: f32, period: f32, seed: u32) -> f32 {
    // unregelmäßige Fadenstärke
    let x = x + (value(y / 30.0, x / 90.0, seed) - 0.5) * period * 0.25;
    let y = y + (value(x / 90.0, y / 30.0, seed + 1) - 0.5) * period * 0.25;
    let u = x / period;
    let v = y / period;
    let (iu, fu) = (u.floor() as i32, u.fract());
    let (iv, fv) = (v.floor() as i32, v.fract());
    let warp = (PI * fu).sin();
    let weft = (PI * fv).sin();
    let top = if (iu + iv) & 1 == 0 {
        warp * (0.55 + 0.45 * (PI * fv).sin())
    } else {
        weft * (0.55 + 0.45 * (PI * fu).sin())
    };
    let fibers = fbm(x * 0.9, y * 0.9, 2, seed + 2);
    0.8 * top + 0.2 * fibers
}

/// Ein Malgrund in Zielauflösung.
#[derive(Clone, Debug)]
pub struct Substrate {
    pub kind: SubstrateKind,
    /// Farbe des Papiers bzw. der Grundierung
    pub tone: [f32; 3],
    /// Reliefstärke 0..1
    pub relief: f32,
    pub height: Plane,
    scale: f32,
}

impl Substrate {
    pub fn new(
        kind: SubstrateKind,
        tone: [f32; 3],
        relief: f32,
        width: usize,
        height: usize,
    ) -> Self {
        let scale = (width.max(height) as f32 / 1000.0).max(0.05);
        let mut data: Vec<f32> = (0..width * height)
            .into_par_iter()
            .map(|i| kind.raw((i % width) as f32 / scale, (i / width) as f32 / scale))
            .collect();
        // auf Mittel 0.5 und feste Streuung normieren
        let n = data.len().max(1) as f32;
        let mean = data.iter().sum::<f32>() / n;
        let var = data.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
        let sd = var.sqrt().max(1e-4);
        data.par_iter_mut()
            .for_each(|v| *v = (0.5 + (*v - mean) / sd * 0.2).clamp(0.0, 1.0));
        Substrate {
            kind,
            tone,
            relief: relief.clamp(0.0, 1.0),
            height: Plane {
                width,
                height,
                data,
            },
            scale,
        }
    }

    #[inline]
    pub fn h(&self, i: usize) -> f32 {
        self.height.data[i]
    }

    /// Helligkeitsfaktor durch Streiflicht von oben links (1 = neutral).
    /// `thickness` 0..1 dämpft das Relief, z. B. unter deckender Farbe.
    pub fn shade(&self, x: usize, y: usize, thickness: f32) -> f32 {
        if self.relief <= 0.0 {
            return 1.0;
        }
        let (xi, yi) = (x as isize, y as isize);
        let gx = (self.height.get(xi + 1, yi) - self.height.get(xi - 1, yi)) * 0.5 * self.scale;
        let gy = (self.height.get(xi, yi + 1) - self.height.get(xi, yi - 1)) * 0.5 * self.scale;
        let k = self.relief * self.kind.relief_gain() * (1.0 - thickness.clamp(0.0, 1.0));
        (1.0 + k * 0.9 * (gx * 0.7 + gy * 0.7)).clamp(0.6, 1.3)
    }

    /// Papierfarbe mit Relief an einem Pixel.
    pub fn paper(&self, x: usize, y: usize) -> [f32; 3] {
        let s = self.shade(x, y, 0.0);
        self.tone.map(|v| (v * s).clamp(0.0, 1.0))
    }
}

/// Trockene Medien (Grafit, Kohle, Kreide, Buntstift) haften zuerst auf den
/// Erhebungen. `coverage` ist die gewünschte Deckung, `h` die Papierhöhe,
/// `amount` wie stark die Körnung durchschlägt.
#[inline]
pub fn tooth(coverage: f32, h: f32, amount: f32) -> f32 {
    let t = 1.2 - coverage * 1.4;
    let dep = smoothstep(t - 0.18, t + 0.18, h);
    coverage + (dep - coverage) * amount
}

/// Standard-Papiertöne für die Auswahl in der Oberfläche.
pub const TONES: &[(&str, [f32; 3])] = &[
    ("Weiß", [0.97, 0.97, 0.96]),
    ("Naturweiß", [0.96, 0.94, 0.89]),
    ("Elfenbein", [0.94, 0.90, 0.80]),
    ("Sand", [0.84, 0.77, 0.64]),
    ("Grau", [0.70, 0.70, 0.69]),
    ("Blaugrau", [0.58, 0.63, 0.68]),
    ("Rötel", [0.78, 0.62, 0.50]),
    ("Anthrazit", [0.20, 0.21, 0.23]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_normalised() {
        for kind in SubstrateKind::ALL {
            let s = Substrate::new(kind, [1.0; 3], 0.5, 200, 150);
            let mean = s.height.data.iter().sum::<f32>() / s.height.data.len() as f32;
            assert!((mean - 0.5).abs() < 0.05, "{kind:?}: {mean}");
            assert!(s.height.data.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn tooth_keeps_extremes() {
        for h in [0.0, 0.3, 0.7, 1.0] {
            assert!(tooth(0.0, h, 1.0) < 0.01);
            assert!(tooth(1.0, h, 1.0) > 0.99);
        }
    }
}
