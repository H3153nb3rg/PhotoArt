// SPDX-License-Identifier: GPL-3.0-or-later
//! Stile (Render-Stufe 1, ohne KI). Jeder Stil bekommt einen [`Ctx`] mit
//! Foto, Parametern und Malgrund und liefert das Bild mit voller Stärke.

pub mod drawing;
pub mod graphic;
pub mod kuwahara;
pub mod lines;
pub mod movements;
pub mod painting;
pub mod pen;
pub mod watercolor;

use crate::buffer::Image;
use crate::params::Params;
use crate::substrate::Substrate;

/// Eingaben eines Stils.
pub struct Ctx<'a> {
    pub img: &'a Image,
    /// Referenzpixel → Pixel (siehe [`Image::scale`])
    pub s: f32,
    pub p: Params<'a>,
    pub sub: &'a Substrate,
}

impl<'a> Ctx<'a> {
    pub fn new(img: &'a Image, p: Params<'a>, sub: &'a Substrate) -> Self {
        Ctx {
            img,
            s: img.scale(),
            p,
            sub,
        }
    }
}

/// Feste Saat, damit Ergebnisse reproduzierbar sind.
pub(crate) const SEED: u32 = 0x5eed_1234;
