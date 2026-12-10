// SPDX-License-Identifier: GPL-3.0-or-later
//! Comic: geglättete Flächen, wenige Helligkeitsstufen, kräftige Farben und
//! schwarze Konturen.

use super::kuwahara::kuwahara;
use super::lines::edges;
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, luma, saturate, smoothstep, Image};

pub fn apply(img: &Image) -> Image {
    let s = img.scale();
    let flat = kuwahara(img, (8.0 * s).round() as usize);
    let flat = gaussian_rgb(&flat, 1.0 * s);
    // Helligkeit für die Stufen etwas stärker glätten, damit keine Inseln entstehen
    let tone = gaussian(&flat.luma(), 2.5 * s);
    let lines = edges(&gaussian(&img.luma(), 1.0 * s), 1.5 * s, 18.0);
    let w = img.width;
    let levels = 4.0f32;
    flat.map_xy(|x, y, p| {
        let i = y * w + x;
        let l = luma(p).max(1e-3);
        let t = tone.data[i] * levels;
        let f = t.floor();
        let q = ((f + smoothstep(0.35, 0.65, t - f)) / levels).clamp(0.08, 1.0);
        let c = saturate(p, 1.5).map(|v| v * (0.35 + 0.65 * q / l.max(0.05)).min(2.5) * 0.85);
        let ink = smoothstep(0.2, 0.5, lines.data[i]);
        clamp3(c.map(|v| v * (1.0 - ink)))
    })
}
