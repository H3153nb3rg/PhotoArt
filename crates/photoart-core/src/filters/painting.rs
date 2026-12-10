// SPDX-License-Identifier: GPL-3.0-or-later
//! Malerei mit Pinselstrichen: Öl (pastos), Spachtel (Malmesser), Gouache
//! (deckend, matt), Pastellkreide (trocken auf getöntem Papier) und
//! Tuschmalerei (Sumi-e). Dazu die gemeinsamen Regler für Pinselführung,
//! Farbmischung, Farbstruktur und Glanz.

use super::lines::edges;
use super::Ctx;
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, lerp, lerp3, luma, saturate, smoothstep, Image, Plane};
use crate::color::PALETTES;
use crate::field::DIRECTIONS;
use crate::noise::fbm;
use crate::painter::{Brush, Painting, Shape};
use crate::params::ParamSpec;
use crate::substrate::tooth;

// ---------------- gemeinsame Regler ----------------

pub(crate) const fn p_direction(default: usize) -> ParamSpec {
    ParamSpec::choice(
        "direction",
        "Pinselführung",
        DIRECTIONS,
        default,
        "Richtung der Pinselstriche",
    )
}

pub(crate) const P_ANGLE: ParamSpec = ParamSpec::angle(
    "angle",
    "Winkel",
    45.0,
    "Strichwinkel in Grad für \"Fester Winkel\" und \"Form + Winkel\"",
);

pub(crate) const fn p_mix(default: f32) -> ParamSpec {
    ParamSpec::pct(
        "mix",
        "Farbmischung",
        default,
        "Nass in nass: der Pinsel nimmt Farbe auf und verstreicht sie",
    )
}

pub(crate) const fn p_texture(default: f32) -> ParamSpec {
    ParamSpec::pct(
        "texture",
        "Farbstruktur",
        default,
        "Ungemischte Farbschlieren und zweifarbig geladener Pinsel",
    )
}

pub(crate) const fn p_gloss(default: f32) -> ParamSpec {
    ParamSpec::pct(
        "gloss",
        "Glanz",
        default,
        "Glanzlichter auf den Graten der pastosen Farbe",
    )
}

pub(crate) const fn p_palette(default: usize) -> ParamSpec {
    ParamSpec::choice(
        "palette",
        "Palette",
        PALETTES,
        default,
        "Farbstimmung, auch als Farbharmonie aus den Bildfarben",
    )
}

/// Übernimmt Pinselführung, Farbmischung und Farbstruktur aus den Reglern.
pub(crate) fn brush_controls(ctx: &Ctx, mut b: Brush) -> Brush {
    let p = &ctx.p;
    b.direction = ctx.direction();
    if p.has("mix") {
        b.mix = p.pct("mix");
    }
    if p.has("texture") {
        let t = p.pct("texture");
        b.streaks = t;
        b.load = 0.2 + 0.6 * t;
    }
    b
}

fn gloss_of(ctx: &Ctx) -> f32 {
    if ctx.p.has("gloss") {
        ctx.p.pct("gloss")
    } else {
        0.0
    }
}

/// Endbild aus Malschicht, Farbrelief, Glanz und Malgrund.
pub(crate) fn finish(
    ctx: &Ctx,
    painting: &Painting,
    impasto: f32,
    ground_show: f32,
    gloss: f32,
) -> Image {
    let w = ctx.img.width;
    painting.color.map_xy(|x, y, c| {
        let i = y * w + x;
        let cover = painting.cover.data[i];
        let thick = (painting.height.data[i] * 1.5 + 0.25).min(1.0) * cover;
        let sub = ctx.sub.shade(x, y, thick * (1.0 - ground_show));
        let relief = painting.shade(x, y, ctx.s, impasto);
        let mut c = c.map(|v| v * sub * relief);
        if gloss > 0.0 {
            let spec = painting.gloss(x, y, ctx.s, impasto.max(0.15)) * gloss * cover;
            c = c.map(|v| v + (1.0 - v).max(0.0) * spec * 0.75);
        }
        clamp3(c)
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
    p_direction(0),
    P_ANGLE,
    p_mix(30.0),
    p_texture(40.0),
    p_gloss(30.0),
    p_palette(0),
];

pub fn oil(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("brush") * 1.5;
    let detail = p.pct("detail");
    let impasto = p.pct("impasto");
    let pal = ctx.palette();
    let src = ctx
        .img
        .map_xy(|_, _, c| clamp3(saturate(pal.apply(c), 1.12)));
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
        taper: 0.35,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 100);
    finish(ctx, &painting, impasto, 0.0, gloss_of(ctx))
}

// ---------------- Spachtel ----------------

pub const KNIFE_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("size", "Spachtelbreite", 50.0, "Breite des Malmessers"),
    ParamSpec::pct(
        "impasto",
        "Pastosität",
        75.0,
        "Dicke Farbe mit scharfen Graten",
    ),
    p_mix(55.0),
    p_texture(50.0),
    ParamSpec::pct(
        "scrape",
        "Aufreißen",
        35.0,
        "Das Messer gleitet über die Leinwand und lässt Lücken",
    ),
    ParamSpec::pct(
        "detail",
        "Detail",
        40.0,
        "Kleinere Spachtelzüge für Details",
    ),
    p_direction(2),
    P_ANGLE,
    p_gloss(20.0),
    p_palette(0),
];

