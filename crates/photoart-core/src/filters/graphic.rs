// SPDX-License-Identifier: GPL-3.0-or-later
//! Grafische Techniken: Comic, Holzschnitt, Pop-Art im Rasterdruck.

use super::kuwahara::kuwahara;
use super::lines::{edges, xdog};
use super::painting::{p_direction, P_ANGLE};
use super::Ctx;
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, lerp3, luma, saturate, smoothstep, Image};
use crate::color::PALETTES;
use crate::field::lic;
use crate::noise::fbm;
use crate::params::ParamSpec;
use crate::substrate::tooth;

/// Rasterpunkt: Deckung 0..1 eines um `angle` gedrehten Punktrasters.
fn halftone(x: f32, y: f32, angle: f32, cell: f32, value: f32, s: f32) -> f32 {
    let (sn, cs) = angle.sin_cos();
    let u = (x * cs + y * sn) / cell;
    let v = (-x * sn + y * cs) / cell;
    let du = (u - u.round()) * cell;
    let dv = (v - v.round()) * cell;
    let d = (du * du + dv * dv).sqrt();
    let r = value.clamp(0.0, 1.0).sqrt() * cell * 0.62;
    let edge = 0.5 / s.max(0.05);
    ((r - d) / (2.0 * edge) + 0.5).clamp(0.0, (r / edge).min(1.0))
}

// ---------------- Comic ----------------

pub const COMIC_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "levels",
        "Farbstufen",
        40.0,
        "Wenige oder viele Helligkeitsstufen",
    ),
    ParamSpec::pct("line", "Linienstärke", 50.0, "Breite der Tuschekonturen"),
    ParamSpec::pct("dots", "Rasterpunkte", 35.0, "Schatten als Druckraster"),
    ParamSpec::pct("intensity", "Farbintensität", 60.0, "Kräftige Farben"),
    ParamSpec::choice("palette", "Palette", PALETTES, 0, "Farbstimmung"),
];

pub fn comic(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let pal = ctx.palette();
    let flat = kuwahara(ctx.img, (8.0 * s).round() as usize);
    let flat = gaussian_rgb(&flat, 1.0 * s);
    let tone = gaussian(&flat.luma(), 2.5 * s);
    let line = p.pct("line");
    let lines = edges(
        &gaussian(&ctx.img.luma(), (0.6 + line * 0.8) * s),
        (1.0 + line * 1.2) * s,
        18.0,
    );
    let levels = 2.0 + p.pct("levels") * 6.0;
    let dots = p.pct("dots");
    let intensity = p.pct("intensity");
    let w = ctx.img.width;
    flat.map_xy(|x, y, c| {
        let i = y * w + x;
        let l = luma(c).max(1e-3);
        let t = tone.data[i] * levels;
        let f = t.floor();
        let q = ((f + smoothstep(0.4, 0.6, t - f)) / levels).clamp(0.08, 1.0);
        let base = saturate(pal.apply(c), 1.2 + intensity * 0.6);
        let mut out = base.map(|v| v * (0.35 + 0.65 * q / l.max(0.05)).min(2.5) * 0.88);
        if dots > 0.0 {
            let shade = smoothstep(0.55, 0.15, tone.data[i]) * dots;
            let dot = halftone(x as f32 / s, y as f32 / s, 0.785, 4.0, shade, s);
            out = out.map(|v| v * (1.0 - 0.55 * dot));
        }
        let ink = smoothstep(0.2, 0.5, lines.data[i]);
        let paper = ctx.sub.paper(x, y);
        let out = [0, 1, 2].map(|k| out[k] * paper[k]);
        clamp3(out.map(|v| v * (1.0 - ink)))
    })
}

// ---------------- Holzschnitt ----------------

pub const WOODCUT_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "threshold",
        "Schwärze",
        50.0,
        "Anteil der schwarz druckenden Fläche",
    ),
    ParamSpec::pct(
        "gouge",
        "Schnittspuren",
        60.0,
        "Sichtbare Spuren des Hohleisens",
    ),
    ParamSpec::pct("grain", "Holzmaserung", 40.0, "Maserung im Druck"),
    ParamSpec::choice(
        "colors",
        "Farbe",
        &["Schwarz", "Sepia", "Mit Farbplatte"],
        0,
        "Druckfarben",
    ),
    p_direction(0),
    P_ANGLE,
];

