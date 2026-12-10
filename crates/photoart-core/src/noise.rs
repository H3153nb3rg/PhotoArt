// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministisches Rauschen für Papier-, Leinwand- und Pinseltexturen.

#[inline]
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Wertrauschen in 0..1 mit weicher Interpolation.
pub fn value(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let (xi, yi) = (x0 as i32, y0 as i32);
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// Fraktales Rauschen (mehrere Oktaven), Ergebnis in 0..1.
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let (mut fx, mut fy) = (x, y);
    for o in 0..octaves {
        sum += amp * value(fx, fy, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        fx *= 2.03;
        fy *= 2.03;
    }
    sum / norm
}

/// Ganzzahliger Hash, z. B. als Zufallsquelle je Strich oder Zelle.
#[inline]
pub fn hash3(a: u32, b: u32, c: u32) -> u32 {
    let mut h =
        a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

/// Kleiner deterministischer Zufallsgenerator (xorshift).
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(hash3(seed, 0x51ed_270b, 0x2f1d_9a3c) | 1)
    }

    /// Gleichverteilt in 0..1.
    pub fn uniform(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16_777_216.0
    }

    /// Gleichverteilt in -0.5..0.5.
    pub fn centered(&mut self) -> f32 {
        self.uniform() - 0.5
    }
}

/// Zellrauschen (Worley): Abstand zum nächsten zufälligen Punkt, etwa 0..1.
/// `jitter` 0 ergibt ein regelmäßiges Gitter, 1 volle Zufälligkeit.
pub fn worley(x: f32, y: f32, jitter: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut best = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cy = yi + dy;
            let h = hash3(cx as u32, cy as u32, seed);
            let jx = (h & 0xffff) as f32 / 65535.0 - 0.5;
            let jy = (h >> 16) as f32 / 65535.0 - 0.5;
            // versetzte Reihen ergeben bei kleinem Jitter ein Wabenmuster
            let ox = if cy & 1 == 0 { 0.0 } else { 0.5 };
            let px = cx as f32 + 0.5 + ox * (1.0 - jitter) + jx * jitter;
            let py = cy as f32 + 0.5 + jy * jitter;
            let d = (px - x).powi(2) + (py - y).powi(2);
            best = best.min(d);
        }
    }
    best.sqrt()
}

/// Abstand zum nächsten und zweitnächsten Zellpunkt (F1, F2). `F2 - F1` ist
/// an Zellgrenzen nahe 0 und ergibt Risse oder Waben.
pub fn worley2(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2) = (f32::MAX, f32::MAX);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (xi + dx, yi + dy);
            let h = hash3(cx as u32, cy as u32, seed);
            let px = cx as f32 + (h & 0xffff) as f32 / 65535.0;
            let py = cy as f32 + (h >> 16) as f32 / 65535.0;
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

/// Nächster Zellpunkt eines Zellrauschens: Abstände F1, F2 sowie Position
/// und Kennung der nächsten Zelle.
pub struct Cell {
    pub f1: f32,
    pub f2: f32,
    pub cx: f32,
    pub cy: f32,
    pub id: u32,
}

pub fn worley_cell(x: f32, y: f32, seed: u32) -> Cell {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let mut best = Cell {
        f1: f32::MAX,
        f2: f32::MAX,
        cx: 0.0,
        cy: 0.0,
        id: 0,
    };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (gx, gy) = (xi + dx, yi + dy);
            let h = hash3(gx as u32, gy as u32, seed);
            let px = gx as f32 + 0.1 + 0.8 * (h & 0xffff) as f32 / 65535.0;
            let py = gy as f32 + 0.1 + 0.8 * (h >> 16) as f32 / 65535.0;
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < best.f1 {
                best.f2 = best.f1;
                best.f1 = d;
                best.cx = px;
                best.cy = py;
                best.id = h;
            } else if d < best.f2 {
                best.f2 = d;
            }
        }
    }
    best
}
