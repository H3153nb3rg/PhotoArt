// SPDX-License-Identifier: GPL-3.0-or-later
//! Trockene Zeichenmedien: Bleistift, Kohle, Buntstift, Rötel mit Weißhöhung.
//! Gemeinsam ist die Strichtextur entlang der Formen (LIC) und die Haftung
//! auf den Erhebungen des Papiers.

use super::lines::dodge_lines;
use super::Ctx;
use crate::blur::gaussian;
use crate::buffer::{clamp3, lerp, lerp3, saturate, smoothstep, Image, Plane};
use crate::field::{lic, Direction, Field};
use crate::params::ParamSpec;
use crate::substrate::tooth;
use std::f32::consts::FRAC_PI_2;

pub const STROKE_DIRS: &[&str] = &[
    "Folgt der Form",
    "Fester Winkel",
    "Kreuzschraffur",
    "Form + Winkel",
    "Kreisend",
    "Strahlenförmig",
    "Wirbel",
    "Chaotisch",
];

const P_ANGLE: ParamSpec = ParamSpec::angle(
    "angle",
    "Winkel",
    45.0,
    "Strichwinkel in Grad für \"Fester Winkel\" und \"Form + Winkel\"",
);

/// Richtungsfeld der Striche und ob kreuzschraffiert wird.
fn stroke_field(ctx: &Ctx, sigma: f32, rho: f32) -> (Field, bool) {
    let choice = if ctx.p.has("direction") {
        ctx.p.choice("direction")
    } else {
        0
    };
    let angle = if ctx.p.has("angle") {
        ctx.p.get("angle")
    } else {
        45.0
    };
    let dir = match choice {
        1 => Direction::Fixed(angle),
        2 => Direction::Form,
        3 => Direction::FormAngle(angle),
        4 => Direction::Circular,
        5 => Direction::Radial,
        6 => Direction::Swirl,
        7 => Direction::Chaotic,
        _ => Direction::Form,
    };
    (ctx.field(dir, sigma, rho), choice == 2)
}

/// Strichdeckung für einen gewünschten Tonwert: In dunklen Bereichen werden
/// mehr Striche sichtbar, ab `cross_from` kommt eine zweite Richtung hinzu.
fn hatch_coverage(
    dark: &Plane,
    field: &Field,
    s: f32,
    length: f32,
    grain: f32,
    cross: bool,
    seed: u32,
) -> Plane {
    let a = lic(field, s, length, grain, seed);
    let b = if cross {
        Some(lic(
            &field.rotated(FRAC_PI_2 * 0.8),
            s,
            length,
            grain,
            seed + 1,
        ))
    } else {
        None
    };
    let data = dark
        .data
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            let h1 = smoothstep(1.0 - d - 0.22, 1.0 - d + 0.22, a.data[i]);
            match &b {
                Some(b) => {
                    let d2 = ((d - 0.35) * 1.6).clamp(0.0, 1.0);
                    h1.max(smoothstep(1.0 - d2 - 0.22, 1.0 - d2 + 0.22, b.data[i]))
                }
                None => h1,
            }
        })
        .collect();
    Plane {
        width: dark.width,
        height: dark.height,
        data,
    }
}

/// Tonwertspreizung zwischen 2. und 98. Perzentil, damit dunkle oder flaue
/// Fotos trotzdem eine helle Zeichnung mit vollem Tonumfang ergeben.
fn auto_levels(l: &Plane) -> Plane {
    let mut sorted: Vec<f32> = l.data.iter().step_by(7).copied().collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if sorted.is_empty() {
        return l.clone();
    }
    let lo = sorted[sorted.len() * 2 / 100];
    let hi = sorted[sorted.len() * 98 / 100].max(lo + 0.05);
    l.map(|v| ((v - lo) / (hi - lo)).clamp(0.0, 1.0))
}

// ---------------- Bleistift ----------------

pub const PENCIL_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "hardness",
        "Weichheit (2H … 8B)",
        55.0,
        "Weiche Minen zeichnen dunkler und körniger",
    ),
    ParamSpec::pct(
        "hatching",
        "Schraffur",
        65.0,
        "Tonwerte als Striche statt als Fläche",
    ),
    ParamSpec::choice(
        "direction",
        "Strichführung",
        STROKE_DIRS,
        0,
        "Richtung der Schraffur",
    ),
    P_ANGLE,
    ParamSpec::pct("contour", "Konturen", 60.0, "Stärke der Umrisslinien"),
    ParamSpec::pct("detail", "Detail", 55.0, "Feinheit der Linien und Tonwerte"),
    ParamSpec::pct(
        "smudge",
        "Verwischen",
        15.0,
        "Mit dem Finger verriebene Flächen",
    ),
    ParamSpec::pct(
        "grain",
        "Papierkörnung",
        60.0,
        "Wie stark das Papierkorn durchschlägt",
    ),
];

