// SPDX-License-Identifier: GPL-3.0-or-later
//! Richtungsfeld aus dem Strukturtensor: Striche und Schraffuren folgen den
//! Konturen. Dazu Linienintegral-Faltung (LIC) für Strichtexturen.

use crate::blur::gaussian;
use crate::buffer::{Image, Plane};
use crate::noise::{fbm, value};
use rayon::prelude::*;
use std::f32::consts::{FRAC_PI_4, PI};

/// Strich- bzw. Pinselführung.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Direction {
    /// Folgt den Konturen des Motivs
    Form,
    /// Überall derselbe Winkel (Grad, gegen den Uhrzeigersinn, 0 = waagrecht)
    Fixed(f32),
    /// Folgt der Form, in ruhigen Flächen und schwach auch sonst zum Winkel geneigt
    FormAngle(f32),
    /// Kreise um die Bildmitte
    Circular,
    /// Strahlen aus der Bildmitte
    Radial,
    /// Große, fließende Wirbel
    Swirl,
    /// Kleinteilig wechselnde Richtungen
    Chaotic,
}

/// Auswahl für Malstile (Index = [`Direction::from_choice`]).
pub const DIRECTIONS: &[&str] = &[
    "Folgt der Form",
    "Fester Winkel",
    "Form + Winkel",
    "Kreisend",
    "Strahlenförmig",
    "Wirbel",
    "Chaotisch",
];

impl Direction {
    pub fn from_choice(choice: usize, angle_deg: f32) -> Direction {
        match choice {
            1 => Direction::Fixed(angle_deg),
            2 => Direction::FormAngle(angle_deg),
            3 => Direction::Circular,
            4 => Direction::Radial,
            5 => Direction::Swirl,
            6 => Direction::Chaotic,
            _ => Direction::Form,
        }
    }
}

/// Einheitsvektoren entlang der Konturen und deren Ausprägung (0..1).
#[derive(Clone, Debug)]
pub struct Field {
    pub width: usize,
    pub height: usize,
    pub dir: Vec<[f32; 2]>,
    pub coherence: Vec<f32>,
}

