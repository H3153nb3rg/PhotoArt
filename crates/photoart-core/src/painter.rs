// SPDX-License-Identifier: GPL-3.0-or-later
//! Pinselstrich-Maler (nach Hertzmanns "Painterly Rendering with Curved
//! Brush Strokes"): Das Bild wird in Schichten von groben zu feinen Pinseln
//! gemalt. Striche folgen dem Richtungsfeld, feinere Schichten malen nur
//! dort, wo das Bild noch zu stark von der Vorlage abweicht.
//!
//! Die Striche werden auf einer Analysefassung (lange Kante höchstens
//! [`ANALYSIS_EDGE`]) geplant und in Referenzkoordinaten gespeichert. So
//! entstehen in Vorschau und Export dieselben Striche, nur schärfer gerastert.

use crate::blur::gaussian_rgb;
use crate::buffer::{clamp3, lerp, lerp3, saturate, smoothstep, Image, Plane};
use crate::color::hue_rotate;
use crate::field::{Direction, Field};
use crate::noise::{hash3, value, Rng};
use rayon::prelude::*;

pub const ANALYSIS_EDGE: usize = 1600;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Shape {
    /// Runder Pinsel mit Borstenspuren
    Round,
    /// Einzelne Tupfen ohne Strichverlauf
    Dot,
    /// Malmesser: flach, scharfkantig, verschmiert die nasse Farbe
    Knife,
}

/// Pinsel- und Malweise.
#[derive(Clone, Debug)]
pub struct Brush {
    /// Pinselradien in Referenzpixeln, grob nach fein
    pub radii: Vec<f32>,
    /// Abstand der Startpunkte relativ zum Radius
    pub grid: f32,
    pub min_len: usize,
    pub max_len: usize,
    /// 0 = gerade Striche, 1 = folgt dem Richtungsfeld vollständig
    pub curvature: f32,
    /// Farbabweichung, ab der eine feinere Schicht nachmalt
    pub threshold: f32,
    pub opacity: f32,
    /// Sichtbarkeit der Borsten 0..1
    pub bristles: f32,
    /// Zufällige Abweichung je Strich: Helligkeit, Farbton (Bogenmaß), Sättigung
    pub jitter_value: f32,
    pub jitter_hue: f32,
    pub jitter_sat: f32,
    pub shape: Shape,
    /// Farbdicke für das Relief 0..1
    pub impasto: f32,
    /// Weichzeichnung der Vorlage je Schicht, relativ zum Radius
    pub blur: f32,
    /// Trockener Pinsel: Strichenden reißen auf
    pub dry: f32,
    /// Pinselführung
    pub direction: Direction,
    /// Zufällige Drehung je Strich (Bogenmaß)
    pub angle_jitter: f32,
    /// Glättung des Richtungsfelds in Referenzpixeln (größer = ruhigere Bögen)
    pub field_rho: f32,
    /// Nass-in-Nass: der Pinsel nimmt Farbe vom Bild auf und verstreicht sie (0..1)
    pub mix: f32,
    /// Zweifarbig geladener Pinsel: Farbe wechselt längs des Strichs (0..1)
    pub load: f32,
    /// Farbstruktur: ungemischte Farbschlieren längs der Borsten (0..1)
    pub streaks: f32,
    /// Strich wird zu den Enden schmaler (0..1)
    pub taper: f32,
    /// Eigenwilligkeit: unregelmäßigere Striche (0..1)
    pub chaos: f32,
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            radii: vec![8.0, 4.0, 2.0],
            grid: 1.0,
            min_len: 2,
            max_len: 10,
            curvature: 0.8,
            threshold: 0.06,
            opacity: 0.95,
            bristles: 0.6,
            jitter_value: 0.06,
            jitter_hue: 0.05,
            jitter_sat: 0.1,
            shape: Shape::Round,
            impasto: 0.5,
            blur: 0.8,
            dry: 0.3,
            direction: Direction::Form,
            angle_jitter: 0.15,
            field_rho: 5.0,
            mix: 0.0,
            load: 0.0,
            streaks: 0.0,
            taper: 0.0,
            chaos: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
struct Stroke {
    /// Punkte in Referenzpixeln
    pts: Vec<[f32; 2]>,
    /// Radius in Referenzpixeln
    r: f32,
    color: [f32; 3],
    /// Zweitfarbe (vom Strichende) für Ladung und Schlieren
    color2: [f32; 3],
    seed: u32,
}

/// Ergebnis: Farbe, Farbdicke (für Relief) und Deckung.
#[derive(Clone, Debug)]
pub struct Painting {
    pub color: Image,
    pub height: Plane,
    pub cover: Plane,
}

impl Painting {
    fn new(w: usize, h: usize, ground: [f32; 3]) -> Self {
        Painting {
            color: Image::new(w, h, ground),
            height: Plane::new(w, h, 0.0),
            cover: Plane::new(w, h, 0.0),
        }
    }

