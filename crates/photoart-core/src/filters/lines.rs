// SPDX-License-Identifier: GPL-3.0-or-later
//! Linien aus der Differenz zweier Gauß-Filter (XDoG nach Winnemöller).

use crate::blur::gaussian;
use crate::buffer::Plane;

/// Erweiterte Differenz von Gauß-Filtern. Liefert 1 = Papier, 0 = Tinte.
///
/// * `sigma` – Linienbreite in Pixeln
/// * `p` – Schärfung, größere Werte betonen Kanten
/// * `eps` – Schwelle: höher = mehr dunkle Flächen
/// * `phi` – Härte des Übergangs
pub fn xdog(luma: &Plane, sigma: f32, p: f32, eps: f32, phi: f32) -> Plane {
    let g1 = gaussian(luma, sigma);
    let g2 = gaussian(luma, sigma * 1.6);
    let data = g1
        .data
        .iter()
        .zip(g2.data.iter())
        .map(|(a, b)| {
            let d = (1.0 + p) * a - p * b;
            if d >= eps {
                1.0
            } else {
                (1.0 + (phi * (d - eps)).tanh()).clamp(0.0, 1.0)
            }
        })
        .collect();
    Plane {
        width: luma.width,
        height: luma.height,
        data,
    }
}

/// Reine Konturlinien (ohne Flächen): 0 = keine Linie, 1 = volle Linie.
pub fn edges(luma: &Plane, sigma: f32, sensitivity: f32) -> Plane {
    let g1 = gaussian(luma, sigma);
    let g2 = gaussian(luma, sigma * 1.6);
    let data = g1
        .data
        .iter()
        .zip(g2.data.iter())
        .map(|(a, b)| ((b - a) * sensitivity).clamp(0.0, 1.0))
        .collect();
    Plane {
        width: luma.width,
        height: luma.height,
        data,
    }
}

/// Skizzenlinien durch Farbabwedeln (Foto / weichgezeichnetes Negativ).
/// 0 = keine Linie, 1 = volle Linie.
pub fn dodge_lines(luma: &Plane, sigma: f32) -> Plane {
    let inv = luma.map(|v| 1.0 - v);
    let b = gaussian(&inv, sigma);
    let data = luma
        .data
        .iter()
        .zip(b.data.iter())
        .map(|(g, bv)| {
            let dodge = (g / (1.0 - bv).max(1e-3)).min(1.0);
            (1.0 - dodge).powf(0.85).clamp(0.0, 1.0)
        })
        .collect();
    Plane {
        width: luma.width,
        height: luma.height,
        data,
    }
}

/// Parallele, leicht zittrige Federstriche. Koordinaten und Abstand in
/// Referenzpixeln, `s` Pixel je Referenzpixel. `darkness` 0..1 steuert die
/// Strichbreite. Ergebnis: Tintendeckung 0..1.
pub fn hatch_lines(
    x: f32,
    y: f32,
    angle: f32,
    spacing: f32,
    darkness: f32,
    s: f32,
    seed: u32,
) -> f32 {
    use crate::buffer::smoothstep;
    use crate::noise::{fbm, value};
    if darkness <= 0.01 {
        return 0.0;
    }
    let (sn, cs) = angle.sin_cos();
    let wob = (fbm(x / 45.0, y / 45.0, 2, seed) - 0.5) * spacing * 0.9;
    let d = (x * -sn + y * cs + wob) / spacing;
    let line_id = d.floor();
    let dist = (d - line_id - 0.5).abs() * spacing;
    // Strichbreite wächst mit der Dunkelheit, Striche setzen gelegentlich ab
    let along = x * cs + y * sn;
    let gap = value(along / 14.0, line_id * 1.7, seed + 9);
    let half = (darkness * 0.55 * spacing).max(0.18) * (0.75 + 0.5 * gap);
    // lineare Kante mit ca. einem Pixel Breite: Flächenanteil bleibt bei
    // jeder Auflösung gleich, kleine Vorschauen werden nur grauer
    let edge = 0.5 / s.max(0.05);
    let ink = ((half - dist) / (2.0 * edge) + 0.5).clamp(0.0, (half / edge).min(1.0));
    ink * smoothstep(0.08, 0.2, gap + darkness * 0.6)
}
