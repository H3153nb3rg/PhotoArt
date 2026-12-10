// SPDX-License-Identifier: GPL-3.0-or-later
//! Stile (Render-Stufe 1, ohne KI). Jeder Stil bekommt einen [`Ctx`] mit
//! Foto, Parametern und Malgrund und liefert das Bild mit voller Stärke.

pub mod drawing;
pub mod graphic;
pub mod kuwahara;
pub mod lines;
pub mod modern;
pub mod movements;
pub mod painting;
pub mod pen;
pub mod watercolor;

use crate::buffer::Image;
use crate::color::Palette;
use crate::field::{Direction, Field};
use crate::noise::fbm;
use crate::painter::{paint, Brush, Painting};
use crate::params::Params;
use crate::substrate::Substrate;
use serde::{Deserialize, Serialize};

/// Globale Abweichung vom Ideal: wie eigenwillig die Hand ist (`chaos`
/// 0..1) und welche Variante gezogen wird (`seed`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Variation {
    pub chaos: f32,
    pub seed: u32,
}

impl Variation {
    pub fn new(chaos: f32, seed: u32) -> Self {
        Variation {
            chaos: chaos.clamp(0.0, 1.0),
            seed,
        }
    }
}

/// Eingaben eines Stils.
pub struct Ctx<'a> {
    pub img: &'a Image,
    /// Referenzpixel → Pixel (siehe [`Image::scale`])
    pub s: f32,
    pub p: Params<'a>,
    pub sub: &'a Substrate,
    pub var: Variation,
}

impl<'a> Ctx<'a> {
    pub fn new(img: &'a Image, p: Params<'a>, sub: &'a Substrate, var: Variation) -> Self {
        Ctx {
            img,
            s: img.scale(),
            p,
            sub,
            var,
        }
    }

    /// Saat für einen Arbeitsschritt; hängt von der gewählten Variante ab.
    pub fn seed(&self, step: u32) -> u32 {
        SEED.wrapping_add(step)
            .wrapping_add(self.var.seed.wrapping_mul(0x9e37_79b9))
    }

    /// Palette aus dem Parameter `palette` (falls vorhanden), ggf. aus den Bildfarben.
    pub fn palette(&self) -> Palette {
        let index = if self.p.has("palette") {
            self.p.choice("palette")
        } else {
            0
        };
        Palette::new(index, self.img)
    }

    /// Strichführung aus den Parametern `direction` und `angle`.
    pub fn direction(&self) -> Direction {
        if !self.p.has("direction") {
            return Direction::Form;
        }
        let angle = if self.p.has("angle") {
            self.p.get("angle")
        } else {
            45.0
        };
        Direction::from_choice(self.p.choice("direction"), angle)
    }

    /// Richtungsfeld für Striche und Schraffuren.
    pub fn field(&self, dir: Direction, sigma: f32, rho: f32) -> Field {
        Field::directed(
            self.img,
            dir,
            sigma,
            rho,
            self.var.chaos * 0.6,
            self.seed(900),
        )
    }

    /// Malt mit dem Pinsel, Eigenwilligkeit und Variante werden berücksichtigt.
    pub fn paint(&self, src: &Image, brush: Brush, ground: [f32; 3], step: u32) -> Painting {
        let mut b = brush;
        b.chaos = (b.chaos + self.var.chaos).min(1.0);
        paint(src, &b, ground, self.seed(step))
    }
}

/// Verzieht das Bild großräumig, als wäre es frei Hand übertragen.
/// `amount` 0..1, die Verschiebung beträgt höchstens etwa 7 Referenzpixel.
pub fn hand_warp(img: &Image, amount: f32, seed: u32) -> Image {
    if amount <= 0.0 {
        return img.clone();
    }
    let s = img.scale();
    let amp = amount * 7.0 * s;
    img.map_xy(|x, y, _| {
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let dx = (fbm(nx / 90.0, ny / 90.0, 3, seed) - 0.5) * 2.0 * amp;
        let dy = (fbm(nx / 90.0, ny / 90.0, 3, seed + 1) - 0.5) * 2.0 * amp;
        img.sample(x as f32 + dx, y as f32 + dy)
    })
}

/// Feste Saat, damit Ergebnisse reproduzierbar sind.
pub(crate) const SEED: u32 = 0x5eed_1234;