pub fn pencil(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let soft = p.pct("hardness");
    let detail = p.pct("detail");
    let l = auto_levels(&gaussian(&ctx.img.luma(), 0.5 * s));
    let tone = gaussian(&l, (1.0 + (1.0 - detail) * 3.0) * s);
    let dmax = 0.45 + 0.45 * soft;
    // Zeichnungen sind heller als Fotos: Mitteltöne deutlich aufhellen
    let dark = tone.map(|t| (1.0 - t).clamp(0.0, 1.0).powf(1.6 - 0.4 * soft));
    let (field, cross) = stroke_field(ctx, 2.0, 9.0);
    let strokes = hatch_coverage(&dark, &field, s, 9.0, 0.7 + soft * 0.4, cross, ctx.seed(0));
    let contour = dodge_lines(&l, (2.0 + (1.0 - detail) * 6.0) * s);
    let hatch = p.pct("hatching");
    let cw = p.pct("contour");
    let mut cov = Plane {
        data: (0..dark.data.len())
            .map(|i| {
                let fill = lerp(dark.data[i], strokes.data[i], hatch) * 0.85;
                let line = (contour.data[i] * (0.6 + cw * 1.6)).min(1.0) * cw.sqrt();
                fill.max(line)
            })
            .collect(),
        ..dark.clone()
    };
    let smudge = p.pct("smudge");
    if smudge > 0.0 {
        let b = gaussian(&cov, (1.5 + smudge * 4.0) * s);
        cov.data
            .iter_mut()
            .zip(&b.data)
            .for_each(|(c, b)| *c = lerp(*c, *b, smudge * 0.8));
    }
    let grain = p.pct("grain") * (0.5 + 0.5 * soft);
    let graphite = [0.17, 0.17, 0.19];
    ctx.img.map_xy(|x, y, _| {
        let i = y * ctx.img.width + x;
        // auch volle Flächen behalten Strichstruktur
        let c = cov.data[i].min(0.9) * (0.88 + 0.24 * strokes.data[i].min(1.0));
        let d = tooth(c.min(1.0), ctx.sub.h(i), grain) * dmax;
        let paper = ctx.sub.paper(x, y);
        // Grafit glänzt leicht: Relief bleibt auch in dunklen Stellen sichtbar
        lerp3(paper, graphite, d)
    })
}

// ---------------- Kohle ----------------

pub const CHARCOAL_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("contrast", "Kontrast", 60.0, "Tiefe der Schwärzen"),
    ParamSpec::pct("smudge", "Verwischen", 50.0, "Weich verriebene Übergänge"),
    ParamSpec::pct("width", "Strichbreite", 55.0, "Breite der Kohlestriche"),
    ParamSpec::choice(
        "direction",
        "Strichführung",
        STROKE_DIRS,
        0,
        "Richtung der Kohlestriche",
    ),
    P_ANGLE,
    ParamSpec::pct(
        "highlights",
        "Radierte Lichter",
        40.0,
        "Mit dem Knetgummi aufgehellte Lichter",
    ),
    ParamSpec::pct(
        "grain",
        "Papierkörnung",
        80.0,
        "Kohle bleibt auf den Erhebungen liegen",
    ),
];

pub fn charcoal(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let width = p.pct("width");
    let contrast = p.pct("contrast");
    let l = auto_levels(&gaussian(&ctx.img.luma(), (0.8 + width) * s));
    let dark = l.map(|t| {
        let d = (1.0 - t).clamp(0.0, 1.0);
        smoothstep(0.25 - contrast * 0.1, 1.05 - contrast * 0.3, d).powf(1.3)
    });
    let (field, _) = stroke_field(ctx, 3.0, 12.0);
    let strokes = hatch_coverage(
        &dark,
        &field,
        s,
        12.0,
        1.2 + width * 2.5,
        false,
        ctx.seed(10),
    );
    let contour = dodge_lines(&l, (4.0 + width * 6.0) * s);
    let mut cov = Plane {
        data: (0..dark.data.len())
            .map(|i| {
                lerp(dark.data[i], strokes.data[i], 0.55).max((contour.data[i] * 1.6).min(1.0))
            })
            .collect(),
        ..dark.clone()
    };
    let smudge = p.pct("smudge");
    let b = gaussian(&cov, (2.0 + smudge * 7.0) * s);
    cov.data
        .iter_mut()
        .zip(&b.data)
        .for_each(|(c, b)| *c = lerp(*c, *b, smudge * 0.85));
    let hl = p.pct("highlights");
    let grain = p.pct("grain");
    let black = [0.07, 0.065, 0.065];
    ctx.img.map_xy(|x, y, _| {
        let i = y * ctx.img.width + x;
        let lift = hl * smoothstep(0.75, 0.95, l.data[i]);
        let c = (cov.data[i] * (1.0 - lift)).clamp(0.0, 1.0);
        let d = tooth(c, ctx.sub.h(i), grain) * (0.75 + 0.22 * contrast);
        lerp3(ctx.sub.paper(x, y), black, d)
    })
}

// ---------------- Buntstift ----------------

