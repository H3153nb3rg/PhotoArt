// SPDX-License-Identifier: GPL-3.0-or-later
//! Render-Pipeline: Malgrund wählen, Stile berechnen, gewichtet mischen,
//! Farbtreue und Stilstärke anwenden.

use crate::buffer::{clamp3, lerp, luma, Image};
use crate::filters::Variation;
use crate::params::ParamValues;
use crate::style::{find, StyleDef};
use crate::substrate::{Substrate, SubstrateKind};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Ein Stil in der Mischung mit Gewicht und eigenen Parametern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleLayer {
    pub style: String,
    pub weight: f32,
    #[serde(default)]
    pub params: ParamValues,
}

impl StyleLayer {
    pub fn new(style: &str, weight: f32) -> Self {
        StyleLayer {
            style: style.into(),
            weight,
            params: ParamValues::new(),
        }
    }
}

fn default_relief() -> f32 {
    0.6
}

/// Malgrund. Fehlende Angaben kommen vom ersten Stil der Mischung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubstrateSettings {
    #[serde(default)]
    pub kind: Option<SubstrateKind>,
    #[serde(default)]
    pub tone: Option<[f32; 3]>,
    #[serde(default = "default_relief")]
    pub relief: f32,
}

impl Default for SubstrateSettings {
    fn default() -> Self {
        SubstrateSettings {
            kind: None,
            tone: None,
            relief: default_relief(),
        }
    }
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
    #[serde(default)]
    pub substrate: SubstrateSettings,
    /// Eigenwilligkeit 0..1: unregelmäßigere Hand, verzogene Formen, freiere Striche.
    #[serde(default)]
    pub chaos: f32,
    /// Variante: andere Zufallsfolge bei sonst gleichen Einstellungen.
    #[serde(default)]
    pub seed: u32,
}

impl RenderSettings {
    pub const MAX_LAYERS: usize = 3;

    pub fn single(style: &str) -> Self {
        RenderSettings {
            layers: vec![StyleLayer::new(style, 1.0)],
            strength: 1.0,
            color_fidelity: 0.0,
            substrate: SubstrateSettings::default(),
            chaos: 0.0,
            seed: 0,
        }
    }

    pub fn variation(&self) -> Variation {
        Variation::new(self.chaos, self.seed)
    }

