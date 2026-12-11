// SPDX-License-Identifier: GPL-3.0-or-later
//! Kunstrichtungen und historische Maltechniken. Benannt nach Epochen und
//! Techniken, nicht nach einzelnen Künstlern.

use super::lines::edges;
use super::painting::{
    brush_controls, finish, p_direction, p_gloss, p_mix, p_palette, p_texture, P_ANGLE,
};
use super::Ctx;
use crate::blur::gaussian;
use crate::buffer::{clamp3, lerp3, luma, saturate, smoothstep, Image};
use crate::color::{contrast, hue_rotate, palette, temperature};
use crate::noise::{fbm, worley2};
use crate::painter::{Brush, Shape};
use crate::params::ParamSpec;

// ---------------- Impressionismus ----------------

pub const IMPRESSIONISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("dab", "Tupfengröße", 45.0, "Größe der kurzen Pinseltupfer"),
    ParamSpec::pct(
        "broken",
        "Farbzerlegung",
        55.0,
        "Benachbarte Tupfer in verschiedenen Farbtönen",
    ),
    ParamSpec::pct(
        "light",
        "Licht",
        55.0,
        "Helle, sonnige Farben und farbige Schatten",
    ),
    ParamSpec::pct(
        "ground",
        "Leinwand sichtbar",
        30.0,
        "Lücken zwischen den Tupfern",
    ),
    p_direction(0),
    P_ANGLE,
    p_mix(20.0),
    p_texture(30.0),
    p_palette(0),
];

pub fn impressionism(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.5 + p.pct("dab") * 1.5;
    let broken = p.pct("broken");
    let light = p.pct("light");
    let pal = ctx.palette();
    let src = ctx.img.map_xy(|_, _, c| {
        let mut c = saturate(pal.apply(c), 1.15 + light * 0.3);
        // Schatten kühl und farbig statt grau, Lichter warm
        let l = luma(c);
        let shadow = smoothstep(0.5, 0.1, l) * light;
        c = lerp3(c, temperature(hue_rotate(c, 0.25), -1.5), shadow * 0.45);
        c = temperature(c, light * smoothstep(0.5, 0.9, l));
        clamp3(c.map(|v| v * (1.0 + light * 0.12) + light * 0.03))
    });
    let ground = p.pct("ground");
    let brush = Brush {
        radii: vec![6.0 * size, 3.5 * size, 2.2 * size],
        grid: 0.8 + ground * 0.9,
        min_len: 1,
        max_len: 3,
        curvature: 0.2,
        angle_jitter: 0.7,
        threshold: 0.05,
        opacity: 0.95,
        bristles: 0.55,
        jitter_value: 0.1 * broken + 0.03,
        jitter_hue: 0.45 * broken,
        jitter_sat: 0.35 * broken,
        impasto: 0.4,
        dry: 0.2,
        blur: 0.9,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 200);
    finish(ctx, &painting, 0.4, ground * 0.5, 0.1)
}

// ---------------- Postimpressionismus ----------------

pub const POSTIMPRESSIONISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "length",
        "Strichlänge",
        60.0,
        "Lange, rhythmische Pinselzüge",
    ),
    ParamSpec::pct(
        "swirl",
        "Schwung",
        70.0,
        "Wie stark die Striche den Formen folgen",
    ),
    ParamSpec::pct("impasto", "Pastosität", 75.0, "Dick aufgetragene Farbe"),
    ParamSpec::pct("contour", "Konturen", 40.0, "Dunkelblaue Umrisslinien"),
    ParamSpec::pct(
        "intensity",
        "Farbintensität",
        60.0,
        "Kräftige, reine Farben",
    ),
    p_direction(0),
    P_ANGLE,
    p_mix(25.0),
    p_texture(55.0),
    p_gloss(25.0),
    p_palette(0),
];