pub const COLORED_PENCIL_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct(
        "intensity",
        "Farbintensität",
        60.0,
        "Druck und Sättigung der Farben",
    ),
    ParamSpec::pct(
        "density",
        "Strichdichte",
        40.0,
        "Mehr Striche = geschlossenere Flächen",
    ),
    ParamSpec::choice(
        "direction",
        "Strichführung",
        STROKE_DIRS,
        0,
        "Richtung der Striche",
    ),
    P_ANGLE,
    ParamSpec::pct("contour", "Konturen", 45.0, "Dunkle Umrisse"),
    ParamSpec::pct("grain", "Papierkörnung", 70.0, "Weißes Papier blitzt durch"),
    ParamSpec::choice(
        "palette",
        "Palette",
        crate::color::PALETTES,
        0,
        "Farbstimmung",
    ),
];

pub fn colored_pencil(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let intensity = p.pct("intensity");
    let pal = ctx.palette();
    let base = crate::blur::gaussian_rgb(ctx.img, 1.2 * s);
    let colors = base.map_xy(|_, _, c| clamp3(saturate(pal.apply(c), 1.15 + intensity * 0.5)));
    // Deckung: wie stark die Farbe vom Papier abweicht
    let tone = ctx.sub.tone;
    let want = Plane {
        data: colors
            .data
            .iter()
            .map(|c| {
                let d = (0..3)
                    .map(|k| (tone[k] - c[k]).max(0.0))
                    .fold(0.0f32, f32::max);
                ((d * (0.7 + intensity * 0.5)).clamp(0.0, 1.0).powf(1.1) * 0.8).min(0.8)
            })
            .collect(),
        width: colors.width,
        height: colors.height,
    };
    let (field, cross) = stroke_field(ctx, 2.0, 9.0);
    let strokes = hatch_coverage(&want, &field, s, 8.0, 0.8, cross, ctx.seed(20));
    let l = ctx.img.luma();
    let contour = dodge_lines(&gaussian(&l, 0.6 * s), 3.0 * s);
    let density = p.pct("density");
    let grain = p.pct("grain");
    let cw = p.pct("contour");
    ctx.img.map_xy(|x, y, _| {
        let i = y * ctx.img.width + x;
        let cov = lerp(strokes.data[i], want.data[i], density * 0.7);
        let d = tooth(cov, ctx.sub.h(i), grain);
        let paper = ctx.sub.paper(x, y);
        // Farbschichten wirken lasierend (multiplikativ)
        let c = colors.data[i];
        let mut out = [0, 1, 2].map(|k| paper[k] * lerp(1.0, c[k] / tone[k].max(0.05), d));
        let line = (contour.data[i] * 1.4).min(1.0) * cw;
        let dark = c.map(|v| v * 0.35);
        out = lerp3(out, dark, tooth(line, ctx.sub.h(i), grain * 0.6));
        clamp3(out)
    })
}

// ---------------- Rötel mit Weißhöhung ----------------

pub const SANGUINE_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("whites", "Weißhöhung", 60.0, "Lichter mit weißer Kreide"),
    ParamSpec::pct("contrast", "Kontrast", 55.0, "Kräftigere Schatten"),
    ParamSpec::choice(
        "direction",
        "Strichführung",
        STROKE_DIRS,
        1,
        "Richtung der Schraffur",
    ),
    P_ANGLE,
    ParamSpec::choice(
        "chalk",
        "Kreide",
        &["Rötel", "Sepia", "Schwarze Kreide"],
        0,
        "Farbe der dunklen Kreide",
    ),
    ParamSpec::pct(
        "grain",
        "Papierkörnung",
        75.0,
        "Kreide haftet auf den Erhebungen",
    ),
];

pub fn sanguine(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let contrast = p.pct("contrast");
    let l = auto_levels(&gaussian(&ctx.img.luma(), 1.0 * s));
    let tone = gaussian(&l, 2.0 * s);
    let dark = tone.map(|t| {
        ((0.8 - t) / (0.75 - contrast * 0.15))
            .clamp(0.0, 1.0)
            .powf(1.1)
    });
    let light = tone.map(|t| smoothstep(0.6, 0.92, t));
    let (field, cross) = stroke_field(ctx, 2.0, 9.0);
    let sd = hatch_coverage(&dark, &field, s, 9.0, 1.0, cross, ctx.seed(30));
    let sl = hatch_coverage(
        &light,
        &field.rotated(0.35),
        s,
        7.0,
        1.0,
        false,
        ctx.seed(31),
    );
    let contour = dodge_lines(&l, 3.5 * s);
    let chalk = match p.choice("chalk") {
        1 => [0.30, 0.19, 0.12],
        2 => [0.10, 0.10, 0.11],
        _ => [0.58, 0.22, 0.13],
    };
    let white = [0.98, 0.96, 0.92];
    let whites = p.pct("whites");
    let grain = p.pct("grain");
    ctx.img.map_xy(|x, y, _| {
        let i = y * ctx.img.width + x;
        let h = ctx.sub.h(i);
        let base = lerp(dark.data[i], sd.data[i], 0.7).min(0.85);
        let d = tooth(base.max(contour.data[i].min(1.0) * 0.8), h, grain);
        let w = tooth(lerp(light.data[i], sl.data[i], 0.7) * whites, h, grain);
        let out = lerp3(ctx.sub.paper(x, y), chalk, d * 0.9);
        lerp3(out, white, w * 0.85 * (1.0 - d))
    })
}