    /// Helligkeitsfaktor durch das Farbrelief bei Streiflicht von oben links.
    pub fn shade(&self, x: usize, y: usize, scale: f32, strength: f32) -> f32 {
        let (xi, yi) = (x as isize, y as isize);
        let h = &self.height;
        let gx = (h.get(xi + 1, yi) - h.get(xi - 1, yi)) * 0.5 * scale;
        let gy = (h.get(xi, yi + 1) - h.get(xi, yi - 1)) * 0.5 * scale;
        (1.0 + strength * 2.4 * (gx * 0.7 + gy * 0.7)).clamp(0.55, 1.45)
    }

    /// Glanzlicht auf nasser bzw. gefirnisster Farbe (0..1).
    pub fn gloss(&self, x: usize, y: usize, scale: f32, strength: f32) -> f32 {
        let (xi, yi) = (x as isize, y as isize);
        let h = &self.height;
        let k = 2.4 * scale * strength;
        let gx = (h.get(xi + 1, yi) - h.get(xi - 1, yi)) * 0.5 * k;
        let gy = (h.get(xi, yi + 1) - h.get(xi, yi - 1)) * 0.5 * k;
        // Halbvektor zwischen Licht (oben links) und Betrachter
        const H: [f32; 3] = [-0.27, -0.27, 0.924];
        let n = (gx * gx + gy * gy + 1.0).sqrt();
        let d = ((-gx * H[0] - gy * H[1] + H[2]) / n).max(0.0);
        let flat = H[2].powi(40);
        ((d.powi(40) - flat) / (1.0 - flat)).max(0.0)
    }
}

/// Malt `src` mit dem Pinsel `brush` auf einen Grund der Farbe `ground`.
pub fn paint(src: &Image, brush: &Brush, ground: [f32; 3], seed: u32) -> Painting {
    let analysis = if src.width.max(src.height) > ANALYSIS_EDGE {
        src.fit_within(ANALYSIS_EDGE)
    } else {
        src.clone()
    };
    let sa = analysis.scale();
    let field = Field::directed(
        &analysis,
        brush.direction,
        1.5,
        brush.field_rho,
        brush.chaos * 0.6,
        seed,
    );
    let mut canvas = Painting::new(analysis.width, analysis.height, ground);
    let mut all: Vec<Stroke> = Vec::new();
    for (layer, &r_ref) in brush.radii.iter().enumerate() {
        let r = (r_ref * sa).max(0.6);
        let reference = gaussian_rgb(&analysis, r * brush.blur);
        let strokes = plan_layer(
            &analysis, &reference, &canvas, &field, brush, layer, r_ref, sa, seed,
        );
        rasterize(&mut canvas, &strokes, sa, brush);
        all.extend(strokes);
    }
    if analysis.width == src.width && analysis.height == src.height {
        return canvas;
    }
    let mut target = Painting::new(src.width, src.height, ground);
    rasterize(&mut target, &all, src.scale(), brush);
    target
}

fn diff(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()) / 3.0
}

