//! Draws a product label with the layout of Odoo's Dymo label report
//! (`product.report_simple_label_dymo`, 57 × 32 mm): barcode and its digits,
//! product name, internal reference bottom left, price bottom right with the
//! cents printed smaller.
//!
//! Sizes below are the report's CSS pixels (96 per inch); the drawing is scaled
//! to the printer's resolution, and to the label size if it is not 57 × 32.

use std::sync::Arc;

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};

use crate::barcode;

pub const REGULAR: &[u8] = include_bytes!("../assets/fonts/Lato-Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../assets/fonts/Lato-Bold.ttf");

/// The design's own size, in millimetres.
pub const DESIGN_WIDTH_MM: f32 = 57.0;
pub const DESIGN_HEIGHT_MM: f32 = 32.0;

const CSS_PX_PER_MM: f32 = 96.0 / 25.4;
/// `.o_label_sheet` padding: 2 mm.
const PAD: f32 = 2.0 * CSS_PX_PER_MM;
/// Report font size (16px) at the Dymo sheet's 90 %.
const FONT: f32 = 14.4;
/// `barcode_size` of the Dymo report.
const BARCODE_WIDTH: f32 = 45.5 * CSS_PX_PER_MM;
const BARCODE_HEIGHT: f32 = 7.5 * CSS_PX_PER_MM;
/// The last row (logo, reference, price): taller than Odoo's 1.5em, for a
/// larger price.
const ROW: f32 = FONT * 1.9;
/// The price: Odoo sets it at 0.9em, hard to read from afar.
const PRICE: f32 = FONT * 1.45;

/// How labels are drawn, from the settings.
#[derive(Debug, Clone, Copy, Default)]
pub struct Style {
    /// The shop's logo at the bottom left of product labels.
    pub logo: bool,
}

/// The shop's logo, black on white.
const LOGO: &[u8] = include_bytes!("../assets/logo/le-petit-napo.png");

fn logo() -> &'static Bitmap {
    static DECODED: std::sync::OnceLock<Bitmap> = std::sync::OnceLock::new();
    DECODED.get_or_init(|| crate::fun::decode(LOGO).expect("embedded logo"))
}

/// Something to print on a label.
pub trait Artwork: Send + Sync {
    /// The label, `width_mm` × `height_mm`, at `px_per_mm`.
    fn render(&self, width_mm: f32, height_mm: f32, px_per_mm: f32, style: Style) -> Bitmap;
}

impl Artwork for LabelData {
    fn render(&self, width_mm: f32, height_mm: f32, px_per_mm: f32, style: Style) -> Bitmap {
        render(self, width_mm, height_mm, px_per_mm, style)
    }
}

/// A fun label, for children: a drawing, with their first name under it.
#[derive(Clone)]
pub struct FunLabel {
    pub drawing: Arc<Bitmap>,
    pub text: String,
}

impl Artwork for FunLabel {
    fn render(&self, width_mm: f32, height_mm: f32, px_per_mm: f32, _: Style) -> Bitmap {
        let width = (width_mm * px_per_mm).round().max(1.0);
        let height = (height_mm * px_per_mm).round().max(1.0);
        let scale = px_per_mm / CSS_PX_PER_MM;
        let mut painter = Painter {
            bitmap: Bitmap::new(width as u32, height as u32),
            scale,
            origin: (0.0, 0.0),
            regular: FontRef::try_from_slice(REGULAR).expect("embedded font"),
            bold: FontRef::try_from_slice(BOLD).expect("embedded font"),
        };
        let pad = 2.0 * px_per_mm;
        let text = self.text.trim();
        // A quarter of the label for the name, the rest for the drawing.
        let band = if text.is_empty() { 0.0 } else { (height - 2.0 * pad) * 0.27 };
        let gap = if text.is_empty() { 0.0 } else { px_per_mm };
        painter.picture(&self.drawing, (pad, pad, width - 2.0 * pad, height - 2.0 * pad - band - gap));
        if !text.is_empty() {
            let bold = painter.bold.clone();
            let (label_w, label_h) = (width / scale, height / scale);
            let (room, band) = ((width - 2.0 * pad) / scale, band / scale);
            let mut size = band * 0.95;
            while size > 4.0 && width_of(&bold, size, text) > room {
                size *= 0.95;
            }
            let x = (label_w - width_of(&bold, size, text)) / 2.0;
            let top = label_h - pad / scale - band;
            let clip = Clip { left: 0.0, top: 0.0, right: label_w, bottom: label_h };
            painter.text(&bold, size, x, baseline_of(&bold, size, top, band), text, clip);
        }
        let mut bitmap = painter.bitmap;
        // A higher cut than for text: thin lines of a shrunk drawing stay.
        for p in &mut bitmap.pixels {
            *p = if *p < 170 { 0 } else { 255 };
        }
        bitmap
    }
}

