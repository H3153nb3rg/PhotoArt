// SPDX-License-Identifier: GPL-3.0-or-later
//! Bleistiftzeichnung: Farbabwedeln des invertierten, weichgezeichneten Bildes
//! (klassische Skizzen-Technik), dazu Schraffur in dunklen Bereichen und
//! Papierkorn.

use crate::blur::gaussian;
use crate::buffer::{smoothstep, Image};
use crate::noise::fbm;

const PAPER: [f32; 3] = [0.975, 0.965, 0.94];

pub fn apply(img: &Image) -> Image {
    let s = img.scale();
    let g = img.luma();
    let inv = g.map(|v| 1.0 - v);
    let b = gaussian(&inv, 7.0 * s);
    let tone = gaussian(&g, 3.0 * s);
    let w = img.width;
    img.map_xy(|x, y, _| {
        let i = y * w + x;
        let gv = g.data[i];
        let dodge = (gv / (1.0 - b.data[i]).max(1e-3)).min(1.0);
        let mut v = dodge.powf(2.4);
        // weiche Tonwerte, damit Flächen nicht weiß bleiben
        let t = tone.data[i];
        v *= 0.55 + 0.45 * t.powf(0.7);
        // Schraffur, stärker in dunklen Bereichen
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let jitter = fbm(nx * 0.05, ny * 0.05, 3, 7) * 6.0;
        let hatch = 0.5 + 0.5 * ((nx + ny) * 1.3 + jitter).sin();
        let dark = 1.0 - t;
        v *= 1.0 - 0.18 * smoothstep(0.25, 0.8, dark) * smoothstep(0.5, 1.0, hatch);
        // zweite Schraffurrichtung nur in sehr dunklen Bereichen
        let hatch2 = 0.5 + 0.5 * ((nx - ny) * 1.3 + jitter).sin();
        v *= 1.0 - 0.18 * smoothstep(0.6, 0.95, dark) * smoothstep(0.5, 1.0, hatch2);
        // Papierkorn
        v *= 0.93 + 0.07 * fbm(nx * 0.8, ny * 0.8, 2, 11);
        let v = v.clamp(0.0, 1.0);
        [v * PAPER[0], v * PAPER[1], v * PAPER[2]]
    })
}
