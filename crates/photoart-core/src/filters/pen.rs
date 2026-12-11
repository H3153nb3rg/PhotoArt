// SPDX-License-Identifier: GPL-3.0-or-later
//! Feder und Nadel: Tuschezeichnung mit Lavierung, Radierung mit
//! Kreuzschraffur.

use super::lines::{hatch_lines, xdog};
use super::Ctx;
use crate::blur::gaussian;
use crate::buffer::{lerp3, smoothstep, Image};
use crate::noise::fbm;
use crate::params::ParamSpec;
use crate::substrate::tooth;

// ---------------- Tusche ----------------

pub const INK_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("line", "Linienstärke", 45.0, "Breite der Konturen"),
    ParamSpec::pct(
        "blacks",
        "Schwarzflächen",
        35.0,
        "Dunkle Bereiche als volle Tusche",
    ),
    ParamSpec::pct(
        "hatching",
        "Federschraffur",
        50.0,
        "Mitteltöne als Federstriche",
    ),
    ParamSpec::pct("wash", "Lavierung", 35.0, "Verdünnte Tusche als Grauton"),
    ParamSpec::choice(
        "ink",
        "Tusche",
        &["Schwarz", "Sepia", "Indigo"],
        0,
        "Farbe der Tusche",
    ),
];

fn ink_color(choice: usize) -> [f32; 3] {
    match choice {
        1 => [0.25, 0.15, 0.08],
        2 => [0.10, 0.13, 0.27],
        _ => [0.06, 0.06, 0.08],
    }
}

pub fn ink(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let line = p.pct("line");
    let blacks = p.pct("blacks");
    let l = gaussian(&ctx.img.luma(), 0.6 * s);
    let lines = xdog(&l, (0.7 + line * 1.2) * s, 22.0, 0.08 + blacks * 0.3, 18.0);
    let tone = gaussian(&l, 2.0 * s);
    let hatch = p.pct("hatching");
    let wash = p.pct("wash");
    let inkc = ink_color(p.choice("ink"));
    let w = ctx.img.width;
    ctx.img.map_xy(|x, y, _| {
        let i = y * w + x;
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let t = tone.data[i];
        let dark = smoothstep(0.75, 0.2, t);
        let mut cov = 1.0 - lines.data[i];
        if hatch > 0.0 {
            let h1 = hatch_lines(nx, ny, -0.75, 3.2, dark * hatch, s, ctx.seed(0));
            let h2 = hatch_lines(
                nx,
                ny,
                0.65,
                3.6,
                ((dark - 0.5) * 2.0).max(0.0) * hatch,
                s,
                ctx.seed(1),
            );
            cov = cov.max(h1).max(h2);
        }
        let paper = ctx.sub.paper(x, y);
        // Lavierung: wässrige Tusche in zwei Stufen, mit Rand
        let wv = (smoothstep(0.72, 0.6, t) * 0.5 + smoothstep(0.42, 0.3, t) * 0.5) * wash;
        let wv = wv * (0.8 + 0.4 * fbm(nx / 20.0, ny / 20.0, 3, ctx.seed(2)));
        let washed = lerp3(paper, lerp3(paper, inkc, 0.55), wv);
        let cov = tooth(cov.clamp(0.0, 1.0), ctx.sub.h(i), 0.25);
        lerp3(washed, inkc, cov)
    })
}

// ---------------- Radierung ----------------

pub const ETCHING_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "spacing",
        "Linienabstand",
        40.0,
        "Enge oder weite Schraffur",
    ),
    ParamSpec::choice(
        "layers",
        "Schraffurlagen",
        &["Eine", "Zwei", "Drei"],
        2,
        "Anzahl der Kreuzlagen",
    ),
    ParamSpec::pct("contrast", "Kontrast", 55.0, "Härte der Tonwerte"),
    ParamSpec::pct("contour", "Konturen", 50.0, "Umrisslinien"),
    ParamSpec::pct(
        "plate",
        "Plattenton",
        30.0,
        "Leichter Farbschleier der Druckplatte",
    ),
];

pub fn etching(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let spacing = 2.0 + p.pct("spacing") * 5.0;
    let layers = p.choice("layers") + 1;
    let contrast = p.pct("contrast");
    let l = gaussian(&ctx.img.luma(), 0.6 * s);
    let tone = gaussian(&l, (0.8 + spacing * 0.3) * s);
    let edges = xdog(&l, 0.9 * s, 20.0, 0.1, 20.0);
    let cw = p.pct("contour");
    let plate = p.pct("plate");
    let inkc = [0.11, 0.09, 0.08];
    let w = ctx.img.width;
    let angles = [0.52, -0.7, 1.35];
    ctx.img.map_xy(|x, y, _| {
        let i = y * w + x;
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let d = smoothstep(0.92, 0.12 - contrast * 0.1, tone.data[i]);
        let mut cov: f32 = 0.0;
        for (k, a) in angles.iter().enumerate().take(layers) {
            let start = k as f32 * 0.3;
            let dk = ((d - start) / (1.0 - start)).clamp(0.0, 1.0);
            cov = cov.max(hatch_lines(
                nx,
                ny,
                *a,
                spacing * (1.0 + k as f32 * 0.12),
                dk,
                s,
                ctx.seed(40 + k as u32),
            ));
        }
        cov = cov.max((1.0 - edges.data[i]) * cw);
        let paper = ctx.sub.paper(x, y);
        let toned = lerp3(
            paper,
            [0.86, 0.82, 0.74],
            plate * (0.25 + 0.2 * fbm(nx / 60.0, ny / 60.0, 3, 77)),
        );
        lerp3(toned, inkc, cov.clamp(0.0, 1.0))
    })
}