#[derive(Debug, Clone, Default)]
pub struct LabelData {
    pub name: String,
    pub barcode: Option<String>,
    pub default_code: Option<String>,
    pub price: Option<Price>,
}

/// A formatted amount: `prefix` + `whole` + smaller `cents` + `suffix`.
#[derive(Debug, Clone, Default)]
pub struct Price {
    pub prefix: String,
    pub whole: String,
    pub cents: String,
    pub suffix: String,
}

impl Price {
    pub fn text(&self) -> String {
        format!("{}{}{}{}", self.prefix, self.whole, self.cents, self.suffix)
    }
}

impl LabelData {
    /// A label that needs no Odoo, for print tests.
    pub fn sample() -> LabelData {
        LabelData {
            name: "Krakiteque — test label / étiquette de test / testetiket".into(),
            barcode: Some("5412345678908".into()),
            default_code: Some("TEST-001".into()),
            price: Some(Price {
                prefix: String::new(),
                whole: "12,".into(),
                cents: "95".into(),
                suffix: "\u{a0}€".into(),
            }),
        }
    }
}

/// An 8-bit greyscale picture, 0 = black, 255 = white. Labels only ever hold
/// those two values: thermal printers have no grey.
#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn new(width: u32, height: u32) -> Bitmap {
        Bitmap { width, height, pixels: vec![255; (width * height) as usize] }
    }

    /// The picture turned a quarter turn clockwise.
    pub fn rotated(&self) -> Bitmap {
        let mut out = Bitmap::new(self.height, self.width);
        for y in 0..self.height {
            for x in 0..self.width {
                let (nx, ny) = (self.height - 1 - y, x);
                out.pixels[(ny * out.width + nx) as usize] = self.pixels[(y * self.width + x) as usize];
            }
        }
        out
    }

    pub fn write_png(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.pixels)?;
        Ok(())
    }
}

