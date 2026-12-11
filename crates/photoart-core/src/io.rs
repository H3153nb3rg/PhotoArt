// SPDX-License-Identifier: GPL-3.0-or-later
//! Laden (mit EXIF-Ausrichtung) und Speichern als PNG oder 16-Bit-TIFF.

use crate::buffer::Image;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, ImageResult};
use std::path::Path;

/// Lädt ein Bild und dreht es entsprechend der EXIF-Ausrichtung.
pub fn load_image(path: impl AsRef<Path>) -> ImageResult<Image> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(Image::from_dynamic(&img))
}

/// Dekodiert ein Bild aus dem Speicher (z. B. das PNG vom Render-Server).
pub fn decode_image(bytes: &[u8]) -> ImageResult<Image> {
    let img = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()?
        .decode()?;
    Ok(Image::from_dynamic(&img))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// PNG, 8 Bit je Kanal
    Png8,
    /// PNG, 16 Bit je Kanal
    Png16,
    /// TIFF, 16 Bit je Kanal
    Tiff16,
}

impl ExportFormat {
    /// Wählt das Format anhand der Dateiendung (.png → 8 Bit, .tif/.tiff → 16 Bit).
    pub fn from_path(path: impl AsRef<Path>) -> Option<ExportFormat> {
        let ext = path.as_ref().extension()?.to_str()?.to_lowercase();
        match ext.as_str() {
            "png" => Some(ExportFormat::Png8),
            "tif" | "tiff" => Some(ExportFormat::Tiff16),
            _ => None,
        }
    }
}

pub fn save_image(img: &Image, path: impl AsRef<Path>, format: ExportFormat) -> ImageResult<()> {
    let path = path.as_ref();
    match format {
        ExportFormat::Png8 => img.to_rgb8().save_with_format(path, ImageFormat::Png),
        ExportFormat::Png16 => img.to_rgb16().save_with_format(path, ImageFormat::Png),
        ExportFormat::Tiff16 => img.to_rgb16().save_with_format(path, ImageFormat::Tiff),
    }
}

/// JPEG-Kodierung für die schnelle Vorschau in der Oberfläche.
pub fn encode_jpeg(img: &Image, quality: u8) -> ImageResult<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality).encode_image(&img.to_rgb8())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_png_and_tiff() {
        let dir = std::env::temp_dir().join(format!("photoart-io-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut img = Image::new(5, 4, [0.25, 0.5, 0.75]);
        img.data[3] = [1.0, 0.0, 0.0];
        for (name, fmt, tol) in [
            ("a.png", ExportFormat::Png8, 1.0 / 255.0),
            ("b.png", ExportFormat::Png16, 1.0 / 65535.0),
            ("c.tif", ExportFormat::Tiff16, 1.0 / 65535.0),
        ] {
            let p = dir.join(name);
            save_image(&img, &p, fmt).unwrap();
            let back = load_image(&p).unwrap();
            assert_eq!((back.width, back.height), (5, 4));
            for (a, b) in img.data.iter().zip(&back.data) {
                for c in 0..3 {
                    assert!((a[c] - b[c]).abs() <= tol, "{name}");
                }
            }
        }
        assert_eq!(
            ExportFormat::from_path("x.TIFF"),
            Some(ExportFormat::Tiff16)
        );
        assert_eq!(ExportFormat::from_path("x.jpg"), None);
        let jpg = encode_jpeg(&img, 95).unwrap();
        assert_eq!(decode_image(&jpg).unwrap().width, 5);
        std::fs::remove_dir_all(&dir).ok();
    }
}