pub fn woodcut(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let l = gaussian(&ctx.img.luma(), 1.2 * s);
    // Schnittrichtung mit etwas Unruhe, damit ruhige Flächen keine
    // gleichmäßigen Spalten bekommen
    let field = ctx
        .field(ctx.direction(), 2.5, 10.0)
        .wobbled(0.45, s, ctx.seed(302));
    let gouge_tex = lic(&field, s, 14.0, 2.2, ctx.seed(300));
    let lines = xdog(
        &gaussian(&ctx.img.luma(), 0.8 * s),
        1.4 * s,
        20.0,
        0.25,
        12.0,
    );
    let thr = 0.25 + p.pct("threshold") * 0.4;
    let gouge = p.pct("gouge");
    let grain = p.pct("grain");
    let colors = p.choice("colors");
    let inkc = if colors == 1 {
        [0.22, 0.13, 0.07]
    } else {
        [0.06, 0.05, 0.05]
    };
    let tint = gaussian_rgb(&kuwahara(ctx.img, (10.0 * s).round() as usize), 3.0 * s);
    let w = ctx.img.width;
    ctx.img.map_xy(|x, y, _| {
        let i = y * w + x;
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // dunkel = ungeschnittenes Holz druckt
        let v = (1.0 - l.data[i]) + (gouge_tex.data[i] - 0.5) * gouge * 0.9;
        let mut ink = smoothstep(1.0 - thr - 0.04, 1.0 - thr + 0.04, v).max(1.0 - lines.data[i]);
        // Maserung und ungleichmäßiger Farbauftrag
        // Maserung: gewellte Jahresringe mit Ästen statt gerader Streifen
        let bend = (fbm(nx / 160.0, ny / 160.0, 3, ctx.seed(303)) - 0.5) * 60.0;
        let knot = (fbm(nx / 45.0, ny / 45.0, 2, ctx.seed(304)) - 0.5) * 14.0;
        let ring =
            ((ny + bend + knot) / 2.6 + fbm(nx / 30.0, ny / 4.0, 2, ctx.seed(301)) * 3.0).sin();
        let fade = smoothstep(0.35, 0.7, fbm(nx / 60.0, ny / 25.0, 2, ctx.seed(305)));
        let wood = smoothstep(0.55, 0.95, ring) * fade;
        ink *= 1.0 - grain * 0.3 * wood;
        let ink = tooth(ink, ctx.sub.h(i), 0.35);
        let mut paper = ctx.sub.paper(x, y);
        if colors == 2 {
            let c = clamp3(saturate(tint.data[i], 1.3));
            paper = lerp3(
                paper,
                [paper[0] * c[0], paper[1] * c[1], paper[2] * c[2]],
                0.75,
            );
        }
        clamp3(lerp3(paper, inkc, ink))
    })
}

// ---------------- Pop-Art ----------------

pub const POPART_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("cell", "Rastergröße", 40.0, "Größe der Druckpunkte"),
    ParamSpec::pct("levels", "Farbstufen", 35.0, "Flächige, wenige Farben"),
    ParamSpec::pct("contour", "Konturen", 60.0, "Schwarze Umrisse"),
    ParamSpec::choice("palette", "Palette", PALETTES, 4, "Farbstimmung"),
];

pub fn popart(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let cell = 2.5 + p.pct("cell") * 6.0;
    let levels = 2.0 + (1.0 - p.pct("levels")) * 4.0;
    let pal = ctx.palette();
    let flat = gaussian_rgb(&kuwahara(ctx.img, (6.0 * s).round() as usize), 1.0 * s);
    let lines = edges(&gaussian(&ctx.img.luma(), 1.0 * s), 1.6 * s, 16.0);
    let cw = p.pct("contour");
    let w = ctx.img.width;
    flat.map_xy(|x, y, c| {
        let i = y * w + x;
        let c = saturate(pal.apply(c), 1.7);
        let c = clamp3(c).map(|v| (v * levels).round() / levels);
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // Druck in Cyan, Magenta, Gelb mit gedrehten Rastern
        let paper = ctx.sub.paper(x, y);
        let cyan = halftone(nx, ny, 0.26, cell, 1.0 - c[0], s);
        let magenta = halftone(nx, ny, 1.31, cell, 1.0 - c[1], s);
        let yellow = halftone(nx, ny, 0.0, cell, 1.0 - c[2], s);
        let out = [
            paper[0] * (1.0 - 0.95 * cyan),
            paper[1] * (1.0 - 0.95 * magenta),
            paper[2] * (1.0 - 0.95 * yellow),
        ];
        let ink = smoothstep(0.25, 0.55, lines.data[i]) * cw;
        lerp3(clamp3(out), [0.05, 0.05, 0.06], ink)
    })
}
