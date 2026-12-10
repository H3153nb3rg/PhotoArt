// SPDX-License-Identifier: GPL-3.0-or-later
//! Ölmalerei: zweistufiger Kuwahara für Farbflächen, Pinselrelief durch
//! Beleuchtung eines Höhenfelds und eine leichte Leinwandstruktur.

use super::kuwahara::kuwahara;
use crate::buffer::{clamp3, luma, saturate, Image, Plane};
use crate::noise::fbm;

pub fn apply(img: &Image) -> Image {
    let s = img.scale();
    let k = kuwahara(img, (9.0 * s).round() as usize);
    let k = kuwahara(&k, (4.0 * s).round() as usize);
    let w = img.width;
    // Höhenfeld: Farbhelligkeit plus gerichtete Pinselstruktur
    let height = Plane {
        width: img.width,
        height: img.height,
        data: k
            .data
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (nx, ny) = ((i % w) as f32 / s, (i / w) as f32 / s);
                let angle = fbm(nx / 60.0, ny / 60.0, 2, 5) * std::f32::consts::TAU;
                let (sa, ca) = angle.sin_cos();
                let u = nx * ca + ny * sa;
                let v = -nx * sa + ny * ca;
                let strokes = fbm(u * 0.08, v * 0.9, 3, 9);
                luma(*p) * 0.6 + strokes * 0.4
            })
            .collect(),
    };
    let light = (-0.6f32, -0.8f32);
    k.map_xy(|x, y, p| {
        let (xi, yi) = (x as isize, y as isize);
        let gx = (height.get(xi + 1, yi) - height.get(xi - 1, yi)) * s;
        let gy = (height.get(xi, yi + 1) - height.get(xi, yi - 1)) * s;
        let shade = 1.0 + 0.9 * (gx * light.0 + gy * light.1);
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let canvas = 0.5 + 0.25 * ((nx * 2.1).sin() + (ny * 2.1).sin());
        let tex = 0.96 + 0.04 * canvas;
        let c = saturate(p, 1.2);
        clamp3([c[0] * shade * tex, c[1] * shade * tex, c[2] * shade * tex])
    })
}