pub fn postimpressionism(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let impasto = p.pct("impasto");
    let intensity = p.pct("intensity");
    let pal = ctx.palette();
    let src = ctx.img.map_xy(|_, _, c| {
        clamp3(contrast(
            saturate(pal.apply(c), 1.1 + intensity * 0.6),
            1.05,
        ))
    });
    let brush = Brush {
        radii: vec![6.0, 3.6, 2.2],
        grid: 0.9,
        min_len: 3,
        max_len: 5 + (p.pct("length") * 16.0) as usize,
        curvature: 0.4 + p.pct("swirl") * 0.6,
        field_rho: 8.0,
        threshold: 0.05,
        opacity: 1.0,
        bristles: 0.8,
        jitter_value: 0.1,
        jitter_hue: 0.12,
        jitter_sat: 0.2,
        impasto,
        dry: 0.25,
        blur: 1.0,
        angle_jitter: 0.05,
        taper: 0.5,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 210);
    let img = finish(ctx, &painting, impasto, 0.0, ctx.p.pct("gloss"));
    let cw = p.pct("contour");
    if cw <= 0.0 {
        return img;
    }
    let s = ctx.s;
    let lines = edges(&gaussian(&ctx.img.luma(), 1.2 * s), 2.0 * s, 10.0);
    let w = img.width;
    let blue = [0.1, 0.16, 0.38];
    img.map_xy(|x, y, c| lerp3(c, blue, smoothstep(0.3, 0.7, lines.data[y * w + x]) * cw))
}

// ---------------- Pointillismus ----------------

pub const POINTILLISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("dot", "Punktgröße", 55.0, "Durchmesser der Farbpunkte"),
    ParamSpec::pct(
        "separation",
        "Farbtrennung",
        60.0,
        "Reine Einzelfarben, die erst im Auge mischen",
    ),
    ParamSpec::pct("gap", "Abstand", 35.0, "Grund zwischen den Punkten"),
    p_palette(0),
];

pub fn pointillism(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.6 + p.pct("dot") * 1.6;
    let sep = p.pct("separation");
    let gap = p.pct("gap");
    let pal = ctx.palette();
    let src = ctx
        .img
        .map_xy(|_, _, c| clamp3(saturate(pal.apply(c), 1.3 + sep * 0.4)));
    let brush = Brush {
        radii: vec![3.0 * size, 2.0 * size, 1.4 * size],
        grid: 0.9 + gap * 0.9,
        shape: Shape::Dot,
        min_len: 0,
        max_len: 0,
        threshold: 0.03,
        opacity: 1.0,
        bristles: 0.2,
        jitter_value: 0.1 + sep * 0.1,
        jitter_hue: 0.7 * sep,
        jitter_sat: 0.4 * sep,
        impasto: 0.25,
        dry: 0.0,
        blur: 1.2,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush, ctx.sub.tone, 220);
    finish(ctx, &painting, 0.25, 0.3, 0.0)
}

// ---------------- Expressionismus ----------------

pub const EXPRESSIONISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("brush", "Pinselgröße", 60.0, "Breite, grobe Striche"),
    ParamSpec::pct("intensity", "Farbintensität", 75.0, "Übersteigerte Farben"),
    ParamSpec::pct(
        "shift",
        "Farbverfremdung",
        30.0,
        "Farben weichen von der Natur ab",
    ),
    ParamSpec::pct("contour", "Konturen", 55.0, "Schwere, dunkle Umrisse"),
    ParamSpec::pct(
        "impasto",
        "Pastosität",
        65.0,
        "Dicke Farbe, die den Pinselzug abbildet",
    ),
    p_texture(70.0),
    p_mix(45.0),
    p_direction(0),
    P_ANGLE,
    p_gloss(20.0),
    p_palette(4),
];

