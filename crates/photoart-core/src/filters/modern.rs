// SPDX-License-Identifier: GPL-3.0-or-later
//! Klassische Moderne: Fauvismus (reine, willkürliche Farben) und
//! Kubismus (facettierte Flächen, gebrochene Perspektive).

use super::lines::edges;
use super::painting::{brush_controls, finish, p_direction, p_palette, p_texture, P_ANGLE};
use super::Ctx;
use crate::blur::{gaussian, gaussian_rgb};
use crate::buffer::{clamp3, lerp, lerp3, luma, saturate, smoothstep, Image};
use crate::color::{hsv_to_rgb, palette, rgb_to_hsv};
use crate::noise::{fbm, hash3, value};
use crate::painter::Brush;
use crate::params::ParamSpec;

// ---------------- Fauvismus ----------------

pub const FAUVISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("brush", "Pinselgröße", 55.0, "Breite der Pinselstriche"),
    ParamSpec::pct(
        "intensity",
        "Farbintensität",
        80.0,
        "Reine Farben direkt aus der Tube",
    ),
    ParamSpec::pct(
        "arbitrary",
        "Farbwillkür",
        60.0,
        "Schatten in Komplementärfarben, freie Farben statt Grau",
    ),
    ParamSpec::pct(
        "ground",
        "Leinwand sichtbar",
        35.0,
        "Ungrundierte Stellen zwischen den Strichen",
    ),
    ParamSpec::pct("contour", "Konturen", 35.0, "Farbige, gebrochene Umrisse"),
    p_texture(35.0),
    p_direction(0),
    P_ANGLE,
    p_palette(0),
];

pub fn fauvism(ctx: &Ctx) -> Image {
    let p = &ctx.p;
    let s = ctx.s;
    let size = 0.6 + p.pct("brush") * 1.4;
    let intensity = p.pct("intensity");
    let arb = p.pct("arbitrary");
    let ground = p.pct("ground");
    let pal = ctx.palette();
    let src = ctx.img.map_xy(|x, y, c| {
        let c = pal.apply(c);
        let l = luma(c);
        let mut hsv = rgb_to_hsv(c);
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // Grau und Weiß haben keinen verlässlichen Farbton: dort eine ruhige,
        // großflächig wechselnde freie Farbe einsetzen
        let grayish = smoothstep(0.25, 0.06, hsv[1]);
        if grayish > 0.0 {
            let free = fbm(nx / 220.0, ny / 220.0, 2, ctx.seed(600)) * 540.0 + 20.0;
            hsv[0] = hsv[0] + hue_shift(hsv[0], free) * grayish;
            let k = arb * (1.0 - 0.85 * smoothstep(0.6, 0.9, hsv[2]));
            hsv[1] = lerp(hsv[1], 0.55, grayish * k);
        }
        // tiefe Schatten wandern ins Ultramarin/Violett, Lichter ins Warme
        let shadow = smoothstep(0.3, 0.05, l) * arb;
        let light = smoothstep(0.65, 0.95, l) * arb;
        let to_blue = hue_shift(hsv[0], 250.0);
        hsv[0] += to_blue * shadow * 0.8;
        hsv[0] = lerp(hsv[0], 40.0, light * 0.3);
        let s_min = (0.45 + 0.4 * intensity)
            * (1.0 - 0.6 * smoothstep(0.75, 0.97, hsv[2]))
            * (1.0 - grayish * (1.0 - arb * 0.6));
        hsv[1] = hsv[1].max(s_min).min(1.0);
        // wenige, kräftige Helligkeitsstufen
        let v = 0.25 + 0.75 * smoothstep(0.0, 1.0, l * 1.15);
        hsv[2] = (lerp(hsv[2], (v * 4.0).round() / 4.0, 0.5) * 1.1 + 0.08).clamp(0.3, 1.0);
        clamp3(hsv_to_rgb(hsv))
    });
    let brush = Brush {
        radii: vec![12.0 * size, 6.0 * size, 3.5 * size],
        grid: 0.9 + ground * 0.8,
        min_len: 2,
        max_len: 7,
        curvature: 0.45,
        angle_jitter: 0.3,
        threshold: 0.08,
        opacity: 0.97,
        bristles: 0.6,
        jitter_value: 0.08,
        jitter_hue: 0.25,
        jitter_sat: 0.1,
        impasto: 0.25,
        dry: 0.35,
        blur: 1.0,
        taper: 0.3,
        ..Brush::default()
    };
    let painting = ctx.paint(&src, brush_controls(ctx, brush), ctx.sub.tone, 610);
    let img = finish(ctx, &painting, 0.25, ground * 0.3, 0.0);
    let cw = p.pct("contour");
    if cw <= 0.0 {
        return img;
    }
    let lines = edges(&gaussian(&ctx.img.luma(), 2.0 * s), 2.5 * s, 9.0);
    let w = img.width;
    img.map_xy(|x, y, c| {
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        // abwechselnd ultramarin und zinnober, stellenweise unterbrochen
        let n = fbm(nx / 60.0, ny / 60.0, 2, ctx.seed(620));
        let lc = lerp3(
            [0.12, 0.18, 0.62],
            [0.8, 0.18, 0.1],
            smoothstep(0.4, 0.6, n),
        );
        let gap = smoothstep(0.35, 0.55, value(nx / 12.0, ny / 12.0, ctx.seed(621)));
        let l = smoothstep(0.3, 0.65, lines.data[y * w + x]) * gap;
        lerp3(c, lc, l * cw)
    })
}

