// SPDX-License-Identifier: GPL-3.0-or-later
//! Tuschezeichnung: XDoG-Linien und Schwarzflächen auf warmem Papier.

use super::lines::xdog;
use crate::blur::gaussian;
use crate::buffer::{lerp3, Image};
use crate::noise::fbm;

const INK: [f32; 3] = [0.07, 0.07, 0.10];
const PAPER: [f32; 3] = [0.97, 0.955, 0.92];

pub fn apply(img: &Image) -> Image {
    let s = img.scale();
    let l = gaussian(&img.luma(), 0.6 * s);
    let e = xdog(&l, 1.2 * s, 22.0, 0.24, 18.0);
    let w = img.width;
    img.map_xy(|x, y, _| {
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // leicht ungleichmäßiger Tintenauftrag
        let grain = 0.9 + 0.1 * fbm(nx * 0.6, ny * 0.6, 2, 23);
        let v = (e.data[y * w + x] / grain).clamp(0.0, 1.0);
        lerp3(INK, PAPER, v)
    })
}