pub fn expressionism(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let size = 0.6 + p.pct("brush") * 1.4;
    let intensity = p.pct("intensity");
    let shift = p.pct("shift");
    let impasto = p.pct("impasto");
    let pal = ctx.palette();
    let s = ctx.s;
    let src = ctx.img.map_xy(|x, y, c| {
        let mut c = pal.apply(c);
        // Farbverfremdung: großflächig wechselnde Farbtondrehung
        let n = fbm(x as f32 / s / 120.0, y as f32 / s / 120.0, 2, ctx.seed(5));
        c = hue_rotate(c, (n - 0.5) * shift * 3.0 + shift * 0.6);
        clamp3(contrast(
            saturate(c, 1.3 + intensity * 0.9),
            1.1 + intensity * 0.2,
        ))
    });
    // grobe, lange Züge mit zweifarbig geladenem Pinsel: die Strichführung
    // steht in der Farbe (Schlieren) und im Relief (Grate, Farbwülste)
    let brush = Brush {
        radii: vec![16.0 * size, 8.0 * size, 4.0 * size],
        min_len: 2,
        max_len: 11,
        curvature: 0.55,
        angle_jitter: 0.35,
        threshold: 0.09,
        opacity: 0.98,
        bristles: 0.8,
        jitter_value: 0.12,
        jitter_hue: 0.2,
        jitter_sat: 0.2,
        impasto,
        dry: 0.45,
        blur: 1.0,
        taper: 0.4,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 230);
    let img = finish(ctx, &painting, impasto, 0.15, p.pct("gloss"));
    let cw = p.pct("contour");
    if cw <= 0.0 {
        return img;
    }
    // Konturen als gemalte, unregelmäßig breite Pinsellinien
    let lines = edges(&gaussian(&ctx.img.luma(), 2.0 * s), 3.0 * s, 9.0);
    let w = img.width;
    let black = [0.05, 0.04, 0.08];
    img.map_xy(|x, y, c| {
        let n = fbm(x as f32 / s / 14.0, y as f32 / s / 14.0, 2, ctx.seed(6));
        let l = smoothstep(0.25 + (n - 0.5) * 0.3, 0.6, lines.data[y * w + x]);
        lerp3(c, black, l * cw)
    })
}

// ---------------- Alte Meister ----------------

pub const OLD_MASTERS_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "chiaroscuro",
        "Hell-Dunkel",
        60.0,
        "Dramatisches Licht aus dem Dunkel",
    ),
    ParamSpec::pct(
        "varnish",
        "Firnis",
        50.0,
        "Vergilbter, warmer Schlussfirnis",
    ),
    ParamSpec::pct("craquelure", "Craquelé", 35.0, "Feine Alterungsrisse"),
    ParamSpec::pct("detail", "Detail", 60.0, "Feine Lasurmalerei"),
    p_mix(50.0),
    p_direction(0),
    P_ANGLE,
    p_gloss(30.0),
];

pub fn old_masters(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let ch = p.pct("chiaroscuro");
    let detail = p.pct("detail");
    let s = ctx.s;
    let (w, h) = (ctx.img.width as f32, ctx.img.height as f32);
    let src = ctx.img.map_xy(|x, y, c| {
        // warme Erdfarben, tiefe Schatten, Vignette
        let mut c = lerp3(c, palette(c, 3), 0.45);
        let l = luma(c);
        let curve = smoothstep(0.0, 1.0, l).powf(1.0 + ch * 0.8);
        c = c.map(|v| v * curve / l.max(1e-3));
        let dx = x as f32 / w - 0.5;
        let dy = y as f32 / h - 0.45;
        let vig = 1.0 - ch * 0.75 * smoothstep(0.2, 0.75, (dx * dx + dy * dy).sqrt());
        clamp3(c.map(|v| v * vig))
    });
    let brush = Brush {
        radii: vec![6.0, 3.0, 1.6, 1.0],
        min_len: 2,
        max_len: 8,
        curvature: 0.85,
        threshold: 0.07 - detail * 0.05,
        opacity: 0.75,
        bristles: 0.15,
        jitter_value: 0.02,
        jitter_hue: 0.01,
        jitter_sat: 0.03,
        impasto: 0.15,
        dry: 0.0,
        blur: 1.1,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), [0.32, 0.22, 0.14], 240);
    let img = finish(
        ctx,
        &painting,
        0.2,
        0.0,
        p.pct("gloss") * (0.4 + 0.6 * p.pct("varnish")),
    );
    let varnish = p.pct("varnish");
    let crack = p.pct("craquelure");
    img.map_xy(|x, y, c| {
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let tint = [1.0, 0.92 - 0.04 * varnish, 0.72 - 0.08 * varnish];
        let mut c = lerp3(c, [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2]], varnish);
        if crack > 0.0 {
            let (f1, f2) = worley2(nx / 18.0, ny / 18.0, ctx.seed(7));
            let (g1, g2) = worley2(nx / 6.0, ny / 6.0, ctx.seed(8));
            let line = smoothstep(0.035, 0.0, f2 - f1).max(0.6 * smoothstep(0.05, 0.0, g2 - g1));
            c = c.map(|v| v * (1.0 - crack * 0.45 * line));
        }
        clamp3(c)
    })
}