/// Kürzeste Drehung von Farbton `a` nach `b` in Grad.
fn hue_shift(a: f32, b: f32) -> f32 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

// ---------------- Kubismus ----------------

pub fn cubism(ctx: &Ctx) -> Image {
    cubism_painted(ctx, facets(ctx))
}

pub const CUBISM_PARAMS: &[ParamSpec] = &[
    ParamSpec::pct("facets", "Facettengröße", 50.0, "Größe der Bildflächen"),
    ParamSpec::pct(
        "fracture",
        "Perspektivbruch",
        50.0,
        "Jede Facette zeigt das Motiv leicht versetzt",
    ),
    ParamSpec::pct(
        "shading",
        "Facettenschattierung",
        60.0,
        "Jede Fläche mit eigenem Licht",
    ),
    ParamSpec::pct(
        "lines",
        "Kanten",
        50.0,
        "Dunkle Linien an den Facettenkanten",
    ),
    ParamSpec::pct(
        "brushwork",
        "Pinselstruktur",
        50.0,
        "Sichtbare kurze Striche",
    ),
    ParamSpec::choice(
        "colors",
        "Farbigkeit",
        &["Analytisch (Erdtöne)", "Synthetisch (bunt)", "Bildfarben"],
        0,
        "Gedämpfte Erd- und Grautöne oder kräftige Flächen",
    ),
];