pub fn knife(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("size") * 1.5;
    let impasto = p.pct("impasto");
    let detail = p.pct("detail");
    let pal = ctx.palette();
    let src =
        gaussian_rgb(ctx.img, 1.0 * ctx.s).map_xy(|_, _, c| clamp3(saturate(pal.apply(c), 1.15)));
    let mut radii = vec![24.0 * size, 13.0 * size];
    if detail > 0.3 {
        radii.push(7.0 * size);
    }
    let brush = Brush {
        radii,
        grid: 1.2,
        shape: Shape::Knife,
        min_len: 1,
        max_len: 4,
        curvature: 0.15,
        angle_jitter: 0.35,
        threshold: 0.14 - detail * 0.07,
        opacity: 1.0,
        bristles: 0.0,
        jitter_value: 0.06,
        jitter_hue: 0.05,
        jitter_sat: 0.08,
        impasto,
        dry: p.pct("scrape"),
        blur: 0.7,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 150);
    finish(ctx, &painting, impasto, 0.0, gloss_of(ctx))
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
    p_direction(0),
    P_ANGLE,
    p_mix(15.0),
    p_palette(0),
];

pub fn gouache(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("brush") * 1.5;
    let detail = p.pct("detail");
    let flat = p.pct("flat");
    let pal = ctx.palette();
    let levels = 9.0 - flat * 6.0;
    let src = gaussian_rgb(ctx.img, 0.8 * ctx.s).map_xy(|_, _, c| {
        let c = saturate(pal.apply(c), 1.08);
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
        taper: 0.2,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 110);
    // matte Farbe: leichte Aufhellung der Tiefen
    let img = finish(ctx, &painting, 0.12, 0.2, 0.0);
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
    p_direction(0),
    P_ANGLE,
    p_palette(0),
];

pub fn pastel(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("width") * 1.5;
    let blend = p.pct("blend");
    let pal = ctx.palette();
    // Pastell: hell und pudrig
    let src = ctx.img.map_xy(|_, _, c| {
        let c = saturate(pal.apply(c), 1.15);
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
        taper: 0.3,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 120);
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

// ---------------- Tuschmalerei ----------------

pub const SUMI_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "strokes",
        "Pinselzüge",
        60.0,
        "Kräftige Züge des Tuschepinsels",
    ),
    ParamSpec::pct(
        "wash",
        "Lavierung",
        55.0,
        "Verdünnte Tusche in wenigen Grautönen",
    ),
    ParamSpec::pct(
        "void",
        "Leere",
        45.0,
        "Freier Raum: helle Bereiche bleiben unbemalt",
    ),
    ParamSpec::pct(
        "bleed",
        "Ausbluten",
        40.0,
        "Tusche läuft in die Papierfasern",
    ),
    ParamSpec::pct(
        "dry",
        "Trockener Pinsel",
        55.0,
        "Aufgerissene, fasrige Züge",
    ),
    p_direction(0),
    P_ANGLE,
    ParamSpec::choice(
        "ink",
        "Tusche",
        &["Schwarz", "Sepia", "Indigo", "Mit Farblavierung"],
        0,
        "Farbe der Tusche",
    ),
];

pub fn sumi(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let void = p.pct("void");
    let bleed = p.pct("bleed");
    let wash = p.pct("wash");
    let strokes = p.pct("strokes");
    let ink_choice = p.choice("ink");
    let inkc = match ink_choice {
        1 => [0.24, 0.15, 0.09],
        2 => [0.1, 0.12, 0.24],
        _ => [0.05, 0.05, 0.06],
    };
    let l = gaussian(&ctx.img.luma(), 1.5 * s);
    // Tonwerte spreizen, helle Bereiche in die Leere schieben
    let mut sorted: Vec<f32> = l.data.iter().step_by(11).copied().collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let (lo, hi) = if sorted.is_empty() {
        (0.0, 1.0)
    } else {
        (sorted[sorted.len() / 50], sorted[sorted.len() * 49 / 50])
    };
    let dark = l.map(|v| {
        let t = ((v - lo) / (hi - lo).max(0.05)).clamp(0.0, 1.0);
        smoothstep(0.1 + void * 0.45, 1.0, 1.0 - t)
    });
    // Lavierung: wenige Verdünnungsstufen mit ausblutenden, unregelmäßigen Rändern
    let soft = gaussian(&dark, (2.0 + bleed * 6.0) * s);
    let w = ctx.img.width;
    let levels = [0.2f32, 0.5];
    let wash_plane = Plane {
        data: (0..dark.data.len())
            .map(|i| {
                let (x, y) = ((i % w) as f32 / s, (i / w) as f32 / s);
                let n = fbm(x / 18.0, y / 18.0, 4, ctx.seed(500)) - 0.5;
                let v =
                    lerp(dark.data[i], soft.data[i], 0.5 + bleed * 0.4) + n * (0.1 + bleed * 0.2);
                let mut d = 0.0f32;
                for (k, t) in levels.iter().enumerate() {
                    let band = smoothstep(t - 0.04 - bleed * 0.06, t + 0.04, v);
                    // Pigment sammelt sich am Rand der Lavur
                    let rim = smoothstep(t + 0.12, t + 0.02, v) * band * 0.35;
                    d += (0.16 + 0.1 * k as f32) * (band + rim);
                }
                d.min(0.7) * wash
            })
            .collect(),
        ..dark.clone()
    };
    // Pinselzüge: Tusche als Graustufenbild mit trockenem Pinsel malen
    let tone = Image {
        width: dark.width,
        height: dark.height,
        data: dark
            .data
            .iter()
            .map(|d| {
                let v = 1.0 - smoothstep(0.3, 0.75, *d);
                [v, v, v]
            })
            .collect(),
    };
    let brush = Brush {
        radii: vec![20.0, 10.0, 5.0],
        grid: 1.1,
        min_len: 3,
        max_len: 12,
        curvature: 0.6,
        threshold: 0.1,
        opacity: 0.95,
        bristles: 0.9,
        jitter_value: 0.0,
        jitter_hue: 0.0,
        jitter_sat: 0.0,
        impasto: 0.0,
        dry: p.pct("dry"),
        blur: 1.0,
        taper: 0.7,
        ..Brush::default()
    };
    let painting = ctx.paint(&tone, brush_controls(ctx, brush), [1.0; 3], 520);
    let contour = edges(&gaussian(&l, 1.0 * s), 2.0 * s, 10.0);
    let color_wash = if ink_choice == 3 {
        Some(gaussian_rgb(ctx.img, 6.0 * s))
    } else {
        None
    };
    ctx.img.map_xy(|x, y, _| {
        let i = y * w + x;
        let stroke = (1.0 - luma(painting.color.data[i])) * painting.cover.data[i];
        let line = smoothstep(0.35, 0.8, contour.data[i])
            * (0.6 + 0.8 * fbm(x as f32 / s / 9.0, y as f32 / s / 40.0, 2, ctx.seed(530)));
        let ink = wash_plane.data[i]
            .max(stroke * (0.4 + 0.6 * strokes))
            .max(line.min(1.0) * strokes * 0.8);
        // Tusche wandert in die Fasern des Papiers
        let h = ctx.sub.h(i);
        let ink = (ink * (0.85 + 0.3 * (0.5 - h) * (0.3 + bleed))).clamp(0.0, 1.0);
        let mut paper = ctx.sub.paper(x, y);
        if let Some(cw) = &color_wash {
            let c = saturate(cw.data[i], 1.4);
            paper = lerp3(
                paper,
                [paper[0] * c[0], paper[1] * c[1], paper[2] * c[2]],
                0.45,
            );
        }
        lerp3(paper, inkc, ink)
    })
}