impl Field {
    /// Richtungsfeld eines Bildes. `sigma` und `rho` in Referenzpixeln.
    /// In strukturarmen Bereichen wird zu `fallback` (Bogenmaß) übergeblendet.
    pub fn from_image(img: &Image, sigma: f32, rho: f32, fallback: f32) -> Field {
        let s = img.scale();
        let l = gaussian(&img.luma(), sigma * s);
        let (w, h) = (l.width, l.height);
        let mut gx = Plane::new(w, h, 0.0);
        let mut gy = Plane::new(w, h, 0.0);
        gx.data
            .par_iter_mut()
            .zip(gy.data.par_iter_mut())
            .enumerate()
            .for_each(|(i, (a, b))| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                // auf Referenzpixel normiert, damit die Schwelle auflösungsunabhängig ist
                *a = (l.get(x + 1, y) - l.get(x - 1, y)) * 0.5 * s;
                *b = (l.get(x, y + 1) - l.get(x, y - 1)) * 0.5 * s;
            });
        let jxx = gaussian(
            &Plane {
                data: gx.data.iter().map(|v| v * v).collect(),
                ..gx.clone()
            },
            rho * s,
        );
        let jyy = gaussian(
            &Plane {
                data: gy.data.iter().map(|v| v * v).collect(),
                ..gy.clone()
            },
            rho * s,
        );
        let jxy = gaussian(
            &Plane {
                data: gx.data.iter().zip(&gy.data).map(|(a, b)| a * b).collect(),
                ..gx.clone()
            },
            rho * s,
        );
        let (fc, fs) = ((2.0 * fallback).cos(), (2.0 * fallback).sin());
        let (dir, coherence): (Vec<[f32; 2]>, Vec<f32>) = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (a, b, c) = (jxx.data[i], jxy.data[i], jyy.data[i]);
                let tr = a + c;
                let diff = ((a - c).powi(2) + 4.0 * b * b).sqrt();
                let coh = if tr > 1e-9 { (diff / tr).powi(2) } else { 0.0 };
                let strength = (tr * 4000.0).min(1.0) * coh;
                // doppelter Winkel: Gradientenrichtung, Kontur steht senkrecht dazu
                let (c2, s2) = if diff > 1e-12 {
                    ((a - c) / diff, 2.0 * b / diff)
                } else {
                    (1.0, 0.0)
                };
                // Kontur = Gradient um 90° gedreht => doppelter Winkel + 180°
                let (tc, ts) = (-c2, -s2);
                let vx = tc * strength + fc * (1.0 - strength);
                let vy = ts * strength + fs * (1.0 - strength);
                let ang = 0.5 * vy.atan2(vx);
                ([ang.cos(), ang.sin()], strength)
            })
            .unzip();
        Field {
            width: w,
            height: h,
            dir,
            coherence,
        }
    }

    /// Richtungsfeld nach gewählter Strichführung. `wobble` (0..1) dreht die
    /// Richtungen zusätzlich großräumig zufällig, `seed` wählt die Variante.
    pub fn directed(
        img: &Image,
        dir: Direction,
        sigma: f32,
        rho: f32,
        wobble: f32,
        seed: u32,
    ) -> Field {
        let (w, h) = (img.width, img.height);
        let s = img.scale();
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        // Bildwinkel (gegen den Uhrzeigersinn) → Feldwinkel (y nach unten)
        let rad = |deg: f32| -deg.to_radians();
        let mut field = match dir {
            Direction::Form => Field::from_image(img, sigma, rho, -FRAC_PI_4),
            Direction::FormAngle(a) => {
                let f = Field::from_image(img, sigma, rho, rad(a));
                f.bent_towards(rad(a), 0.35)
            }
            Direction::Fixed(a) => Field::constant(w, h, rad(a)),
            _ => {
                let dirs = (0..w * h)
                    .into_par_iter()
                    .map(|i| {
                        let (x, y) = ((i % w) as f32, (i / w) as f32);
                        let (dx, dy) = (x - cx, y - cy);
                        let ang = match dir {
                            Direction::Circular => dy.atan2(dx) + PI * 0.5,
                            Direction::Radial => dy.atan2(dx),
                            Direction::Swirl => {
                                (fbm(x / s / 220.0, y / s / 220.0, 3, seed) - 0.5) * 4.0 * PI
                            }
                            _ => (value(x / s / 28.0, y / s / 28.0, seed) - 0.5) * 4.0 * PI,
                        };
                        [ang.cos(), ang.sin()]
                    })
                    .collect();
                Field {
                    width: w,
                    height: h,
                    dir: dirs,
                    coherence: vec![0.5; w * h],
                }
            }
        };
        if wobble > 0.0 {
            field = field.wobbled(wobble, s, seed ^ 0x9e37);
        }
        field
    }

    /// Neigt alle Richtungen um den Anteil `k` (0..1) zum Winkel `angle`.
    pub fn bent_towards(&self, angle: f32, k: f32) -> Field {
        let (fc, fs) = ((2.0 * angle).cos(), (2.0 * angle).sin());
        let dir = self
            .dir
            .par_iter()
            .zip(&self.coherence)
            .map(|(d, &coh)| {
                let a2 = 2.0 * d[1].atan2(d[0]);
                let kk = k * (1.0 - coh * 0.5);
                let vx = a2.cos() * (1.0 - kk) + fc * kk;
                let vy = a2.sin() * (1.0 - kk) + fs * kk;
                let a = 0.5 * vy.atan2(vx);
                [a.cos(), a.sin()]
            })
            .collect();
        Field {
            dir,
            ..self.clone()
        }
    }

    /// Großräumige, zufällige Verdrehung um bis zu ±`amount`·70°.
    pub fn wobbled(&self, amount: f32, s: f32, seed: u32) -> Field {
        let w = self.width;
        let dir = self
            .dir
            .par_iter()
            .enumerate()
            .map(|(i, d)| {
                let (x, y) = ((i % w) as f32 / s, (i / w) as f32 / s);
                let r = (fbm(x / 70.0, y / 70.0, 3, seed) - 0.5) * 2.4 * amount;
                let (sn, cs) = r.sin_cos();
                [d[0] * cs - d[1] * sn, d[0] * sn + d[1] * cs]
            })
            .collect();
        Field {
            dir,
            ..self.clone()
        }
    }

    /// Überall dieselbe Richtung.
    pub fn constant(width: usize, height: usize, angle: f32) -> Field {
        Field {
            width,
            height,
            dir: vec![[angle.cos(), angle.sin()]; width * height],
            coherence: vec![0.0; width * height],
        }
    }

    #[inline]
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let xi = (x.round() as isize).clamp(0, self.width as isize - 1) as usize;
        let yi = (y.round() as isize).clamp(0, self.height as isize - 1) as usize;
        self.dir[yi * self.width + xi]
    }

    /// Dreht alle Richtungen um `angle` (z. B. 90° für Kreuzschraffur).
    pub fn rotated(&self, angle: f32) -> Field {
        let (s, c) = angle.sin_cos();
        Field {
            dir: self
                .dir
                .par_iter()
                .map(|d| [d[0] * c - d[1] * s, d[0] * s + d[1] * c])
                .collect(),
            ..self.clone()
        }
    }
}

