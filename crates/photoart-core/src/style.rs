// SPDX-License-Identifier: GPL-3.0-or-later
//! Stilkatalog. Im Prototyp sind alle Stile klassische Filter (Stufe 1);
//! später kommen KI-Stile (ONNX, Diffusion) über Stilpakete dazu.

use crate::buffer::Image;
use crate::filters;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StyleId {
    Pencil,
    Ink,
    Watercolor,
    Oil,
    Comic,
}

impl StyleId {
    pub const ALL: [StyleId; 5] = [
        StyleId::Pencil,
        StyleId::Ink,
        StyleId::Watercolor,
        StyleId::Oil,
        StyleId::Comic,
    ];

    /// Maschinenlesbarer Schlüssel, z. B. für die Kommandozeile.
    pub fn key(self) -> &'static str {
        match self {
            StyleId::Pencil => "pencil",
            StyleId::Ink => "ink",
            StyleId::Watercolor => "watercolor",
            StyleId::Oil => "oil",
            StyleId::Comic => "comic",
        }
    }

    /// Anzeigename (Deutsch).
    pub fn label(self) -> &'static str {
        match self {
            StyleId::Pencil => "Bleistift",
            StyleId::Ink => "Tusche",
            StyleId::Watercolor => "Aquarell",
            StyleId::Oil => "Öl",
            StyleId::Comic => "Comic",
        }
    }

    /// Gruppe in der Stilbibliothek.
    pub fn group(self) -> &'static str {
        match self {
            StyleId::Pencil | StyleId::Ink => "Zeichnung",
            StyleId::Watercolor | StyleId::Oil => "Malerei",
            StyleId::Comic => "Grafik",
        }
    }

    pub fn from_key(key: &str) -> Option<StyleId> {
        let k = key.to_lowercase();
        StyleId::ALL
            .into_iter()
            .find(|s| s.key() == k || s.label().to_lowercase() == k)
    }

    /// Berechnet den Stil mit voller Stärke.
    pub fn apply(self, img: &Image) -> Image {
        match self {
            StyleId::Pencil => filters::pencil::apply(img),
            StyleId::Ink => filters::ink::apply(img),
            StyleId::Watercolor => filters::watercolor::apply(img),
            StyleId::Oil => filters::oil::apply(img),
            StyleId::Comic => filters::comic::apply(img),
        }
    }
}