#[allow(clippy::too_many_arguments)]
fn plan_layer(
    analysis: &Image,
    reference: &Image,
    canvas: &Painting,
    field: &Field,
    brush: &Brush,
    layer: usize,
    r_ref: f32,
    sa: f32,
    seed: u32,
) -> Vec<Stroke> {
    let (w, h) = (analysis.width as f32, analysis.height as f32);
    let r = (r_ref * sa).max(0.6);
    let step = (r * brush.grid).max(1.0);
    let cols = (w / step).ceil() as usize;
    let rows = (h / step).ceil() as usize;
    let mut strokes: Vec<(u32, Stroke)> = (0..cols * rows)
        .into_par_iter()
        .filter_map(|cell| {
            let (cx, cy) = (cell % cols, cell / cols);
            let cell_seed = hash3(seed.wrapping_add(layer as u32 * 7919), cx as u32, cy as u32);
            let mut rng = Rng::new(cell_seed);
            let mut p = [
                (cx as f32 + 0.5 + rng.centered()) * step,
                (cy as f32 + 0.5 + rng.centered()) * step,
            ];
            p[0] = p[0].clamp(0.0, w - 1.0);
            p[1] = p[1].clamp(0.0, h - 1.0);
            if layer > 0 {
                // mittlerer Fehler in der Zelle
                let mut e = 0.0;
                for (ox, oy) in [
                    (0.0, 0.0),
                    (-0.35, -0.35),
                    (0.35, -0.35),
                    (-0.35, 0.35),
                    (0.35, 0.35),
                ] {
                    let (x, y) = (p[0] + ox * step, p[1] + oy * step);
                    e += diff(canvas.color.sample(x, y), reference.sample(x, y));
                }
                if e / 5.0 < brush.threshold {
                    return None;
                }
            }
            // Farbe mit zufälliger Abweichung je Strich
            let chaos = brush.chaos;
            let jh = brush.jitter_hue * (1.0 + chaos) * rng.centered() * 2.0;
            let js = 1.0 + brush.jitter_sat * (1.0 + chaos) * rng.centered() * 2.0;
            let jv = 1.0 + brush.jitter_value * (1.0 + chaos) * rng.centered() * 2.0;
            let jitter = |c: [f32; 3]| clamp3(saturate(hue_rotate(c, jh), js).map(|v| v * jv));
            let color = jitter(reference.sample(p[0], p[1]));

            let mut pts = vec![p];
            if brush.shape != Shape::Dot && brush.max_len > 0 {
                let rot = (brush.angle_jitter + chaos * 0.6) * rng.centered() * 2.0;
                let (rs, rc) = rot.sin_cos();
                let turn = |d: [f32; 2]| [d[0] * rc - d[1] * rs, d[0] * rs + d[1] * rc];
                let mut dir = turn(field.at(p[0], p[1]));
                if rng.uniform() < 0.5 {
                    dir = [-dir[0], -dir[1]];
                }
                let spread = 0.5 + chaos * 0.4;
                let len_cap = brush.min_len
                    + ((brush.max_len - brush.min_len) as f32
                        * (1.0 - spread + rng.uniform() * spread)) as usize;
                for i in 1..=len_cap {
                    let q = [p[0] + dir[0] * r, p[1] + dir[1] * r];
                    if q[0] < 0.0 || q[1] < 0.0 || q[0] > w - 1.0 || q[1] > h - 1.0 {
                        break;
                    }
                    let refc = reference.sample(q[0], q[1]);
                    if i > brush.min_len
                        && diff(refc, color) > diff(refc, canvas.color.sample(q[0], q[1])) + 0.02
                    {
                        break;
                    }
                    pts.push(q);
                    p = q;
                    let mut t = turn(field.at(p[0], p[1]));
                    if t[0] * dir[0] + t[1] * dir[1] < 0.0 {
                        t = [-t[0], -t[1]];
                    }
                    // eigenwillige Hand: kleine Richtungsfehler je Schritt
                    let wob = chaos * 0.35 * rng.centered();
                    let t = [t[0] - t[1] * wob, t[1] + t[0] * wob];
                    let nd = [
                        lerp(dir[0], t[0], brush.curvature),
                        lerp(dir[1], t[1], brush.curvature),
                    ];
                    let n = (nd[0] * nd[0] + nd[1] * nd[1]).sqrt().max(1e-6);
                    dir = [nd[0] / n, nd[1] / n];
                }
            }
            // Zweitfarbe: Farbe am Strichende, etwas verschoben, damit Schlieren sichtbar werden
            let end = *pts.last().unwrap();
            let v2 = 1.0 + 0.12 * rng.centered() * 2.0;
            let color2 = clamp3(
                hue_rotate(
                    jitter(reference.sample(end[0], end[1])),
                    0.2 * rng.centered(),
                )
                .map(|v| v * v2),
            );
            let jr = 1.0 + (0.25 + chaos * 0.35) * rng.centered();
            let pts = pts.into_iter().map(|q| [q[0] / sa, q[1] / sa]).collect();
            Some((
                cell_seed,
                Stroke {
                    pts,
                    r: r_ref * jr,
                    color,
                    color2,
                    seed: cell_seed,
                },
            ))
        })
        .collect();
    // zufällige Malreihenfolge innerhalb der Schicht
    strokes.sort_by_key(|(k, _)| hash3(*k, 17, 3));
    strokes.into_iter().map(|(_, s)| s).collect()
}

