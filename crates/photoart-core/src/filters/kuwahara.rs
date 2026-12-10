// SPDX-License-Identifier: GPL-3.0-or-later
//! Geglätteter Kuwahara-Filter: Kanten erhaltende Weichzeichnung, die Flächen
//! wie Pinselstriche zusammenfasst. Die vier Quadranten werden nach ihrer
//! Helligkeitsvarianz gewichtet (statt hart ausgewählt), das vermeidet Blöcke.
//! Läuft dank Gauß-Näherung unabhängig vom Radius in konstanter Zeit je Pixel.

use crate::blur::gaussian;
use crate::buffer::{Image, Plane};

pub fn kuwahara(img: &Image, radius: usize) -> Image {
    let h = (radius / 2).max(1);
    let l = img.luma();
    let l2 = l.map(|v| v * v);
    // Gauß-gewichtete Fenster statt Box-Fenster: keine sichtbaren Quadrate
    let sigma = h as f32 * 0.8;
    let ml = gaussian(&l, sigma);
    let ml2 = gaussian(&l2, sigma);
    let mr = gaussian(&img.channel(0), sigma);
    let mg = gaussian(&img.channel(1), sigma);
    let mb = gaussian(&img.channel(2), sigma);
    let hi = h as isize;
    let offsets = [(-hi, -hi), (hi, -hi), (-hi, hi), (hi, hi)];
    let get = |p: &Plane, x: isize, y: isize| p.get(x, y);
    img.map_xy(|x, y, _| {
        let (x, y) = (x as isize, y as isize);
        let mut acc = [0.0f32; 3];
        let mut wsum = 0.0f32;
        for (ox, oy) in offsets {
            let (qx, qy) = (x + ox, y + oy);
            let m = get(&ml, qx, qy);
            let var = (get(&ml2, qx, qy) - m * m).max(0.0) + 1e-5;
            let w = 1.0 / (var * var);
            acc[0] += w * get(&mr, qx, qy);
            acc[1] += w * get(&mg, qx, qy);
            acc[2] += w * get(&mb, qx, qy);
            wsum += w;
        }
        [acc[0] / wsum, acc[1] / wsum, acc[2] / wsum]
    })
}
