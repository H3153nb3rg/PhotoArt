// SPDX-License-Identifier: GPL-3.0-or-later
//! Malerei mit Pinselstrichen: Öl (pastos), Gouache (deckend, matt),
//! Pastellkreide (trocken auf getöntem Papier).

use super::{Ctx, SEED};
use crate::blur::gaussian_rgb;
use crate::buffer::{clamp3, lerp, lerp3, saturate, Image};
use crate::color::{palette, PALETTES};
use crate::painter::{paint, Brush};
use crate::params::ParamSpec;
use crate::substrate::tooth;

/// Endbild aus Malschicht, Farbrelief und Malgrund.
pub(crate) fn finish(
    ctx: &Ctx,
    painting: &crate::painter::Painting,
    impasto: f32,
    ground_show: f32,
) -> Image {
    let w = ctx.img.width;
    painting.color.map_xy(|x, y, c| {
        let i = y * w + x;
        let cover = painting.cover.data[i];
        let thick = (painting.height.data[i] * 1.5 + 0.25).min(1.0) * cover;
        let sub = ctx.sub.shade(x, y, thick * (1.0 - ground_show));
        let relief = painting.shade(x, y, ctx.s, impasto);
        clamp3(c.map(|v| v * sub * relief))
    })
}

// ---------------- Öl ----------------

pub const OIL_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("brush", "Pinselgröße", 50.0, "Breite der Pinselstriche"),
    ParamSpec::pct(
        "impasto",
        "Pastosität",
        60.0,
        "Wie dick die Farbe aufgetragen ist",
    ),
    ParamSpec::pct(
        "length",
        "Strichlänge",
        50.0,
        "Kurze Tupfer oder lange Züge",
    ),
    ParamSpec::pct("detail", "Detail", 55.0, "Feinere Pinsel für Details"),
    ParamSpec::pct(
        "bristles",
        "Borstenspuren",
        60.0,
        "Sichtbare Rillen der Borsten",
    ),
    ParamSpec::choice("palette", "Palette", PALETTES, 0, "Farbstimmung"),
];

pub fn oil(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("brush") * 1.5;
    let detail = p.pct("detail");
    let impasto = p.pct("impasto");
    let pal = p.choice("palette");
    let src = ctx
        .img
        .map_xy(|_, _, c| clamp3(saturate(palette(c, pal), 1.12)));
    let mut radii = vec![12.0 * size, 6.0 * size, 3.0 * size];
    if detail > 0.4 {
        radii.push(1.6 * size);
    }
    let brush = Brush {
        radii,
        min_len: 2,
        max_len: 3 + (p.pct("length") * 14.0) as usize,
        curvature: 0.75,
        threshold: 0.11 - detail * 0.08,
        opacity: 0.97,
        bristles: p.pct("bristles"),
        jitter_value: 0.05,
        jitter_hue: 0.04,
        jitter_sat: 0.08,
        impasto,
        dry: 0.35,
        ..Brush::default()
    };
    let painting = paint(&src, &brush, ctx.sub.tone, SEED + 100);
    finish(ctx, &painting, impasto, 0.0)
}

// ---------------- Gouache ----------------

pub const GOUACHE_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("brush", "Pinselgröße", 45.0, "Breite der Pinselstriche"),
    ParamSpec::pct(
        "flat",
        "Flächigkeit",
        55.0,
        "Farben zu wenigen Tonstufen zusammenfassen",
    ),
    ParamSpec::pct("detail", "Detail", 50.0, "Feinere Pinsel für Details"),
    ParamSpec::pct("dry", "Trockener Pinsel", 30.0, "Aufgerissene Strichenden"),
    ParamSpec::choice("palette", "Palette", PALETTES, 0, "Farbstimmung"),
];

pub fn gouache(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("brush") * 1.5;
    let detail = p.pct("detail");
    let flat = p.pct("flat");
    let pal = p.choice("palette");
    let levels = 9.0 - flat * 6.0;
    let src = gaussian_rgb(ctx.img, 0.8 * ctx.s).map_xy(|_, _, c| {
        let c = saturate(palette(c, pal), 1.08);
        // Tonstufen weich zusammenfassen
        c.map(|v| lerp(v, (v * levels).round() / levels, flat * 0.8))
    });
    let brush = Brush {
        radii: vec![10.0 * size, 5.0 * size, 2.5 * size],
        min_len: 1,
        max_len: 6,
        curvature: 0.5,
        threshold: 0.1 - detail * 0.06,
        opacity: 1.0,
        bristles: 0.2,
        jitter_value: 0.03,
        jitter_hue: 0.02,
        jitter_sat: 0.04,
        impasto: 0.12,
        dry: p.pct("dry"),
        blur: 0.6,
        ..Brush::default()
    };
    let painting = paint(&src, &brush, ctx.sub.tone, SEED + 110);
    // matte Farbe: leichte Aufhellung der Tiefen
    let img = finish(ctx, &painting, 0.12, 0.2);
    img.map_xy(|_, _, c| c.map(|v| 0.03 + v * 0.96))
}

// ---------------- Pastell ----------------

pub const PASTEL_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("width", "Strichbreite", 45.0, "Breite der Kreidestriche"),
    ParamSpec::pct(
        "blend",
        "Verwischen",
        20.0,
        "Mit dem Finger verriebene Übergänge",
    ),
    ParamSpec::pct(
        "pressure",
        "Druck",
        55.0,
        "Wie deckend die Kreide aufgetragen wird",
    ),
    ParamSpec::pct(
        "grain",
        "Papierkörnung",
        75.0,
        "Das getönte Papier blitzt durch",
    ),
    ParamSpec::choice("palette", "Palette", PALETTES, 0, "Farbstimmung"),
];

pub fn pastel(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("width") * 1.5;
    let blend = p.pct("blend");
    let pal = p.choice("palette");
    // Pastell: hell und pudrig
    let src = ctx.img.map_xy(|_, _, c| {
        let c = saturate(palette(c, pal), 1.15);
        c.map(|v| 0.06 + v * 0.94)
    });
    let brush = Brush {
        radii: vec![7.0 * size, 3.5 * size, 1.8 * size],
        min_len: 2,
        max_len: 7,
        curvature: 0.35,
        angle_jitter: 0.5,
        threshold: 0.06,
        opacity: 0.9,
        bristles: 0.85,
        jitter_value: 0.07,
        jitter_hue: 0.1,
        jitter_sat: 0.15,
        impasto: 0.0,
        dry: 0.6,
        blur: 0.7,
        ..Brush::default()
    };
    let painting = paint(&src, &brush, ctx.sub.tone, SEED + 120);
    let color = if blend > 0.0 {
        let b = gaussian_rgb(&painting.color, (1.0 + blend * 4.0) * ctx.s);
        Image {
            data: painting
                .color
                .data
                .iter()
                .zip(&b.data)
                .map(|(a, b)| lerp3(*a, *b, blend * 0.8))
                .collect(),
            ..b
        }
    } else {
        painting.color.clone()
    };
    let pressure = p.pct("pressure");
    let grain = (p.pct("grain") * 1.2 * (1.0 - blend * 0.5)).min(1.0);
    let w = ctx.img.width;
    color.map_xy(|x, y, c| {
        let i = y * w + x;
        let cover = painting.cover.data[i] * (0.4 + 0.45 * pressure);
        let d = tooth(cover, ctx.sub.h(i), grain);
        clamp3(lerp3(ctx.sub.paper(x, y), c, d))
    })
}