const BAND: usize = 64;

fn rasterize(p: &mut Painting, strokes: &[Stroke], s: f32, brush: &Brush) {
    let (w, h) = (p.color.width, p.color.height);
    let bands = h.div_ceil(BAND);
    let mut lists: Vec<Vec<usize>> = vec![Vec::new(); bands];
    for (i, st) in strokes.iter().enumerate() {
        let r = st.r * s + 2.0;
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        for q in &st.pts {
            y0 = y0.min(q[1] * s - r);
            y1 = y1.max(q[1] * s + r);
        }
        let b0 = (y0.max(0.0) as usize / BAND).min(bands - 1);
        let b1 = (y1.max(0.0) as usize / BAND).min(bands - 1);
        for list in &mut lists[b0..=b1] {
            list.push(i);
        }
    }
    p.color
        .data
        .par_chunks_mut(w * BAND)
        .zip(p.height.data.par_chunks_mut(w * BAND))
        .zip(p.cover.data.par_chunks_mut(w * BAND))
        .enumerate()
        .for_each(|(b, ((col, hgt), cov))| {
            let y0 = b * BAND;
            let bh = col.len() / w;
            for &i in &lists[b] {
                draw(col, hgt, cov, w, y0, bh, &strokes[i], s, brush);
            }
        });
    let _ = h;
}

