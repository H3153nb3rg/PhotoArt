// SPDX-License-Identifier: GPL-3.0-or-later
//! PhotoArt-Kern: Bildpuffer, Malgründe, Pinselstrich-Maler, klassische
//! Kunststile (Render-Stufe 1), Stilmischung, Stilstärke und Ein-/Ausgabe.
//!
//! Alle Stile arbeiten auflösungsunabhängig: Radien und Texturen werden in
//! "Referenzpixeln" angegeben (1000 px lange Kante) und mit [`Image::scale`]
//! umgerechnet. So sieht die schnelle Vorschau wie das Endergebnis aus.

pub mod blur;
pub mod buffer;
pub mod color;
pub mod field;
pub mod filters;
pub mod io;
pub mod noise;
pub mod painter;
pub mod params;
pub mod render;
pub mod style;
pub mod substrate;

pub use buffer::{Image, Plane};
pub use io::{decode_image, load_image, save_image, ExportFormat};
pub use params::{ParamSpec, ParamValues};
pub use render::{compose, render, RenderSettings, StyleLayer, SubstrateSettings};
pub use style::{find as find_style, StyleDef, STYLES};
pub use substrate::{Substrate, SubstrateKind, TONES};
