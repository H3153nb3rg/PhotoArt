// SPDX-License-Identifier: GPL-3.0-or-later
//! Aquarell: stark vereinfachte Farbflächen, verlaufene Ränder,
//! Pigmentränder an Farbgrenzen, ungleichmäßige Pigmentdichte, Weißraum
//! in hellen Bereichen und Papierkorn.

use super::kuwahara::kuwahara;
use super::lines::edges;
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, luma, saturate, smoothstep, Image};
use crate::noise::fbm;

const PAPER: [f32; 3] = [0.99, 0.98, 0.955];

pub fn apply(img: &Image) -> Image {
    let s = img.scale();
    let base = kuwahara(img, (8.0 * s).round() as usize);
    let base = kuwahara(&base, (4.0 * s).round() as usize);
    let base = gaussian_rgb(&base, 1.0 * s);
    let bl = base.luma();
    let soft = gaussian(&bl, 5.0 * s);
    let contour = edges(&gaussian(&img.luma(), 0.8 * s), 1.0 * s, 8.0);
    let w = img.width;
    let amp = 3.0 * s;
    img.map_xy(|x, y, _| {
        let i = y * w + x;
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // verlaufene Ränder: Abtastung leicht verschoben
        let dx = (fbm(nx / 25.0, ny / 25.0, 3, 1) - 0.5) * 2.0 * amp;
        let dy = (fbm(nx / 25.0, ny / 25.0, 3, 2) - 0.5) * 2.0 * amp;
        let mut c = base.sample(x as f32 + dx, y as f32 + dy);
        // Lasur: deutlich heller und transparenter, kräftigere Farbe
        c = saturate(c, 1.25);
        c = c.map(|v| 1.0 - (1.0 - v) * 0.72);
        // Weißraum: sehr helle Bereiche bleiben Papier
        let l = luma(c);
        let paper = smoothstep(
            0.78,
            0.92,
            l + (fbm(nx / 15.0, ny / 15.0, 3, 6) - 0.5) * 0.12,
        );
        c = c.map(|v| v + (1.0 - v) * paper);
        // Pigmentdichte schwankt großflächig
        let density = 0.8 + 0.4 * fbm(nx / 18.0, ny / 18.0, 4, 3);
        c = c.map(|v| 1.0 - (1.0 - v) * density);
        // Pigment sammelt sich an Farbgrenzen (dunkler Rand)
        let edge = (bl.data[i] - soft.data[i]).abs();
        let pool = 1.0 - (edge * 3.0).min(0.4);
        // feine Bleistift-Vorzeichnung
        let pencil = 1.0 - 0.3 * contour.data[i];
        // Papierkorn
        let grain = 0.93 + 0.07 * fbm(nx * 0.7, ny * 0.7, 2, 4);
        let k = pool * pencil * grain;
        clamp3([
            c[0] * k * PAPER[0],
            c[1] * k * PAPER[1],
            c[2] * k * PAPER[2],
        ])
    })
}
