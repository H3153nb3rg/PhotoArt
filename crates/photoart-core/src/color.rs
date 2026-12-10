// SPDX-License-Identifier: GPL-3.0-or-later
//! Farbverhalten: Paletten, Farbtemperatur, Farbton-Drehung.

use crate::buffer::{clamp3, lerp3, luma, saturate};

pub const PALETTES: &[&str] = &[
    "Original",
    "Warm",
    "Kühl",
    "Erdtöne",
    "Leuchtend",
    "Gedämpft",
    "Sepia",
];

/// Dreht den Farbton um `angle` (Bogenmaß) um die Grauachse.
pub fn hue_rotate(p: [f32; 3], angle: f32) -> [f32; 3] {
    let (s, c) = angle.sin_cos();
    let k = (1.0 - c) / 3.0;
    let r = 1.0f32 / 3.0f32.sqrt() * s;
    let m = [
        [c + k, k - r, k + r],
        [k + r, c + k, k - r],
        [k - r, k + r, c + k],
    ];
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
    ]
}

/// Kontrast um Mittelgrau (1.0 = unverändert).
pub fn contrast(p: [f32; 3], amount: f32) -> [f32; 3] {
    p.map(|v| 0.5 + (v - 0.5) * amount)
}

/// Farbtemperatur: positiv = wärmer, negativ = kühler.
pub fn temperature(p: [f32; 3], t: f32) -> [f32; 3] {
    [
        p[0] * (1.0 + 0.12 * t),
        p[1] * (1.0 + 0.02 * t),
        p[2] * (1.0 - 0.14 * t),
    ]
}

/// Wendet eine Palette aus [`PALETTES`] an.
pub fn palette(p: [f32; 3], index: usize) -> [f32; 3] {
    let out = match index {
        1 => temperature(saturate(p, 1.05), 1.0),
        2 => temperature(p, -1.0),
        3 => {
            // Erdpigmente: Umbra in Schatten, Siena in Mitteltönen, Ocker im Licht
            let l = luma(p);
            let umber = [0.24, 0.17, 0.11];
            let sienna = [0.62, 0.36, 0.19];
            let ochre = [0.86, 0.72, 0.45];
            let white = [0.95, 0.92, 0.84];
            let earth = if l < 0.35 {
                lerp3(umber, sienna, l / 0.35)
            } else if l < 0.7 {
                lerp3(sienna, ochre, (l - 0.35) / 0.35)
            } else {
                lerp3(ochre, white, (l - 0.7) / 0.3)
            };
            let tinted = earth.map(|v| v * l / luma(earth).max(1e-3));
            lerp3(tinted, saturate(p, 0.5), 0.3)
        }
        4 => contrast(saturate(p, 1.45), 1.08),
        5 => {
            let m = saturate(p, 0.55);
            m.map(|v| 0.08 + v * 0.86)
        }
        6 => {
            let l = luma(p);
            [l * 1.07 + 0.03, l * 0.9 + 0.02, l * 0.68]
        }
        _ => p,
    };
    clamp3(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_rotate_keeps_gray_and_full_turn() {
        let g = hue_rotate([0.4; 3], 1.0);
        assert!(g.iter().all(|v| (v - 0.4).abs() < 1e-5));
        let p = [0.8, 0.3, 0.1];
        let q = hue_rotate(p, std::f32::consts::TAU);
        for c in 0..3 {
            assert!((p[c] - q[c]).abs() < 1e-4);
        }
    }

    #[test]
    fn palettes_stay_in_range() {
        for i in 0..PALETTES.len() {
            for p in [[0.0; 3], [1.0; 3], [0.9, 0.1, 0.4]] {
                assert!(palette(p, i).iter().all(|v| (0.0..=1.0).contains(v)));
            }
        }
    }
}
