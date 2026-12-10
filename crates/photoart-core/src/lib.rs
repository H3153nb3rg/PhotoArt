// SPDX-License-Identifier: GPL-3.0-or-later
//! PhotoArt-Kern: Bildpuffer, klassische Kunstfilter (Render-Stufe 1),
//! Stilmischung, Stilstärke und Ein-/Ausgabe.
//!
//! Alle Filter arbeiten auflösungsunabhängig: Radien und Texturen werden in
//! "Referenzpixeln" angegeben (1000 px lange Kante) und mit [`Image::scale`]
//! umgerechnet. So sieht die schnelle Vorschau wie das Endergebnis aus.

pub mod blur;
pub mod buffer;
pub mod filters;
pub mod io;
pub mod noise;
pub mod render;
pub mod style;

pub use buffer::{Image, Plane};
pub use io::{load_image, save_image, ExportFormat};
pub use render::{compose, render, RenderSettings, StyleLayer};
pub use style::StyleId;