#[allow(clippy::too_many_arguments)]
fn draw(
    col: &mut [[f32; 3]],
    hgt: &mut [f32],
    cov: &mut [f32],
    w: usize,
    y0: usize,
    bh: usize,
    st: &Stroke,
    s: f32,
    brush: &Brush,
) {
    let r = (st.r * s).max(0.5);
    let pts: Vec<[f32; 2]> = st.pts.iter().map(|q| [q[0] * s, q[1] * s]).collect();
    let pad = r + 1.5;
    let (mut bx0, mut by0, mut bx1, mut by1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for q in &pts {
        bx0 = bx0.min(q[0] - pad);
        by0 = by0.min(q[1] - pad);
        bx1 = bx1.max(q[0] + pad);
        by1 = by1.max(q[1] + pad);
    }
    let x0 = bx0.max(0.0) as usize;
    let x1 = (bx1.ceil().max(0.0) as usize).min(w);
    let ya = (by0.max(y0 as f32) as usize).max(y0);
    let yb = (by1.ceil().max(0.0) as usize).min(y0 + bh);
    if x0 >= x1 || ya >= yb {
        return;
    }
    let lw = x1 - x0;
    let lh = yb - ya;
    // je Pixel: Deckung, Querlage (-1..1), Längsposition (Pixel)
    let mut buf = vec![(0.0f32, 0.0f32, 0.0f32); lw * lh];
    let knife = brush.shape == Shape::Knife;
    // Malmesser hat scharfe Kanten
    let edge = if knife { 0.45f32 } else { 0.8f32 };
    let mut total = 0.0f32;
    if pts.len() == 1 {
        let c = pts[0];
        let ang = (st.seed % 628) as f32 / 100.0;
        let (sn, cs) = ang.sin_cos();
        for ly in 0..lh {
            for lx in 0..lw {
                let dx = (x0 + lx) as f32 + 0.5 - c[0];
                let dy = (ya + ly) as f32 + 0.5 - c[1];
                let d = (dx * dx + dy * dy).sqrt();
                let a = smoothstep(r + edge, r - edge, d);
                if a > 0.0 {
                    buf[ly * lw + lx] =
                        (a, (dx * cs + dy * sn) / r, (-dx * sn + dy * cs + r) * 0.5);
                }
            }
        }
        total = r;
    } else {
        let nseg = pts.len() - 1;
        for (k, seg) in pts.windows(2).enumerate() {
            let (a, b) = (seg[0], seg[1]);
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = (dx * dx + dy * dy).sqrt().max(1e-4);
            let (ux, uy) = (dx / len, dy / len);
            let sx0 = ((a[0].min(b[0]) - pad).max(x0 as f32)) as usize;
            let sx1 = ((a[0].max(b[0]) + pad).ceil() as usize).min(x1);
            let sy0 = ((a[1].min(b[1]) - pad).max(ya as f32)) as usize;
            let sy1 = ((a[1].max(b[1]) + pad).ceil() as usize).min(yb);
            for y in sy0..sy1 {
                for x in sx0..sx1 {
                    let px = x as f32 + 0.5 - a[0];
                    let py = y as f32 + 0.5 - a[1];
                    let t_raw = px * ux + py * uy;
                    let t = t_raw.clamp(0.0, len);
                    let ax = px - ux * t;
                    let ay = py - uy * t;
                    let across = ux * ay - uy * ax;
                    let mut d = (ax * ax + ay * ay).sqrt();
                    if knife {
                        // gerade Kante an Anfang und Ende des Messerzugs
                        let over = if k == 0 && t_raw < 0.0 {
                            -t_raw
                        } else if k == nseg - 1 && t_raw > len {
                            t_raw - len
                        } else {
                            0.0
                        };
                        if over > 0.0 {
                            d = across.abs().max(over * 3.0 + r * 0.5);
                        }
                    }
                    let alpha = smoothstep(r + edge, r - edge, d);
                    let e = &mut buf[(y - ya) * lw + (x - x0)];
                    if alpha > e.0 {
                        *e = (alpha, across / r, total + t);
                    }
                }
            }
            total += len;
        }
    }
    let total = total.max(1.0);
    let seed_off = (st.seed % 997) as f32 * 3.1;
    let streak_seed = st.seed ^ 0x5bd1;
    for ly in 0..lh {
        for lx in 0..lw {
            let (mut alpha, mut across, along) = buf[ly * lw + lx];
            if alpha <= 0.0 {
                continue;
            }
            let along_ref = along / s;
            let u = along / total;
            // Verjüngung zu den Enden
            if brush.taper > 0.0 && st.pts.len() > 1 {
                let wf = 1.0
                    - brush.taper
                        * (0.55 * smoothstep(0.6, 1.0, u) + 0.35 * smoothstep(0.15, 0.0, u));
                let d = across.abs() * r;
                alpha = alpha.min(smoothstep(r * wf + edge, r * wf - edge, d));
                across /= wf.max(0.2);
                if alpha <= 0.0 {
                    continue;
                }
            }
            // Borsten: Streifen längs zum Strich
            let bt = value(across * st.r * 0.55 + seed_off, along_ref * 0.05, st.seed);
            let mut a = alpha * brush.opacity;
            if knife {
                // Messer setzt auf Erhebungen auf und lässt Lücken in Zugrichtung
                let skip = value(along_ref * 0.04 + seed_off, across * 1.5, st.seed);
                a *= 1.0 - brush.dry * smoothstep(0.55, 0.85, skip) * smoothstep(0.2, 0.9, u);
            } else {
                a *= 1.0 - brush.bristles * 0.75 * smoothstep(0.55, 0.9, 1.0 - bt);
                // trockener Pinsel: zum Ende hin reißt der Strich auf
                if brush.dry > 0.0 {
                    let gap = smoothstep(0.35, 0.75, 1.0 - bt + (u - 0.6) * brush.dry);
                    a *= 1.0 - brush.dry * gap * smoothstep(0.3, 1.0, u);
                }
            }
            if a <= 0.0 {
                continue;
            }
            let i = (ya - y0 + ly) * w + (x0 + lx);
            // Farbe: Ladung wechselt längs des Strichs zur Zweitfarbe
            let mut c = lerp3(st.color, st.color2, brush.load * smoothstep(0.1, 1.0, u));
            if brush.streaks > 0.0 {
                // ungemischte Schlieren der Zweitfarbe und hell/dunkle Bahnen längs der Borsten
                let sv = value(
                    across * st.r * 0.2 + seed_off * 1.7,
                    along_ref * 0.01,
                    streak_seed,
                );
                let sw = value(
                    across * st.r * 0.45 - seed_off,
                    along_ref * 0.02,
                    streak_seed + 1,
                );
                c = lerp3(c, st.color2, brush.streaks * smoothstep(0.5, 0.8, sv));
                let k = 1.0 + (sw - 0.5) * 0.45 * brush.streaks;
                c = c.map(|v| v * k);
            }
            if brush.mix > 0.0 {
                // Nass-in-Nass: verstreicht die Farbe darunter, mehr zum Strichende
                let pick = brush.mix * (0.2 + 0.6 * u) * (0.55 + 0.45 * bt);
                c = lerp3(c, col[i], pick * cov[i]);
            }
            let tint = 1.0 + (bt - 0.5) * 0.14 * brush.bristles;
            let c = clamp3(c.map(|v| v * tint));
            col[i] = lerp3(col[i], c, a);
            // Relief: Borstenrillen, Randwülste, Farbanhäufung am Strichende
            let thick = if knife {
                // Farbe wird zur Seite und ans Ende geschoben, die Fläche bleibt glatt
                let ridge =
                    0.6 * smoothstep(0.82, 1.0, across) + 0.2 * smoothstep(0.85, 1.0, -across);
                let scrape = 0.15 * (value(along_ref * 0.02, across * 2.0, st.seed) - 0.5);
                brush.impasto * (0.55 + ridge + scrape + 0.4 * smoothstep(0.88, 1.0, u))
            } else {
                let ridge = 0.35 * smoothstep(0.55, 0.95, across.abs());
                let blob = 0.45 * smoothstep(0.82, 1.0, u) + 0.2 * smoothstep(0.12, 0.0, u);
                brush.impasto * ((0.5 + 0.5 * bt) * (1.0 - 0.4 * across * across) + ridge + blob)
            };
            // Farbe türmt sich auf vorhandener Farbe auf
            hgt[i] = hgt[i] * (1.0 - 0.55 * a) + thick * a;
            cov[i] = cov[i] + a * (1.0 - cov[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painting_covers_canvas_and_follows_colors() {
        let mut img = Image::new(160, 120, [0.2, 0.4, 0.8]);
        for y in 0..120 {
            for x in 80..160 {
                img.data[y * 160 + x] = [0.9, 0.8, 0.1];
            }
        }
        let p = paint(&img, &Brush::default(), [1.0, 1.0, 1.0], 1);
        let mean_cover = p.cover.data.iter().sum::<f32>() / p.cover.data.len() as f32;
        assert!(mean_cover > 0.8, "Deckung {mean_cover}");
        // links überwiegend blau, rechts gelb
        let l = p.color.data[60 * 160 + 20];
        let r = p.color.data[60 * 160 + 140];
        assert!(l[2] > l[0] && r[0] > r[2], "{l:?} {r:?}");
    }
}
