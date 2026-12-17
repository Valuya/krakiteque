//! The drawings children can print as a fun label, embedded at build time
//! from `assets/fun/` (see `build.rs`).

use std::io::Cursor;

use anyhow::Context;

use crate::label::Bitmap;

pub struct Drawing {
    pub name_fr: &'static str,
    pub name_en: &'static str,
    pub name_nl: &'static str,
    pub png: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/fun.rs"));

impl Drawing {
    pub fn name(&self) -> &'static str {
        match crate::i18n::lang() {
            crate::i18n::Lang::French => self.name_fr,
            crate::i18n::Lang::Dutch => self.name_nl,
            crate::i18n::Lang::English => self.name_en,
        }
    }

    /// The drawing in shades of grey, transparency as white.
    pub fn decode(&self) -> anyhow::Result<Bitmap> {
        decode(self.png).with_context(|| self.name_en.to_string())
    }
}

pub fn decode(png_bytes: &[u8]) -> anyhow::Result<Bitmap> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size().context("image too large")?];
    let info = reader.next_frame(&mut buffer)?;
    let channels = info.color_type.samples();
    let mut image = Bitmap::new(info.width, info.height);
    for y in 0..info.height as usize {
        let row = &buffer[y * info.line_size..];
        for x in 0..info.width as usize {
            let p = &row[x * channels..(x + 1) * channels];
            let (grey, alpha) = match p.len() {
                1 => (p[0] as f32, 255.0),
                2 => (p[0] as f32, p[1] as f32),
                3 => (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32, 255.0),
                _ => (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32, p[3] as f32),
            };
            let a = alpha / 255.0;
            image.pixels[y * info.width as usize + x] = (grey * a + 255.0 * (1.0 - a)).round() as u8;
        }
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(color: png::ColorType, width: u32, height: u32, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    #[test]
    fn colours_and_transparency_become_grey_on_white() {
        // Black opaque, red opaque, black fully transparent.
        let image = decode(&png(png::ColorType::Rgba, 3, 1, &[0, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0])).unwrap();
        assert_eq!(image.pixels, vec![0, 76, 255]);
        let image = decode(&png(png::ColorType::Grayscale, 2, 1, &[10, 200])).unwrap();
        assert_eq!(image.pixels, vec![10, 200]);
    }

    #[test]
    fn embedded_drawings_decode() {
        for drawing in DRAWINGS {
            let image = drawing.decode().unwrap();
            assert!(image.width > 0 && image.height > 0, "{}", drawing.name_en);
        }
    }
}