/// Area drawing is confined to, in CSS pixels: `overflow: hidden` of the report.
#[derive(Clone, Copy)]
struct Clip {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

struct Painter {
    bitmap: Bitmap,
    /// Device pixels per CSS pixel.
    scale: f32,
    /// Device position of the design's top-left corner.
    origin: (f32, f32),
    regular: FontRef<'static>,
    bold: FontRef<'static>,
}

/// Draws `data` on a label of `width_mm` × `height_mm` at `px_per_mm`.
pub fn render(data: &LabelData, width_mm: f32, height_mm: f32, px_per_mm: f32, style: Style) -> Bitmap {
    let width = (width_mm * px_per_mm).round().max(1.0);
    let height = (height_mm * px_per_mm).round().max(1.0);
    // Another label size keeps the design's proportions, centred.
    let fit = (width_mm / DESIGN_WIDTH_MM).min(height_mm / DESIGN_HEIGHT_MM);
    let scale = fit * px_per_mm / CSS_PX_PER_MM;
    let design = (DESIGN_WIDTH_MM * CSS_PX_PER_MM * scale, DESIGN_HEIGHT_MM * CSS_PX_PER_MM * scale);
    let mut painter = Painter {
        bitmap: Bitmap::new(width as u32, height as u32),
        scale,
        origin: ((width - design.0) / 2.0, (height - design.1) / 2.0),
        regular: FontRef::try_from_slice(REGULAR).expect("embedded font"),
        bold: FontRef::try_from_slice(BOLD).expect("embedded font"),
    };
    painter.label(data, style);
    let mut bitmap = painter.bitmap;
    for p in &mut bitmap.pixels {
        *p = if *p < 128 { 0 } else { 255 };
    }
    bitmap
}

impl Painter {
    fn label(&mut self, data: &LabelData, style: Style) {
        let regular = self.regular.clone();
        let bold = self.bold.clone();
        let left = PAD;
        let right = DESIGN_WIDTH_MM * CSS_PX_PER_MM - PAD;
        let bottom = DESIGN_HEIGHT_MM * CSS_PX_PER_MM - PAD;
        let mut y = PAD;

        // Barcode, then its digits (`.o_label_small_barcode`: 0.6em).
        if let Some(code) = data.barcode.as_deref().filter(|c| !c.is_empty()) {
            let small = FONT * 0.6;
            if let Some(bars) = barcode::modules(code) {
                self.bars(&bars, left + 4.0, y, BARCODE_WIDTH, BARCODE_HEIGHT);
                // The image sits on a text baseline: room for the descenders.
                y += BARCODE_HEIGHT + small * 0.3;
            }
            let box_height = small * 1.7;
            let clip = Clip { left: left + 4.0, top: y, right: right - 4.0, bottom: y + box_height };
            self.text(&regular, small, left + 8.0, baseline_of(&regular, small, y + 2.0, small * 1.2), code, clip);
            y += box_height;
        }

        // Product name, `line-height: 100%`, up to 3em high. Where Odoo cuts a
        // long name in the middle of a line, it is set a little smaller first,
        // then ends with "…" on the last whole line.
        let name_height = (FONT * 3.0).min(bottom - ROW - y);
        let clip = Clip { left, top: y, right, bottom: y + name_height };
        let (size, lines) = fit_name(&regular, &data.name, right - left - 8.0, name_height - 1.0);
        for (i, line) in lines.iter().enumerate() {
            let top = y + 1.0 + i as f32 * size;
            self.text(&regular, size, left + 4.0, baseline_of(&regular, size, top, size), line, clip);
        }
        y += name_height;

        // Last row: the logo if asked, the internal reference, and the price,
        // larger than Odoo's, on the right.
        let row = ROW;
        let clip = Clip { left, top: y, right, bottom: y + row };
        let mut x = left + 4.0;
        if style.logo {
            let image = logo();
            let height = row - 1.0;
            let width = height * image.width as f32 / image.height as f32;
            let origin = self.origin;
            let s = self.scale;
            self.picture(image, (origin.0 + x * s, origin.1 + (y + 0.5) * s, width * s, height * s));
            x += width + 4.0;
        }
        // The price first: the reference gets the room it leaves.
        let mut price_left = right - 4.0;
        if let Some(price) = &data.price {
            let size = PRICE;
            let parts =
                [(&price.prefix, size), (&price.whole, size), (&price.cents, size * 0.5), (&price.suffix, size)];
            let total: f32 = parts.iter().map(|(text, size)| width_of(&bold, *size, text)).sum();
            // `.o_label_price_small`: 2 mm to the right of the amount.
            let mut px = right - 4.0 - PAD - total;
            price_left = px;
            let baseline = baseline_of(&bold, size, y, row);
            for (text, part_size) in parts {
                self.text(&bold, part_size, px, baseline, text, clip);
                px += width_of(&bold, part_size, text);
            }
        }
        if let Some(code) = data.default_code.as_deref().filter(|c| !c.is_empty()) {
            let size = FONT * 0.6 * 0.875;
            let column = Clip { left: x, right: price_left - 4.0, ..clip };
            self.text(&regular, size, x, baseline_of(&regular, size, y + 2.0, FONT * 0.6 * 1.5), code, column);
        }
    }

    /// `image`, as large as fits in the area `(x, y, width, height)` (device
    /// pixels), centred. Shrinking averages the pixels each dot covers.
    fn picture(&mut self, image: &Bitmap, (x, y, width, height): (f32, f32, f32, f32)) {
        if image.width == 0 || image.height == 0 || width <= 0.0 || height <= 0.0 {
            return;
        }
        let fit = (width / image.width as f32).min(height / image.height as f32);
        let (w, h) = ((image.width as f32 * fit).round() as u32, (image.height as f32 * fit).round() as u32);
        let (x0, y0) = ((x + (width - w as f32) / 2.0).round() as i64, (y + (height - h as f32) / 2.0).round() as i64);
        let span = |d: u32, max: u32| {
            let from = ((d as f32 / fit).floor() as u32).min(max - 1);
            let to = (((d + 1) as f32 / fit).ceil() as u32).clamp(from + 1, max);
            from..to
        };
        for dy in 0..h {
            let rows = span(dy, image.height);
            for dx in 0..w {
                let columns = span(dx, image.width);
                let (mut sum, mut count) = (0u32, 0u32);
                for sy in rows.clone() {
                    let row = (sy * image.width) as usize;
                    for sx in columns.clone() {
                        sum += image.pixels[row + sx as usize] as u32;
                        count += 1;
                    }
                }
                let grey = sum as f32 / count as f32;
                self.darken(x0 + dx as i64, y0 + dy as i64, 1.0 - grey / 255.0);
            }
        }
    }

