// SPDX-License-Identifier: GPL-3.0-or-later
//! Schnelle Weichzeichner: Box-Filter mit gleitender Summe und eine
//! Gauß-Näherung aus drei Box-Durchläufen (Laufzeit unabhängig vom Radius).

use crate::buffer::{Image, Plane};
use rayon::prelude::*;

fn box_rows(src: &Plane, r: usize) -> Plane {
    let w = src.width;
    let mut out = vec![0.0f32; src.data.len()];
    if w == 0 {
        return Plane { data: out, ..*src };
    }
    let n = (2 * r + 1) as f64;
    out.par_chunks_mut(w)
        .zip(src.data.par_chunks(w))
        .for_each(|(dst, row)| {
            let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize] as f64;
            let mut acc: f64 = (-(r as isize)..=r as isize).map(at).sum();
            for (x, d) in dst.iter_mut().enumerate() {
                *d = (acc / n) as f32;
                let x = x as isize;
                acc += at(x + r as isize + 1) - at(x - r as isize);
            }
        });
    Plane {
        width: src.width,
        height: src.height,
        data: out,
    }
}

fn transpose(src: &Plane) -> Plane {
    let (w, h) = (src.width, src.height);
    let mut out = vec![0.0f32; src.data.len()];
    out.par_chunks_mut(h.max(1))
        .enumerate()
        .for_each(|(x, col)| {
            for (y, v) in col.iter_mut().enumerate() {
                *v = src.data[y * w + x];
            }
        });
    Plane {
        width: h,
        height: w,
        data: out,
    }
}

/// Mittelwert über ein (2r+1)×(2r+1)-Fenster.
pub fn box_blur(src: &Plane, r: usize) -> Plane {
    if r == 0 {
        return src.clone();
    }
    transpose(&box_rows(&transpose(&box_rows(src, r)), r))
}

/// Radien für drei Box-Filter, die zusammen einen Gauß mit `sigma` nähern.
fn gauss_box_radii(sigma: f32) -> [usize; 3] {
    let n = 3.0f32;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let wlf = wl as f32;
    let m_ideal =
        (12.0 * sigma * sigma - n * wlf * wlf - 4.0 * n * wlf - 3.0 * n) / (-4.0 * wlf - 4.0);
    let m = m_ideal.round() as i32;
    let mut radii = [0usize; 3];
    for (i, r) in radii.iter_mut().enumerate() {
        let size = if (i as i32) < m { wl } else { wu };
        *r = ((size - 1) / 2) as usize;
    }
    radii
}

/// Gauß-Weichzeichner (Näherung) für eine Ebene.
pub fn gaussian(src: &Plane, sigma: f32) -> Plane {
    if sigma < 0.35 {
        return src.clone();
    }
    let radii = gauss_box_radii(sigma);
    let mut p = src.clone();
    for r in radii {
        p = box_rows(&p, r);
    }
    p = transpose(&p);
    for r in radii {
        p = box_rows(&p, r);
    }
    transpose(&p)
}

/// Gauß-Weichzeichner für ein RGB-Bild.
pub fn gaussian_rgb(src: &Image, sigma: f32) -> Image {
    if sigma < 0.35 {
        return src.clone();
    }
    let r = gaussian(&src.channel(0), sigma);
    let g = gaussian(&src.channel(1), sigma);
    let b = gaussian(&src.channel(2), sigma);
    Image::from_planes(&r, &g, &b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_stays_constant() {
        let p = Plane::new(37, 23, 0.4);
        for v in gaussian(&p, 5.0)
            .data
            .iter()
            .chain(box_blur(&p, 3).data.iter())
        {
            assert!((v - 0.4).abs() < 1e-5);
        }
    }

    #[test]
    fn blur_preserves_mean_of_impulse_roughly() {
        let mut p = Plane::new(64, 64, 0.0);
        p.data[32 * 64 + 32] = 1.0;
        let b = gaussian(&p, 3.0);
        let sum: f32 = b.data.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "sum = {sum}");
        assert!(b.data[32 * 64 + 32] < 0.1);
    }
}
