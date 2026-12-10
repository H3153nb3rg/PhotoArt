// SPDX-License-Identifier: GPL-3.0-or-later
//! Aquarell als lasierende Farbschichten auf saugfähigem Papier:
//! vereinfachte Formen, ausgesparte Lichter, nass ineinander verlaufene
//! Farbe, dunkle Pigmentränder, Granulation in den Papiertälern,
//! Wasserblüten und eine feine Bleistift-Vorzeichnung.

use super::kuwahara::kuwahara;
use super::lines::edges;
use super::{Ctx, SEED};
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, luma, saturate, smoothstep, Image, Plane};
use crate::color::{palette, PALETTES};
use crate::noise::fbm;
use crate::params::ParamSpec;

pub const PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "wet",
        "Nass-in-Nass",
        45.0,
        "Wie stark die Farben ineinander verlaufen",
    ),
    ParamSpec::pct(
        "edges",
        "Pigmentränder",
        55.0,
        "Dunkle Ränder, wo Farbe angetrocknet ist",
    ),
    ParamSpec::pct(
        "granulation",
        "Granulation",
        40.0,
        "Pigment setzt sich in den Papiertälern ab",
    ),
    ParamSpec::pct(
        "whites",
        "Ausgesparte Lichter",
        50.0,
        "Helle Stellen bleiben Papier",
    ),
    ParamSpec::pct(
        "detail",
        "Detail",
        45.0,
        "Wie fein die Formen gemalt werden",
    ),
    ParamSpec::pct(
        "sketch",
        "Vorzeichnung",
        30.0,
        "Bleistiftlinien unter der Farbe",
    ),
    ParamSpec::choice("palette", "Palette", PALETTES, 0, "Farbstimmung"),
];

pub fn watercolor(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let wet = p.pct("wet");
    let detail = p.pct("detail");
    let pal = p.choice("palette");
    let src = ctx.img.map_xy(|_, _, c| palette(c, pal));
    let simple = kuwahara(&src, ((3.0 + (1.0 - detail) * 10.0) * s).round() as usize);
    let simple = gaussian_rgb(&simple, (0.5 + wet * 2.5) * s);
    // Farbdichte je Kanal: wie viel Licht das Pigment schluckt
    let tone = ctx.sub.tone;
    let dens = simple.map_xy(|_, _, c| {
        let c = saturate(c, 1.2);
        [0, 1, 2].map(|k| (1.0 - c[k] / tone[k].max(0.05)).clamp(0.0, 1.0))
    });
    // breite erste Lasur und gezielte zweite Lasur für die Tiefen
    let broad = gaussian_rgb(&dens, (4.0 + wet * 6.0) * s);
    let bl = Plane {
        data: simple.data.iter().map(|c| luma(*c)).collect(),
        width: simple.width,
        height: simple.height,
    };
    let soft = gaussian(&bl, 4.0 * s);
    let sketch = edges(&gaussian(&ctx.img.luma(), 0.8 * s), 1.0 * s, 9.0);
    let edge_k = p.pct("edges");
    let gran = p.pct("granulation");
    let whites = p.pct("whites");
    let sk = p.pct("sketch");
    let w = ctx.img.width;
    let amp = (1.0 + wet * 5.0) * s;
    ctx.img.map_xy(|x, y, _| {
        let i = y * w + x;
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // verlaufende Ränder: Abtastung leicht verschoben
        let dx = (fbm(nx / 22.0, ny / 22.0, 3, SEED + 1) - 0.5) * 2.0 * amp;
        let dy = (fbm(nx / 22.0, ny / 22.0, 3, SEED + 2) - 0.5) * 2.0 * amp;
        let d_detail = dens.sample(x as f32 + dx, y as f32 + dy);
        let d_broad = broad.sample(x as f32 + dx * 1.5, y as f32 + dy * 1.5);
        let mut d = [0, 1, 2]
            .map(|k| d_broad[k] * 0.55 + (d_detail[k] - d_broad[k] * 0.55).max(0.0) * 0.95);
        // ungleichmäßiger Farbauftrag
        let flow = 0.78 + 0.44 * fbm(nx / 16.0, ny / 16.0, 4, SEED + 3);
        // Wasserblüten (Blumenkohlränder) bei nasser Malweise
        let bloom_n = fbm(nx / 35.0, ny / 35.0, 4, SEED + 4);
        let bloom = wet
            * 0.35
            * smoothstep(0.03, 0.0, (bloom_n - 0.55).abs())
            * smoothstep(0.1, 0.4, d_broad[0].max(d_broad[2]));
        // Pigment sammelt sich am Rand angetrockneter Flächen
        let edge = ((bl.data[i] - soft.data[i]).abs() * 3.5).min(0.5) * edge_k;
        // Granulation in den Papiertälern
        let h = ctx.sub.h(i);
        let g = 1.0 + gran * (0.5 - h) * 0.8;
        // Lichter aussparen
        let lum = luma(ctx.img.data[i]);
        let reserve = whites
            * smoothstep(
                0.72,
                0.9,
                lum + (fbm(nx / 12.0, ny / 12.0, 3, SEED + 5) - 0.5) * 0.15,
            );
        let k = flow * g * (1.0 + edge + bloom) * (1.0 - reserve);
        d = d.map(|v| (v * k).clamp(0.0, 0.88));
        let paper = ctx.sub.paper(x, y);
        let mut out = [0, 1, 2].map(|c| paper[c] * (1.0 - d[c]));
        let line = sketch.data[i] * sk * 0.45;
        out = out.map(|v| v * (1.0 - line));
        clamp3(out)
    })
}