fn facets(ctx: &Ctx) -> Image {
    let (s, p) = (ctx.s, &ctx.p);
    let facets = p.pct("facets");
    let fracture = p.pct("fracture");
    let shading = p.pct("shading");
    let line_w = p.pct("lines");
    let colors = p.choice("colors");
    let seed = ctx.seed(700);
    let rnd = |id: u32, k: u32| (hash3(id, k, seed) & 0xffff) as f32 / 65535.0;
    let (rw, rh) = (ctx.img.width as f32 / s, ctx.img.height as f32 / s);
    // Detailmaß (Kantendichte): dort entstehen mehr Bruchkanten
    let e = edges(&gaussian(&ctx.img.luma(), 1.5 * s), 2.0 * s, 6.0);
    let e = gaussian(&e, 40.0 * s);
    let emax = e.data.iter().cloned().fold(1e-3, f32::max);
    // Bruchkanten: gerade Linien, die nur in einem Umkreis wirken.
    // [nx, ny, c, cx, cy, radius] in Referenzpixeln
    let count = (34.0 - facets * 22.0) as u32;
    let mut cuts: Vec<[f32; 6]> = Vec::new();
    let mut k = 0u32;
    while cuts.len() < count as usize && k < count * 20 {
        k += 1;
        let (px, py) = (rnd(k, 1) * rw, rnd(k, 2) * rh);
        let d = e.get((px * s) as isize, (py * s) as isize) / emax;
        if rnd(k, 3) > 0.25 + 0.75 * d {
            continue;
        }
        let a = rnd(k, 4) * std::f32::consts::PI;
        let (sn, cs) = a.sin_cos();
        let radius = (0.25 + rnd(k, 5) * 0.6) * rw.max(rh);
        cuts.push([cs, sn, px * cs + py * sn, px, py, radius]);
    }
    let blur = gaussian_rgb(ctx.img, 5.0 * s);
    ctx.img.map_xy(|x, y, _| {
        let (nx, ny) = (x as f32 / s, y as f32 / s);
        let mut id = 0x9e37u32;
        let mut shade = 0.0f32;
        let mut line = 0.0f32;
        for (i, c) in cuts.iter().enumerate() {
            let r = ((nx - c[3]).powi(2) + (ny - c[4]).powi(2)).sqrt();
            let reach = smoothstep(c[5], c[5] * 0.7, r);
            if reach <= 0.0 {
                continue;
            }
            let d = nx * c[0] + ny * c[1] - c[2];
            if d > 0.0 {
                id = hash3(id, i as u32, seed);
            }
            // jede Fläche dunkelt zur Kante hin ab und hellt auf der anderen Seite auf
            let side = if rnd(i as u32, 6) < 0.5 { d } else { -d };
            if side > 0.0 {
                shade -= (-side / 35.0).exp() * reach;
            } else {
                shade += 0.5 * (side / 25.0).exp() * reach;
            }
            let vis = smoothstep(0.35, 0.6, value(nx / 90.0, ny / 90.0, seed + i as u32));
            line = line.max(smoothstep(1.6, 0.5, d.abs()) * reach * vis);
        }
        // versetzte Ansicht je Fläche
        let ang = rnd(id, 7) * std::f32::consts::TAU;
        let off = fracture * 40.0 * rnd(id, 8) * s;
        let mut c = blur.sample(x as f32 + ang.cos() * off, y as f32 + ang.sin() * off);
        c = match colors {
            0 => {
                let e = palette(c, 3);
                saturate(lerp3(e, [luma(e); 3], 0.3), 0.75)
            }
            1 => {
                let mut hsv = rgb_to_hsv(c);
                hsv[0] = (hsv[0] / 45.0).round() * 45.0 + (rnd(id, 9) - 0.5) * 40.0;
                hsv[1] = (hsv[1] * 1.5 + 0.2).min(0.9);
                hsv[2] = (hsv[2] * 4.0).round() / 4.0 * 0.8 + 0.15;
                hsv_to_rgb(hsv)
            }
            _ => c,
        };
        // Flächen leicht vereinheitlichen
        let flat = 1.0 + (rnd(id, 10) - 0.5) * 0.25 * shading;
        let k = (flat + shade.clamp(-1.0, 1.0) * 0.45 * shading).clamp(0.35, 1.5);
        c = c.map(|v| v * k);
        clamp3(lerp3(c, c.map(|v| v * 0.25), line * line_w))
    })
}

fn cubism_painted(ctx: &Ctx, faceted: Image) -> Image {
    let p = &ctx.p;
    let bw = p.pct("brushwork");
    if bw <= 0.0 {
        return faceted;
    }
    let brush = Brush {
        radii: vec![5.0, 3.0],
        grid: 0.9,
        min_len: 1,
        max_len: 3,
        curvature: 0.0,
        angle_jitter: 0.5,
        threshold: 0.04,
        opacity: 0.92,
        bristles: 0.5,
        jitter_value: 0.06,
        jitter_hue: 0.03,
        jitter_sat: 0.05,
        impasto: 0.25,
        dry: 0.2,
        blur: 0.4,
        ..Brush::default()
    };
    let painting = ctx.paint(&faceted, brush, ctx.sub.tone, 710);
    let painted = finish(ctx, &painting, 0.25, 0.0, 0.0);
    Image {
        data: faceted
            .data
            .iter()
            .zip(&painted.data)
            .map(|(a, b)| lerp3(*a, *b, bw))
            .collect(),
        ..painted
    }
}
