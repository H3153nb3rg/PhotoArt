// SPDX-License-Identifier: GPL-3.0-or-later
//! Einfache Gleitkomma-Bildpuffer (RGB und einkanalig), Werte in 0..1 (sRGB).

use image::{imageops, DynamicImage, ImageBuffer, Rgb, Rgb32FImage, RgbImage};
use rayon::prelude::*;

/// Relative Helligkeit nach Rec. 709.
#[inline]
pub fn luma(p: [f32; 3]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn clamp3(p: [f32; 3]) -> [f32; 3] {
    [
        p[0].clamp(0.0, 1.0),
        p[1].clamp(0.0, 1.0),
        p[2].clamp(0.0, 1.0),
    ]
}

/// Ändert die Sättigung eines Pixels (1.0 = unverändert).
#[inline]
pub fn saturate(p: [f32; 3], amount: f32) -> [f32; 3] {
    let l = luma(p);
    [
        l + (p[0] - l) * amount,
        l + (p[1] - l) * amount,
        l + (p[2] - l) * amount,
    ]
}

/// RGB-Bild mit `f32`-Kanälen.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub data: Vec<[f32; 3]>,
}

/// Einkanaliges Bild mit `f32`-Werten.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

impl Image {
    pub fn new(width: usize, height: usize, fill: [f32; 3]) -> Self {
        Self {
            width,
            height,
            data: vec![fill; width * height],
        }
    }

    pub fn from_dynamic(img: &DynamicImage) -> Self {
        let rgb = img.to_rgb32f();
        let (w, h) = rgb.dimensions();
        let data = rgb
            .as_raw()
            .par_chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        Self {
            width: w as usize,
            height: h as usize,
            data,
        }
    }

    pub fn to_rgb32f(&self) -> Rgb32FImage {
        let raw: Vec<f32> = self.data.iter().flat_map(|p| *p).collect();
        ImageBuffer::from_raw(self.width as u32, self.height as u32, raw)
            .expect("Puffergröße passt")
    }

    pub fn to_rgb8(&self) -> RgbImage {
        let raw: Vec<u8> = self
            .data
            .par_iter()
            .flat_map_iter(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
            .collect();
        ImageBuffer::from_raw(self.width as u32, self.height as u32, raw)
            .expect("Puffergröße passt")
    }

    pub fn to_rgb16(&self) -> ImageBuffer<Rgb<u16>, Vec<u16>> {
        let raw: Vec<u16> = self
            .data
            .par_iter()
            .flat_map_iter(|p| p.map(|v| (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16))
            .collect();
        ImageBuffer::from_raw(self.width as u32, self.height as u32, raw)
            .expect("Puffergröße passt")
    }

    /// Umrechnungsfaktor von Referenzpixeln (lange Kante 1000 px) in echte Pixel.
    pub fn scale(&self) -> f32 {
        (self.width.max(self.height) as f32 / 1000.0).max(0.05)
    }

    /// Verkleinert das Bild so, dass die lange Kante höchstens `max_edge` ist.
    pub fn fit_within(&self, max_edge: usize) -> Image {
        let long = self.width.max(self.height);
        if long <= max_edge {
            return self.clone();
        }
        let f = max_edge as f64 / long as f64;
        let w = ((self.width as f64 * f).round() as u32).max(1);
        let h = ((self.height as f64 * f).round() as u32).max(1);
        let small = imageops::resize(&self.to_rgb32f(), w, h, imageops::FilterType::CatmullRom);
        Image::from_dynamic(&DynamicImage::ImageRgb32F(small))
    }

    pub fn luma(&self) -> Plane {
        Plane {
            width: self.width,
            height: self.height,
            data: self.data.par_iter().map(|p| luma(*p)).collect(),
        }
    }

    pub fn channel(&self, c: usize) -> Plane {
        Plane {
            width: self.width,
            height: self.height,
            data: self.data.par_iter().map(|p| p[c]).collect(),
        }
    }

    pub fn from_planes(r: &Plane, g: &Plane, b: &Plane) -> Image {
        let data = r
            .data
            .par_iter()
            .zip(g.data.par_iter())
            .zip(b.data.par_iter())
            .map(|((r, g), b)| [*r, *g, *b])
            .collect();
        Image {
            width: r.width,
            height: r.height,
            data,
        }
    }

    #[inline]
    pub fn get(&self, x: isize, y: isize) -> [f32; 3] {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        self.data[y * self.width + x]
    }

    /// Bilineares Abtasten mit Randfortsetzung.
    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (x0, y0) = (x0 as isize, y0 as isize);
        let a = lerp3(self.get(x0, y0), self.get(x0 + 1, y0), fx);
        let b = lerp3(self.get(x0, y0 + 1), self.get(x0 + 1, y0 + 1), fx);
        lerp3(a, b, fy)
    }

    /// Wendet `f(x, y, pixel)` parallel auf jedes Pixel an.
    pub fn map_xy<F>(&self, f: F) -> Image
    where
        F: Fn(usize, usize, [f32; 3]) -> [f32; 3] + Sync,
    {
        let w = self.width;
        let data = self
            .data
            .par_iter()
            .enumerate()
            .map(|(i, p)| f(i % w, i / w, *p))
            .collect();
        Image {
            width: self.width,
            height: self.height,
            data,
        }
    }
}

impl Plane {
    pub fn new(width: usize, height: usize, fill: f32) -> Self {
        Self {
            width,
            height,
            data: vec![fill; width * height],
        }
    }

    #[inline]
    pub fn get(&self, x: isize, y: isize) -> f32 {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        self.data[y * self.width + x]
    }

    pub fn map<F: Fn(f32) -> f32 + Sync>(&self, f: F) -> Plane {
        Plane {
            width: self.width,
            height: self.height,
            data: self.data.par_iter().map(|v| f(*v)).collect(),
        }
    }
}
