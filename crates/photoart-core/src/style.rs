// SPDX-License-Identifier: GPL-3.0-or-later
//! Stilkatalog. Alle Stile sind klassische Verfahren (Render-Stufe 1);
//! KI-Stile kommen später über Stilpakete dazu.

use crate::buffer::Image;
use crate::filters::{
    drawing, graphic, hand_warp, modern, movements, painting, pen, watercolor, Ctx, Variation,
};
use crate::params::{ParamSpec, ParamValues, Params};
use crate::substrate::{Substrate, SubstrateKind, TONES};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleDef {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub params: &'static [ParamSpec],
    /// Standard-Malgrund
    pub substrate: SubstrateKind,
    /// Index in [`TONES`]
    pub tone: usize,
    #[serde(skip)]
    apply: fn(&Ctx) -> Image,
}

impl StyleDef {
    /// Berechnet den Stil mit voller Stärke.
    pub fn apply(
        &self,
        img: &Image,
        values: &ParamValues,
        substrate: &Substrate,
        var: Variation,
    ) -> Image {
        let params = Params::new(self.params, values);
        if var.chaos > 0.0 {
            let warped = hand_warp(img, var.chaos, var.seed.wrapping_mul(31).wrapping_add(7));
            (self.apply)(&Ctx::new(&warped, params, substrate, var))
        } else {
            (self.apply)(&Ctx::new(img, params, substrate, var))
        }
    }

    pub fn tone_color(&self) -> [f32; 3] {
        TONES[self.tone].1
    }

    /// Stil mit Standardwerten und Standard-Malgrund (z. B. für Tests und Vorschaubilder).
    pub fn apply_default(&self, img: &Image) -> Image {
        let sub = Substrate::new(
            self.substrate,
            self.tone_color(),
            0.6,
            img.width,
            img.height,
        );
        self.apply(img, &ParamValues::new(), &sub, Variation::default())
    }
}

#[allow(clippy::too_many_arguments)]
const fn def(
    key: &'static str,
    label: &'static str,
    group: &'static str,
    description: &'static str,
    params: &'static [ParamSpec],
    substrate: SubstrateKind,
    tone: usize,
    apply: fn(&Ctx) -> Image,
) -> StyleDef {
    StyleDef {
        key,
        label,
        group,
        description,
        params,
        substrate,
        tone,
        apply,
    }
}

use SubstrateKind as K;

