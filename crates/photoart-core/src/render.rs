// SPDX-License-Identifier: GPL-3.0-or-later
//! Render-Pipeline: Stile berechnen, gewichtet mischen, Farbtreue und
//! Stilstärke anwenden.

use crate::buffer::{clamp3, lerp, luma, Image};
use crate::style::StyleId;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Ein Stil in der Mischung mit seinem Gewicht (beliebige positive Zahl).
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleLayer {
    pub style: StyleId,
    pub weight: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderSettings {
    /// Bis zu drei Stile; Gewichte werden normiert.
    pub layers: Vec<StyleLayer>,
    /// 0 = Original, 1 = voller Stil.
    pub strength: f32,
    /// 0 = Farben des Stils, 1 = Farben des Originals.
    #[serde(default)]
    pub color_fidelity: f32,
}

impl RenderSettings {
    pub const MAX_LAYERS: usize = 3;

    /// Nur Stile mit Gewicht > 0, höchstens drei, ohne Doppelte.
    pub fn active_layers(&self) -> Vec<StyleLayer> {
        let mut out: Vec<StyleLayer> = Vec::new();
        for l in &self.layers {
            if l.weight > 0.0 && !out.iter().any(|o| o.style == l.style) {
                out.push(*l);
            }
        }
        out.truncate(Self::MAX_LAYERS);
        out
    }
}

/// Mischt vorberechnete Stilbilder mit dem Original.
///
/// `styled` enthält je aktivem Stil das Bild mit voller Stärke und das Gewicht.
pub fn compose(original: &Image, styled: &[(&Image, f32)], settings: &RenderSettings) -> Image {
    let total: f32 = styled.iter().map(|(_, w)| w.max(0.0)).sum();
    if styled.is_empty() || total <= 0.0 {
        return original.clone();
    }
    for (img, _) in styled {
        assert_eq!((img.width, img.height), (original.width, original.height));
    }
    let strength = settings.strength.clamp(0.0, 1.0);
    let cf = settings.color_fidelity.clamp(0.0, 1.0);
    let data = original
        .data
        .par_iter()
        .enumerate()
        .map(|(i, &o)| {
            let mut m = [0.0f32; 3];
            for (img, w) in styled {
                let p = img.data[i];
                let w = w.max(0.0) / total;
                m[0] += p[0] * w;
                m[1] += p[1] * w;
                m[2] += p[2] * w;
            }
            if cf > 0.0 {
                // Helligkeit vom Stil, Farbanteil teilweise vom Original
                let lm = luma(m);
                let lo = luma(o);
                m = [0, 1, 2].map(|c| lm + lerp(m[c] - lm, o[c] - lo, cf));
            }
            clamp3([0, 1, 2].map(|c| lerp(o[c], m[c], strength)))
        })
        .collect();
    Image {
        width: original.width,
        height: original.height,
        data,
    }
}

/// Komplettes Rendering (z. B. für Export und Stapelverarbeitung).
pub fn render(original: &Image, settings: &RenderSettings) -> Image {
    let layers = settings.active_layers();
    if settings.strength <= 0.0 || layers.is_empty() {
        return original.clone();
    }
    let outputs: Vec<(Image, f32)> = layers
        .iter()
        .map(|l| (l.style.apply(original), l.weight))
        .collect();
    let refs: Vec<(&Image, f32)> = outputs.iter().map(|(i, w)| (i, *w)).collect();
    compose(original, &refs, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_image(w: usize, h: usize) -> Image {
        let mut img = Image::new(w, h, [0.0; 3]);
        for y in 0..h {
            for x in 0..w {
                let fx = x as f32 / w as f32;
                let fy = y as f32 / h as f32;
                let disk = ((fx - 0.5).powi(2) + (fy - 0.5).powi(2)).sqrt() < 0.25;
                img.data[y * w + x] = if disk {
                    [0.9, 0.3, 0.2]
                } else {
                    [0.2 + 0.5 * fx, 0.6, 0.3 + 0.4 * fy]
                };
            }
        }
        img
    }

    fn settings(style: StyleId, strength: f32) -> RenderSettings {
        RenderSettings {
            layers: vec![StyleLayer { style, weight: 1.0 }],
            strength,
            color_fidelity: 0.0,
        }
    }

    #[test]
    fn every_style_keeps_size_and_range() {
        let img = test_image(120, 80);
        for style in StyleId::ALL {
            let out = style.apply(&img);
            assert_eq!((out.width, out.height), (120, 80), "{style:?}");
            assert!(
                out.data
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                "{style:?} liefert Werte außerhalb 0..1"
            );
            assert_ne!(out, img, "{style:?} verändert das Bild nicht");
        }
    }

    #[test]
    fn zero_strength_is_original() {
        let img = test_image(40, 30);
        assert_eq!(render(&img, &settings(StyleId::Oil, 0.0)), img);
    }

    #[test]
    fn strength_blends_linearly() {
        let img = test_image(40, 30);
        let full = render(&img, &settings(StyleId::Ink, 1.0));
        let half = render(&img, &settings(StyleId::Ink, 0.5));
        for i in 0..img.data.len() {
            for c in 0..3 {
                let expect = (img.data[i][c] + full.data[i][c]) / 2.0;
                assert!((half.data[i][c] - expect).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn mix_weights_are_normalised() {
        let img = test_image(40, 30);
        let a = StyleId::Pencil.apply(&img);
        let b = StyleId::Comic.apply(&img);
        let s = RenderSettings {
            layers: vec![
                StyleLayer {
                    style: StyleId::Pencil,
                    weight: 3.0,
                },
                StyleLayer {
                    style: StyleId::Comic,
                    weight: 1.0,
                },
            ],
            strength: 1.0,
            color_fidelity: 0.0,
        };
        let m = render(&img, &s);
        for i in 0..img.data.len() {
            for c in 0..3 {
                let expect = 0.75 * a.data[i][c] + 0.25 * b.data[i][c];
                assert!((m.data[i][c] - expect).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn active_layers_limits_and_dedups() {
        let s = RenderSettings {
            layers: vec![
                StyleLayer {
                    style: StyleId::Pencil,
                    weight: 1.0,
                },
                StyleLayer {
                    style: StyleId::Pencil,
                    weight: 2.0,
                },
                StyleLayer {
                    style: StyleId::Ink,
                    weight: 0.0,
                },
                StyleLayer {
                    style: StyleId::Oil,
                    weight: 1.0,
                },
                StyleLayer {
                    style: StyleId::Comic,
                    weight: 1.0,
                },
                StyleLayer {
                    style: StyleId::Watercolor,
                    weight: 1.0,
                },
            ],
            strength: 1.0,
            color_fidelity: 0.0,
        };
        let a: Vec<StyleId> = s.active_layers().iter().map(|l| l.style).collect();
        assert_eq!(a, vec![StyleId::Pencil, StyleId::Oil, StyleId::Comic]);
    }

    #[test]
    fn preview_matches_full_resolution_look() {
        // Auflösungsunabhängigkeit: verkleinertes Endergebnis ≈ Vorschau
        let big = test_image(800, 600);
        let small = big.fit_within(400);
        for style in StyleId::ALL {
            let a = style.apply(&big).fit_within(400);
            let b = style.apply(&small);
            let diff: f32 = a
                .data
                .iter()
                .zip(&b.data)
                .map(|(p, q)| (luma(*p) - luma(*q)).abs())
                .sum::<f32>()
                / a.data.len() as f32;
            assert!(diff < 0.08, "{style:?}: mittlere Abweichung {diff}");
        }
    }
}
