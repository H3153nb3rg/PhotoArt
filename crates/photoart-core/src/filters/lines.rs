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