pub static STYLES: [StyleDef; 22] = [
    def(
        "pencil",
        "Bleistift",
        "Zeichnung",
        "Grafit mit Schraffur entlang der Formen",
        drawing::PENCIL_PARAMS,
        K::DrawingPaper,
        1,
        drawing::pencil,
    ),
    def(
        "charcoal",
        "Kohle",
        "Zeichnung",
        "Tiefe Schwärzen, verwischt, auf Bütten",
        drawing::CHARCOAL_PARAMS,
        K::LaidPaper,
        1,
        drawing::charcoal,
    ),
    def(
        "coloredPencil",
        "Buntstift",
        "Zeichnung",
        "Farbige Striche, lasierend geschichtet",
        drawing::COLORED_PENCIL_PARAMS,
        K::DrawingPaper,
        0,
        drawing::colored_pencil,
    ),
    def(
        "sanguine",
        "Rötel & Kreide",
        "Zeichnung",
        "Rötel mit weißer Kreide auf Tonpapier",
        drawing::SANGUINE_PARAMS,
        K::PastelPaper,
        3,
        drawing::sanguine,
    ),
    def(
        "ink",
        "Tusche",
        "Zeichnung",
        "Feder, Schraffur und Lavierung",
        pen::INK_PARAMS,
        K::Smooth,
        1,
        pen::ink,
    ),
    def(
        "etching",
        "Radierung",
        "Zeichnung",
        "Kreuzschraffur wie im Tiefdruck",
        pen::ETCHING_PARAMS,
        K::LaidPaper,
        2,
        pen::etching,
    ),
    def(
        "watercolor",
        "Aquarell",
        "Malerei",
        "Lasuren, Pigmentränder, Granulation",
        watercolor::PARAMS,
        K::WatercolorPaper,
        1,
        watercolor::watercolor,
    ),
    def(
        "gouache",
        "Gouache",
        "Malerei",
        "Deckend und matt, flächig",
        painting::GOUACHE_PARAMS,
        K::WatercolorPaper,
        0,
        painting::gouache,
    ),
    def(
        "oil",
        "Öl",
        "Malerei",
        "Pastose Pinselstriche auf Leinwand",
        painting::OIL_PARAMS,
        K::Canvas,
        1,
        painting::oil,
    ),
    def(
        "knife",
        "Spachtel",
        "Malerei",
        "Mit dem Malmesser aufgetragen: flach, scharfe Grate",
        painting::KNIFE_PARAMS,
        K::Canvas,
        1,
        painting::knife,
    ),
    def(
        "pastel",
        "Pastell",
        "Malerei",
        "Trockene Kreide auf getöntem Papier",
        painting::PASTEL_PARAMS,
        K::PastelPaper,
        5,
        painting::pastel,
    ),
    def(
        "sumi",
        "Tuschmalerei",
        "Malerei",
        "Pinsel und Tusche auf Japanpapier, viel Leere",
        painting::SUMI_PARAMS,
        K::JapanPaper,
        1,
        painting::sumi,
    ),
    def(
        "impressionism",
        "Impressionismus",
        "Kunstrichtungen",
        "Kurze Tupfer, zerlegte Farben, Licht",
        movements::IMPRESSIONISM_PARAMS,
        K::Canvas,
        1,
        movements::impressionism,
    ),
    def(
        "postimpressionism",
        "Postimpressionismus",
        "Kunstrichtungen",
        "Lange, schwungvolle, pastose Striche",
        movements::POSTIMPRESSIONISM_PARAMS,
        K::Canvas,
        2,
        movements::postimpressionism,
    ),
    def(
        "pointillism",
        "Pointillismus",
        "Kunstrichtungen",
        "Reine Farbpunkte, die im Auge mischen",
        movements::POINTILLISM_PARAMS,
        K::FineLinen,
        0,
        movements::pointillism,
    ),
    def(
        "expressionism",
        "Expressionismus",
        "Kunstrichtungen",
        "Übersteigerte Farben, grobe Striche",
        movements::EXPRESSIONISM_PARAMS,
        K::Canvas,
        1,
        movements::expressionism,
    ),
    def(
        "fauvism",
        "Fauvismus",
        "Kunstrichtungen",
        "Reine, willkürliche Farben, offene Leinwand",
        modern::FAUVISM_PARAMS,
        K::Canvas,
        0,
        modern::fauvism,
    ),
    def(
        "cubism",
        "Kubismus",
        "Kunstrichtungen",
        "Facettierte Flächen, gebrochene Perspektive",
        modern::CUBISM_PARAMS,
        K::Canvas,
        2,
        modern::cubism,
    ),
    def(
        "oldMasters",
        "Alte Meister",
        "Kunstrichtungen",
        "Lasuren, Hell-Dunkel, Firnis, Craquelé",
        movements::OLD_MASTERS_PARAMS,
        K::Panel,
        2,
        movements::old_masters,
    ),
    def(
        "comic",
        "Comic",
        "Grafik",
        "Flächen, Konturen, Rasterpunkte",
        graphic::COMIC_PARAMS,
        K::Smooth,
        0,
        graphic::comic,
    ),
    def(
        "woodcut",
        "Holzschnitt",
        "Grafik",
        "Schwarzdruck mit Schnittspuren",
        graphic::WOODCUT_PARAMS,
        K::JapanPaper,
        1,
        graphic::woodcut,
    ),
    def(
        "popart",
        "Pop-Art",
        "Grafik",
        "Knallige Farben im Rasterdruck",
        graphic::POPART_PARAMS,
        K::Smooth,
        0,
        graphic::popart,
    ),
];

/// Sucht einen Stil über Schlüssel oder Anzeigenamen (ohne Groß-/Kleinschreibung).
pub fn find(key: &str) -> Option<&'static StyleDef> {
    let k = key.to_lowercase();
    STYLES
        .iter()
        .find(|s| s.key.to_lowercase() == k || s.label.to_lowercase() == k)
}