    /// Black bars, each module a whole number of printer dots wide so that the
    /// edges stay sharp; left-aligned in the area like the report's image.
    fn bars(&mut self, bars: &[bool], x: f32, y: f32, width: f32, height: f32) {
        let x0 = (self.origin.0 + x * self.scale).round();
        let top = (self.origin.1 + y * self.scale).round() as i64;
        let bottom = (self.origin.1 + (y + height) * self.scale).round() as i64;
        let available = width * self.scale;
        let module = (available / bars.len() as f32).floor();
        // Too many modules for whole dots: squeeze them into the area.
        let module = if module >= 1.0 { module } else { available / bars.len() as f32 };
        for (i, _) in bars.iter().enumerate().filter(|(_, black)| **black) {
            let from = (x0 + i as f32 * module).round() as i64;
            let to = (x0 + (i + 1) as f32 * module).round() as i64;
            for py in top..bottom {
                for px in from..to.max(from + 1) {
                    self.darken(px, py, 1.0);
                }
            }
        }
    }

    /// Text from `x`, sitting on `baseline` (CSS pixels), cut at `clip`.
    fn text(&mut self, font: &FontRef<'static>, size: f32, x: f32, baseline: f32, text: &str, clip: Clip) {
        let scale = px_scale(font, size * self.scale);
        let scaled = font.as_scaled(scale);
        let clip = (
            (self.origin.0 + clip.left * self.scale).floor() as i64,
            (self.origin.1 + clip.top * self.scale).floor() as i64,
            (self.origin.0 + clip.right * self.scale).ceil() as i64,
            (self.origin.1 + clip.bottom * self.scale).ceil() as i64,
        );
        let mut pen = self.origin.0 + x * self.scale;
        let line = (self.origin.1 + baseline * self.scale).round();
        let mut previous: Option<GlyphId> = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(p) = previous {
                pen += scaled.kern(p, id);
            }
            let glyph = id.with_scale_and_position(scale, point(pen, line));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|gx, gy, coverage| {
                    let px = bounds.min.x as i64 + gx as i64;
                    let py = bounds.min.y as i64 + gy as i64;
                    if px >= clip.0 && px < clip.2 && py >= clip.1 && py < clip.3 {
                        self.darken(px, py, coverage);
                    }
                });
            }
            pen += scaled.h_advance(id);
            previous = Some(id);
        }
    }

    fn darken(&mut self, x: i64, y: i64, coverage: f32) {
        if x < 0 || y < 0 || x >= self.bitmap.width as i64 || y >= self.bitmap.height as i64 {
            return;
        }
        let pixel = &mut self.bitmap.pixels[(y as u32 * self.bitmap.width + x as u32) as usize];
        *pixel = (*pixel as f32 * (1.0 - coverage.clamp(0.0, 1.0))) as u8;
    }
}

/// ab_glyph scales by ascent-to-descent height; CSS font sizes are the em.
fn px_scale(font: &FontRef<'static>, size: f32) -> PxScale {
    let em = font.units_per_em().unwrap_or(1000.0);
    PxScale::from(size * font.height_unscaled() / em)
}

/// Baseline of a text of `size` in a line box starting at `top`, `line_height`
/// high: centred, as CSS places it.
fn baseline_of(font: &FontRef<'static>, size: f32, top: f32, line_height: f32) -> f32 {
    let scaled = font.as_scaled(px_scale(font, size));
    let content = scaled.ascent() - scaled.descent();
    top + (line_height - content) / 2.0 + scaled.ascent()
}

fn width_of(font: &FontRef<'static>, size: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(px_scale(font, size));
    let mut width = 0.0;
    let mut previous: Option<GlyphId> = None;
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        if let Some(p) = previous {
            width += scaled.kern(p, id);
        }
        width += scaled.h_advance(id);
        previous = Some(id);
    }
    width
}