/// Linienintegral-Faltung: Rauschen wird entlang des Feldes verschmiert und
/// ergibt Strichtexturen. `length` und `grain` in Referenzpixeln.
/// Ergebnis: Mittel 0.5, ungefähr 0..1.
pub fn lic(field: &Field, scale: f32, length: f32, grain: f32, seed: u32) -> Plane {
    let (w, h) = (field.width, field.height);
    let steps = length.max(1.0).round() as i32;
    let step_px = scale;
    let data: Vec<f32> = (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x0, y0) = ((i % w) as f32, (i / w) as f32);
            let noise = |x: f32, y: f32| value(x / scale / grain, y / scale / grain, seed);
            let mut sum = noise(x0, y0);
            let mut n = 1.0;
            for sign in [1.0f32, -1.0] {
                let (mut x, mut y) = (x0, y0);
                let mut prev = field.at(x, y).map(|v| v * sign);
                for k in 1..=steps {
                    let mut d = field.at(x, y);
                    if d[0] * prev[0] + d[1] * prev[1] < 0.0 {
                        d = [-d[0], -d[1]];
                    }
                    prev = d;
                    x += d[0] * step_px;
                    y += d[1] * step_px;
                    if x < 0.0 || y < 0.0 || x > (w - 1) as f32 || y > (h - 1) as f32 {
                        break;
                    }
                    let wgt = 1.0 - k as f32 / (steps + 1) as f32;
                    sum += noise(x, y) * wgt;
                    n += wgt;
                }
            }
            sum / n
        })
        .collect();
    // Verschmieren senkt den Kontrast: auf Mittel 0.5 und feste Streuung normieren
    let mut p = Plane {
        width: w,
        height: h,
        data,
    };
    normalize(&mut p, 0.2);
    p
}

/// Normiert eine Ebene auf Mittel 0.5 und Standardabweichung `sd`, begrenzt auf 0..1.
pub fn normalize(p: &mut Plane, sd: f32) {
    let n = p.data.len().max(1) as f32;
    let mean = p.data.iter().sum::<f32>() / n;
    let var = p.data.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
    let k = sd / var.sqrt().max(1e-5);
    p.data
        .par_iter_mut()
        .for_each(|v| *v = (0.5 + (*v - mean) * k).clamp(0.0, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_point_where_expected() {
        let img = Image::new(100, 80, [0.5; 3]);
        let f = Field::directed(&img, Direction::Fixed(90.0), 1.0, 2.0, 0.0, 1);
        let d = f.at(10.0, 10.0);
        assert!(d[0].abs() < 1e-4 && (d[1] + 1.0).abs() < 1e-4, "{d:?}");
        let f = Field::directed(&img, Direction::Radial, 1.0, 2.0, 0.0, 1);
        let d = f.at(90.0, 40.0);
        assert!(d[0] > 0.99, "{d:?}");
        let f = Field::directed(&img, Direction::Circular, 1.0, 2.0, 0.0, 1);
        let d = f.at(90.0, 40.0);
        assert!(d[1].abs() > 0.99, "{d:?}");
        for dir in (0..DIRECTIONS.len()).map(|c| Direction::from_choice(c, 30.0)) {
            let f = Field::directed(&img, dir, 1.0, 2.0, 0.7, 3);
            assert!(f
                .dir
                .iter()
                .all(|d| ((d[0] * d[0] + d[1] * d[1]) - 1.0).abs() < 1e-3));
        }
    }
}
