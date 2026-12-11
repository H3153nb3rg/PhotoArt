// SPDX-License-Identifier: GPL-3.0-or-later
//! Farbverhalten: Paletten, Farbtemperatur, Farbton-Drehung.

use crate::buffer::{clamp3, lerp3, luma, saturate, Image};

pub const PALETTES: &[&str] = &[
    "Original",
    "Warm",
    "Kühl",
    "Erdtöne",
    "Leuchtend",
    "Gedämpft",
    "Sepia",
    "Bildfarben (reduziert)",
    "Harmonie: komplementär",
    "Harmonie: analog",
    "Harmonie: Triade",
    "Harmonie: split-komplementär",
];

/// Anzahl der festen Paletten, die ohne Bildanalyse auskommen.
const FIXED: usize = 7;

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

/// RGB (0..1) nach HSV (Farbton in Grad 0..360).
pub fn rgb_to_hsv(p: [f32; 3]) -> [f32; 3] {
    let max = p[0].max(p[1]).max(p[2]);
    let min = p[0].min(p[1]).min(p[2]);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == p[0] {
        60.0 * ((p[1] - p[2]) / d).rem_euclid(6.0)
    } else if max == p[1] {
        60.0 * ((p[2] - p[0]) / d + 2.0)
    } else {
        60.0 * ((p[0] - p[1]) / d + 4.0)
    };
    let s = if max > 1e-6 { d / max } else { 0.0 };
    [h, s, max]
}

pub fn hsv_to_rgb(hsv: [f32; 3]) -> [f32; 3] {
    let [h, s, v] = hsv;
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

/// Kürzester Winkelabstand von `a` nach `b` in Grad (-180..180).
fn hue_delta(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

/// Hauptfarben eines Bildes (k-Means auf einer kleinen Fassung).
pub fn dominant_colors(img: &Image, k: usize) -> Vec<([f32; 3], usize)> {
    let small = img.fit_within(160);
    let mut samples: Vec<[f32; 3]> = small.data.clone();
    if samples.is_empty() {
        return vec![([0.5; 3], 1)];
    }
    samples.sort_by(|a, b| luma(*a).total_cmp(&luma(*b)));
    let k = k.min(samples.len()).max(1);
    let mut centers: Vec<[f32; 3]> = (0..k)
        .map(|i| samples[(i * 2 + 1) * samples.len() / (2 * k)])
        .collect();
    let mut counts = vec![0usize; k];
    for _ in 0..12 {
        let mut sums = vec![[0.0f32; 3]; k];
        counts.iter_mut().for_each(|c| *c = 0);
        for p in &samples {
            let (best, _) = centers
                .iter()
                .enumerate()
                .map(|(i, c)| (i, (0..3).map(|j| (p[j] - c[j]).powi(2)).sum::<f32>()))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            counts[best] += 1;
            for j in 0..3 {
                sums[best][j] += p[j];
            }
        }
        for i in 0..k {
            if counts[i] > 0 {
                centers[i] = sums[i].map(|v| v / counts[i] as f32);
            }
        }
    }
    centers.into_iter().zip(counts).collect()
}

/// Palette mit optionaler Bildanalyse (Bildfarben und Farbharmonien).
#[derive(Clone, Debug)]
pub struct Palette {
    index: usize,
    colors: Vec<[f32; 3]>,
    hues: Vec<f32>,
}

impl Palette {
    pub fn new(index: usize, img: &Image) -> Palette {
        let index = index.min(PALETTES.len() - 1);
        if index < FIXED {
            return Palette {
                index,
                colors: Vec::new(),
                hues: Vec::new(),
            };
        }
        let clusters = dominant_colors(img, 6);
        // Leitfarbe: häufige und gesättigte Farbe
        let key = clusters
            .iter()
            .max_by(|a, b| {
                let wa = a.1 as f32 * (0.05 + rgb_to_hsv(a.0)[1]);
                let wb = b.1 as f32 * (0.05 + rgb_to_hsv(b.0)[1]);
                wa.total_cmp(&wb)
            })
            .map(|c| c.0)
            .unwrap_or([0.8, 0.5, 0.3]);
        let kh = rgb_to_hsv(key);
        let h0 = if kh[1] < 0.08 { 30.0 } else { kh[0] };
        let hues = match index {
            8 => vec![h0, h0 + 180.0],
            9 => vec![h0 - 30.0, h0, h0 + 30.0],
            10 => vec![h0, h0 + 120.0, h0 + 240.0],
            11 => vec![h0, h0 + 150.0, h0 + 210.0],
            _ => Vec::new(),
        };
        Palette {
            index,
            colors: clusters.into_iter().map(|c| c.0).collect(),
            hues,
        }
    }

    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        if self.index < FIXED {
            return palette(p, self.index);
        }
        if self.index == FIXED {
            // auf die nächste Hauptfarbe ziehen, Helligkeit erhalten
            let c = self
                .colors
                .iter()
                .min_by(|a, b| {
                    let da: f32 = (0..3).map(|j| (p[j] - a[j]).powi(2)).sum();
                    let db: f32 = (0..3).map(|j| (p[j] - b[j]).powi(2)).sum();
                    da.total_cmp(&db)
                })
                .copied()
                .unwrap_or(p);
            let k = luma(p) / luma(c).max(0.02);
            return clamp3(lerp3(p, c.map(|v| v * k), 0.7));
        }
        let mut hsv = rgb_to_hsv(p);
        if hsv[1] < 0.06 {
            return p;
        }
        let d = self
            .hues
            .iter()
            .map(|h| hue_delta(hsv[0], *h))
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        hsv[0] += d * 0.85;
        hsv[1] = (hsv[1] * 1.1).min(1.0);
        clamp3(hsv_to_rgb(hsv))
    }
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
        let mut img = Image::new(40, 30, [0.2, 0.5, 0.8]);
        img.data[..600]
            .iter_mut()
            .for_each(|p| *p = [0.9, 0.4, 0.1]);
        for i in 0..PALETTES.len() {
            let pal = Palette::new(i, &img);
            for p in [[0.0; 3], [1.0; 3], [0.9, 0.1, 0.4], [0.3, 0.6, 0.2]] {
                assert!(pal.apply(p).iter().all(|v| (0.0..=1.0).contains(v)), "{i}");
            }
        }
    }

    #[test]
    fn hsv_roundtrip_and_complement() {
        for p in [[0.9, 0.1, 0.4], [0.2, 0.7, 0.3], [0.1, 0.2, 0.9]] {
            let q = hsv_to_rgb(rgb_to_hsv(p));
            for c in 0..3 {
                assert!((p[c] - q[c]).abs() < 1e-4);
            }
        }
        // komplementär: blaue Pixel in einem orangefarbenen Bild bleiben blau-ähnlich
        let img = Image::new(20, 20, [0.9, 0.5, 0.1]);
        let pal = Palette::new(8, &img);
        let h = rgb_to_hsv(pal.apply([0.2, 0.3, 0.9]))[0];
        assert!((h - 210.0).abs() < 25.0, "Farbton {h}");
    }
}