/// The size and lines of a product name in a box `width` × `height`: the
/// report's size if it fits, else down to 80 % of it, else cut with "…".
fn fit_name(font: &FontRef<'static>, name: &str, width: f32, height: f32) -> (f32, Vec<String>) {
    let sizes = [FONT, FONT * 0.9, FONT * 0.8];
    for size in sizes {
        let lines = wrap(font, size, name, width);
        if lines.len() as f32 * size <= height {
            return (size, lines);
        }
    }
    let size = sizes[sizes.len() - 1];
    let mut lines = wrap(font, size, name, width);
    lines.truncate(((height / size).floor() as usize).max(1));
    if let Some(last) = lines.last_mut() {
        while !last.is_empty() && width_of(font, size, &format!("{last}…")) > width {
            last.pop();
        }
        *last = format!("{}…", last.trim_end());
    }
    (size, lines)
}

/// Greedy word wrap; a word wider than the line is broken where it must.
fn wrap(font: &FontRef<'static>, size: f32, text: &str, max_width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
        if width_of(font, size, &candidate) <= max_width {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        for c in word.chars() {
            let mut longer = current.clone();
            longer.push(c);
            if !current.is_empty() && width_of(font, size, &longer) > max_width {
                lines.push(std::mem::replace(&mut current, c.to_string()));
            } else {
                current = longer;
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn black(bitmap: &Bitmap) -> usize {
        bitmap.pixels.iter().filter(|p| **p == 0).count()
    }

    #[test]
    fn label_has_the_dymo_size_at_300_dpi() {
        let bitmap = render(&LabelData::sample(), 57.0, 32.0, 300.0 / 25.4, Style::default());
        assert_eq!((bitmap.width, bitmap.height), (673, 378));
        assert!(bitmap.pixels.iter().all(|p| *p == 0 || *p == 255));
        assert!(black(&bitmap) > 5_000);
    }

    #[test]
    fn nothing_is_drawn_in_the_margins() {
        let bitmap = render(&LabelData::sample(), 57.0, 32.0, 300.0 / 25.4, Style::default());
        // 2 mm of padding all around, less a dot of rounding.
        let margin = (2.0 * 300.0 / 25.4) as u32 - 1;
        for y in 0..bitmap.height {
            for x in 0..bitmap.width {
                let inside = x >= margin && x < bitmap.width - margin && y >= margin && y < bitmap.height - margin;
                assert!(inside || bitmap.pixels[(y * bitmap.width + x) as usize] == 255, "ink at {x},{y}");
            }
        }
    }

    #[test]
    fn ean13_modules_are_whole_dots() {
        let data = LabelData { barcode: Some("5412345678908".into()), ..LabelData::default() };
        let bitmap = render(&data, 57.0, 32.0, 300.0 / 25.4, Style::default());
        // A row across the bars: every run of black or white is a multiple of
        // the module width (5 dots at 300 dpi).
        let y = (4.0 * 300.0 / 25.4) as u32;
        let row = &bitmap.pixels[(y * bitmap.width) as usize..((y + 1) * bitmap.width) as usize];
        let first = row.iter().position(|p| *p == 0).unwrap();
        let last = row.iter().rposition(|p| *p == 0).unwrap();
        assert_eq!(last + 1 - first, 95 * 5);
        let mut run = 1;
        for pair in row[first..=last].windows(2) {
            if pair[0] == pair[1] {
                run += 1;
            } else {
                assert_eq!(run % 5, 0);
                run = 1;
            }
        }
    }

    #[test]
    fn long_names_wrap() {
        let font = FontRef::try_from_slice(REGULAR).unwrap();
        let lines = wrap(&font, FONT, "Veilleuse musicale lapin en coton bio avec boîte à musique", 190.0);
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| width_of(&font, FONT, l) <= 190.0));
        let lines = wrap(&font, FONT, "Supercalifragilisticexpialidociousxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", 190.0);
        assert!(lines.len() >= 2);
    }

    #[test]
    fn long_names_shrink_then_end_with_an_ellipsis() {
        let font = FontRef::try_from_slice(REGULAR).unwrap();
        let (size, lines) = fit_name(&font, "Doudou lapin", 190.0, FONT * 2.0);
        assert_eq!((size, lines.len()), (FONT, 1));
        let name = "Chaussons enfant Camel en peau de mouton - Dgrandiose (22)";
        let (size, lines) = fit_name(&font, name, 190.0, FONT * 2.0);
        assert!(size < FONT);
        assert!(lines.len() as f32 * size <= FONT * 2.0);
        let (size, lines) = fit_name(&font, &name.repeat(3), 190.0, FONT * 2.0);
        assert_eq!(size, FONT * 0.8);
        assert!(lines.last().unwrap().ends_with('…'));
        assert!(lines.iter().all(|l| width_of(&font, size, l) <= 190.0));
    }

    /// A black ring on white, 200 × 100.
    fn ring() -> Bitmap {
        let mut image = Bitmap::new(200, 100);
        for y in 0..100 {
            for x in 0..200 {
                let d = (((x as f32 - 100.0) / 2.0).powi(2) + (y as f32 - 50.0).powi(2)).sqrt();
                if (35.0..45.0).contains(&d) {
                    image.pixels[(y * 200 + x) as usize] = 0;
                }
            }
        }
        image
    }

    #[test]
    fn fun_labels_fill_the_label() {
        let fun = FunLabel { drawing: Arc::new(ring()), text: String::new() };
        let bitmap = fun.render(57.0, 32.0, 300.0 / 25.4, Style::default());
        assert_eq!((bitmap.width, bitmap.height), (673, 378));
        let ink: Vec<(u32, u32)> = (0..bitmap.height)
            .flat_map(|y| (0..bitmap.width).map(move |x| (x, y)))
            .filter(|(x, y)| bitmap.pixels[(y * bitmap.width + x) as usize] == 0)
            .collect();
        // A 2:1 drawing in the 625 × 331 dots inside the padding: limited by
        // the width (×3.12), so 625 × 312, centred both ways.
        let top = ink.iter().map(|p| p.1).min().unwrap();
        let bottom = ink.iter().map(|p| p.1).max().unwrap();
        let left = ink.iter().map(|p| p.0).min().unwrap();
        let right = ink.iter().map(|p| p.0).max().unwrap();
        // The ring spans rows 5..95 and columns 10..190 of its picture.
        assert!((bottom - top) as f32 > 0.88 * 312.0, "{top}..{bottom}");
        assert!((right - left) as f32 > 0.88 * 625.0, "{left}..{right}");
        assert!((top as i64 + bottom as i64 - 378).abs() <= 4, "not centred: {top}..{bottom}");
        assert!((left as i64 + right as i64 - 673).abs() <= 4, "not centred: {left}..{right}");
    }

    #[test]
    fn a_name_goes_under_the_drawing() {
        let with = FunLabel { drawing: Arc::new(ring()), text: "Zoé".into() }.render(
            57.0,
            32.0,
            300.0 / 25.4,
            Style::default(),
        );
        let ink = |rows: std::ops::Range<u32>| {
            rows.flat_map(|y| (0..with.width).map(move |x| (x, y)))
                .filter(|(x, y)| with.pixels[(y * with.width + x) as usize] == 0)
                .count()
        };
        // 2 mm padding (24 dots), a band of 27 % of the rest (89) for the
        // name, 1 mm (12) of gap above it, the drawing above that.
        let band_top = 378 - 24 - 89;
        assert_eq!(ink(band_top - 10..band_top - 1), 0, "the gap is not empty");
        assert!(ink(band_top..378 - 24) > 1_000, "no name");
        assert!(ink(24..band_top - 12) > 1_000, "no drawing");
    }

    #[test]
    fn other_sizes_keep_the_proportions() {
        let bitmap = render(&LabelData::sample(), 89.0, 36.0, 300.0 / 25.4, Style::default());
        assert_eq!((bitmap.width, bitmap.height), (1051, 425));
        assert!(black(&bitmap) > 5_000);
    }

    #[test]
    fn rotation_swaps_the_sides() {
        let bitmap = render(&LabelData::sample(), 57.0, 32.0, 8.0, Style::default());
        let turned = bitmap.rotated();
        assert_eq!((turned.width, turned.height), (bitmap.height, bitmap.width));
        assert_eq!(black(&turned), black(&bitmap));
    }
}