    /// Bekannte Stile mit Gewicht > 0, höchstens drei, ohne Doppelte.
    pub fn active_layers(&self) -> Vec<(&'static StyleDef, &StyleLayer)> {
        let mut out: Vec<(&'static StyleDef, &StyleLayer)> = Vec::new();
        for l in &self.layers {
            if let Some(def) = find(&l.style) {
                if l.weight > 0.0 && !out.iter().any(|(d, _)| d.key == def.key) {
                    out.push((def, l));
                }
            }
        }
        out.truncate(Self::MAX_LAYERS);
        out
    }

    /// Art, Farbe und Reliefstärke des Malgrunds.
    pub fn resolve_substrate(&self) -> (SubstrateKind, [f32; 3], f32) {
        let first = self.active_layers().first().map(|(d, _)| *d);
        let kind = self
            .substrate
            .kind
            .or(first.map(|d| d.substrate))
            .unwrap_or(SubstrateKind::DrawingPaper);
        let tone = self
            .substrate
            .tone
            .or(first.map(|d| d.tone_color()))
            .unwrap_or([0.96, 0.94, 0.89]);
        (kind, tone, self.substrate.relief.clamp(0.0, 1.0))
    }

    pub fn make_substrate(&self, width: usize, height: usize) -> Substrate {
        let (kind, tone, relief) = self.resolve_substrate();
        Substrate::new(kind, tone, relief, width, height)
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
    let sub = settings.make_substrate(original.width, original.height);
    let outputs: Vec<(Image, f32)> = layers
        .iter()
        .map(|(def, l)| {
            (
                def.apply(original, &l.params, &sub, settings.variation()),
                l.weight,
            )
        })
        .collect();
    let refs: Vec<(&Image, f32)> = outputs.iter().map(|(i, w)| (i, *w)).collect();
    compose(original, &refs, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blur::gaussian;
    use crate::style::STYLES;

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

    #[test]
    fn every_style_keeps_size_and_range() {
        let img = test_image(120, 80);
        for def in STYLES.iter() {
            let out = def.apply_default(&img);
            assert_eq!((out.width, out.height), (120, 80), "{}", def.key);
            assert!(
                out.data
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                "{} liefert Werte außerhalb 0..1",
                def.key
            );
            assert_ne!(out, img, "{} verändert das Bild nicht", def.key);
        }
    }

    #[test]
    fn variation_is_reproducible_and_changes_strokes() {
        let img = test_image(120, 80);
        let mut st = RenderSettings::single("expressionism");
        let a = render(&img, &st);
        assert_eq!(a, render(&img, &st), "gleiche Einstellungen, gleiches Bild");
        st.seed = 5;
        let b = render(&img, &st);
        assert_ne!(a, b, "andere Variante, andere Striche");
        st.chaos = 0.8;
        let c = render(&img, &st);
        assert_ne!(b, c, "Eigenwilligkeit wirkt");
        assert!(c.data.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn every_param_extreme_is_valid() {
        use crate::params::ParamKind;
        let img = test_image(80, 60);
        for def in STYLES.iter() {
            for spec in def.params {
                let (lo, hi) = match spec.kind {
                    ParamKind::Range { min, max, .. } => (min, max),
                    ParamKind::Choice { options } => (0.0, (options.len() - 1) as f32),
                };
                for v in [lo, hi] {
                    let mut values = ParamValues::new();
                    values.insert(spec.key.to_string(), v);
                    let sub = Substrate::new(def.substrate, def.tone_color(), 1.0, 80, 60);
                    let out = def.apply(&img, &values, &sub, Variation::default());
                    assert!(
                        out.data
                            .iter()
                            .flatten()
                            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                        "{} mit {}={v}",
                        def.key,
                        spec.key
                    );
                }
            }
        }
    }

    #[test]
    fn zero_strength_is_original() {
        let img = test_image(40, 30);
        let mut s = RenderSettings::single("oil");
        s.strength = 0.0;
        assert_eq!(render(&img, &s), img);
    }

    #[test]
    fn strength_blends_linearly() {
        let img = test_image(40, 30);
        let full = render(&img, &RenderSettings::single("ink"));
        let mut s = RenderSettings::single("ink");
        s.strength = 0.5;
        let half = render(&img, &s);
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
        let mut s = RenderSettings::single("pencil");
        s.layers = vec![
            StyleLayer::new("pencil", 3.0),
            StyleLayer::new("comic", 1.0),
        ];
        let sub = s.make_substrate(40, 30);
        let a =
            find("pencil")
                .unwrap()
                .apply(&img, &ParamValues::new(), &sub, Variation::default());
        let b = find("comic")
            .unwrap()
            .apply(&img, &ParamValues::new(), &sub, Variation::default());
        let m = render(&img, &s);
        for i in 0..img.data.len() {
            for c in 0..3 {
                let expect = 0.75 * a.data[i][c] + 0.25 * b.data[i][c];
                assert!((m.data[i][c] - expect).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn active_layers_limits_dedups_and_skips_unknown() {
        let mut s = RenderSettings::single("pencil");
        s.layers = vec![
            StyleLayer::new("pencil", 1.0),
            StyleLayer::new("Bleistift", 2.0),
            StyleLayer::new("gibtsnicht", 1.0),
            StyleLayer::new("ink", 0.0),
            StyleLayer::new("oil", 1.0),
            StyleLayer::new("comic", 1.0),
            StyleLayer::new("watercolor", 1.0),
        ];
        let a: Vec<&str> = s.active_layers().iter().map(|(d, _)| d.key).collect();
        assert_eq!(a, vec!["pencil", "oil", "comic"]);
    }

    #[test]
    fn substrate_defaults_follow_first_style() {
        let s = RenderSettings::single("oil");
        assert_eq!(s.resolve_substrate().0, SubstrateKind::Canvas);
        let mut s2 = s.clone();
        s2.substrate.kind = Some(SubstrateKind::LaidPaper);
        assert_eq!(s2.resolve_substrate().0, SubstrateKind::LaidPaper);
    }

    #[test]
    fn preview_matches_full_resolution_look() {
        // Auflösungsunabhängigkeit: verkleinertes Endergebnis ≈ Vorschau
        // (verglichen nach leichter Weichzeichnung, Strichlagen dürfen abweichen)
        let big = test_image(800, 600);
        let small = big.fit_within(400);
        for def in STYLES.iter() {
            let a = def.apply_default(&big).fit_within(400);
            let b = def.apply_default(&small);
            let la = gaussian(&a.luma(), 3.0);
            let lb = gaussian(&b.luma(), 3.0);
            let diff: f32 = la
                .data
                .iter()
                .zip(&lb.data)
                .map(|(p, q)| (p - q).abs())
                .sum::<f32>()
                / la.data.len() as f32;
            assert!(diff < 0.08, "{}: mittlere Abweichung {diff}", def.key);
        }
    }
}
