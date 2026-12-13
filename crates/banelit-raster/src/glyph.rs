use std::collections::BTreeMap;

use banelit_core::css::FontWeight;
use banelit_core::fx::Fx;
use banelit_layout::TextMeasurer;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

static FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// Rasterized glyph bitmap with 8-bit grayscale coverage (0..255).
#[derive(Debug, Clone)]
pub struct RasterizedGlyph {
    pub width: i32,
    pub height: i32,
    pub bearing_x: i32,
    pub bearing_y: i32,
    pub advance_px: Fx,
    pub alpha: Vec<u8>,
}

/// Embedded TTF font with integer-only glyph outline rasterizer and cache.
pub struct EmbeddedFont {
    face: Face<'static>,
    units_per_em: i64,
    cache: BTreeMap<(u16, i32), RasterizedGlyph>,
}

impl Default for EmbeddedFont {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddedFont {
    pub fn new() -> Self {
        let face = Face::parse(FONT_BYTES, 0).expect("embedded TTF font must be valid");
        let units_per_em = face.units_per_em() as i64;
        Self {
            face,
            units_per_em,
            cache: BTreeMap::new(),
        }
    }

    pub fn ascender_px(&self, font_size: Fx) -> i32 {
        let asc = self.face.ascender() as i64;
        let scaled = (asc * font_size.raw() as i64) / self.units_per_em;
        Fx::from_raw(scaled as i32).to_int_round()
    }

    pub fn glyph_advance(&self, ch: char, font_size: Fx) -> Fx {
        let gid = self.face.glyph_index(ch).unwrap_or(GlyphId(0));
        let adv = self.face.glyph_hor_advance(gid).unwrap_or(0) as i64;
        let raw = (adv * font_size.raw() as i64) / self.units_per_em;
        Fx::from_raw(raw as i32)
    }

    pub fn rasterize_char(&mut self, ch: char, font_size: Fx) -> &RasterizedGlyph {
        let gid = self.face.glyph_index(ch).unwrap_or(GlyphId(0));
        let key = (gid.0, font_size.raw());
        if !self.cache.contains_key(&key) {
            let glyph = self.rasterize_glyph(gid, font_size);
            self.cache.insert(key, glyph);
        }
        &self.cache[&key]
    }

    fn rasterize_glyph(&self, gid: GlyphId, font_size: Fx) -> RasterizedGlyph {
        let adv = self.face.glyph_hor_advance(gid).unwrap_or(0) as i64;
        let advance_px = Fx::from_raw(((adv * font_size.raw() as i64) / self.units_per_em) as i32);

        let mut builder = IntOutlineCollector {
            scale_raw: font_size.raw() as i64,
            units_per_em: self.units_per_em,
            edges: Vec::new(),
            start: (0, 0),
            cur: (0, 0),
        };
        if self.face.outline_glyph(gid, &mut builder).is_none() || builder.edges.is_empty() {
            return RasterizedGlyph {
                width: 0,
                height: 0,
                bearing_x: 0,
                bearing_y: 0,
                advance_px,
                alpha: Vec::new(),
            };
        }

        // Compute bounding box in 26.6 fixed-point (y-down: negate font y)
        let mut min_x = i64::MAX;
        let mut max_x = i64::MIN;
        let mut min_y = i64::MAX;
        let mut max_y = i64::MIN;
        for &(x0, y0, x1, y1) in &builder.edges {
            min_x = min_x.min(x0).min(x1);
            max_x = max_x.max(x0).max(x1);
            min_y = min_y.min(y0).min(y1);
            max_y = max_y.max(y0).max(y1);
        }

        let px_x0 = min_x.div_euclid(64) as i32;
        let px_y0 = min_y.div_euclid(64) as i32;
        let px_x1 = (max_x + 63).div_euclid(64) as i32;
        let px_y1 = (max_y + 63).div_euclid(64) as i32;

        let width = (px_x1 - px_x0).max(0);
        let height = (px_y1 - px_y0).max(0);
        if width == 0 || height == 0 {
            return RasterizedGlyph {
                width: 0,
                height: 0,
                bearing_x: 0,
                bearing_y: 0,
                advance_px,
                alpha: Vec::new(),
            };
        }

        // 4x4 supersampled non-zero winding scanline rasterizer (all integer)
        let sub_w = width * 4;
        let sub_h = height * 4;
        let origin_x_26_6 = (px_x0 as i64) * 64;
        let origin_y_26_6 = (px_y0 as i64) * 64;
        let mut counts = vec![0u8; (width * height) as usize];

        let mut crossings: Vec<(i64, i8)> = Vec::new();
        for sy in 0..sub_h {
            // Sub-scanline y in 26.6 relative to origin: sy * 16 + 8
            let scan_y = origin_y_26_6 + (sy as i64) * 16 + 8;
            crossings.clear();

            for &(x0, y0, x1, y1) in &builder.edges {
                if y0 == y1 {
                    continue;
                }
                let (ymin, ymax, dir) = if y0 < y1 {
                    (y0, y1, 1i8)
                } else {
                    (y1, y0, -1i8)
                };
                if scan_y < ymin || scan_y >= ymax {
                    continue;
                }
                // Linear interpolation in integer 26.6
                let num = (scan_y - y0) * (x1 - x0);
                let den = y1 - y0;
                let ix = x0 + num / den;
                crossings.push((ix - origin_x_26_6, dir));
            }

            crossings.sort_unstable_by_key(|&(x, _)| x);
            let py = (sy / 4) as usize;
            let mut winding = 0i32;
            let mut prev_sx = 0i32;

            for &(cx, dir) in &crossings {
                // Convert 26.6 x to subpixel index (1 subpixel = 16 in 26.6)
                let sx = ((cx + 8) / 16).clamp(0, sub_w as i64) as i32;
                if winding != 0 && sx > prev_sx {
                    for s in prev_sx..sx {
                        let px = (s / 4) as usize;
                        counts[py * (width as usize) + px] += 1;
                    }
                }
                winding += dir as i32;
                prev_sx = prev_sx.max(sx);
            }
        }

        let alpha: Vec<u8> = counts
            .into_iter()
            .map(|c| ((c as u16 * 255 + 8) / 16) as u8)
            .collect();

        RasterizedGlyph {
            width,
            height,
            bearing_x: px_x0,
            bearing_y: -px_y0,
            advance_px,
            alpha,
        }
    }
}

impl TextMeasurer for EmbeddedFont {
    fn measure_text(&self, text: &str, font_size: Fx, _weight: FontWeight) -> Fx {
        let mut sum = Fx::ZERO;
        for ch in text.chars() {
            sum += self.glyph_advance(ch, font_size);
        }
        sum
    }

    fn line_height(&self, font_size: Fx, specified: Option<Fx>) -> Fx {
        specified.unwrap_or_else(|| {
            let h = (self.face.ascender() as i64 - self.face.descender() as i64
                + self.face.line_gap() as i64)
                * font_size.raw() as i64
                / self.units_per_em;
            Fx::from_raw(h as i32).max(font_size)
        })
    }
}

struct IntOutlineCollector {
    scale_raw: i64,
    units_per_em: i64,
    edges: Vec<(i64, i64, i64, i64)>,
    start: (i64, i64),
    cur: (i64, i64),
}

impl IntOutlineCollector {
    fn to_26_6(&self, x: f32, y: f32) -> (i64, i64) {
        // ttf-parser passes integer font units cast to f32; recover exact integer font units, then scale to 26.6 y-down
        let ix = x.round() as i64;
        let iy = y.round() as i64;
        let sx = (ix * self.scale_raw) / self.units_per_em;
        let sy = -(iy * self.scale_raw) / self.units_per_em;
        (sx, sy)
    }

    fn flatten_quad(&mut self, p0: (i64, i64), p1: (i64, i64), p2: (i64, i64), depth: u8) {
        // Flatness check: distance of control point from midpoint <= 16 (1/4 px in 26.6)
        let mx = (p0.0 + p2.0) >> 1;
        let my = (p0.1 + p2.1) >> 1;
        let dx = (p1.0 - mx).abs();
        let dy = (p1.1 - my).abs();
        if depth >= 6 || (dx <= 16 && dy <= 16) {
            self.edges.push((p0.0, p0.1, p2.0, p2.1));
            return;
        }
        let q0 = ((p0.0 + p1.0) >> 1, (p0.1 + p1.1) >> 1);
        let q1 = ((p1.0 + p2.0) >> 1, (p1.1 + p2.1) >> 1);
        let r = ((q0.0 + q1.0) >> 1, (q0.1 + q1.1) >> 1);
        self.flatten_quad(p0, q0, r, depth + 1);
        self.flatten_quad(r, q1, p2, depth + 1);
    }

    fn flatten_cubic(
        &mut self,
        p0: (i64, i64),
        p1: (i64, i64),
        p2: (i64, i64),
        p3: (i64, i64),
        depth: u8,
    ) {
        let mx1 = (p0.0 * 2 + p3.0) / 3;
        let my1 = (p0.1 * 2 + p3.1) / 3;
        let mx2 = (p0.0 + p3.0 * 2) / 3;
        let my2 = (p0.1 + p3.1 * 2) / 3;
        let d = (p1.0 - mx1)
            .abs()
            .max((p1.1 - my1).abs())
            .max((p2.0 - mx2).abs())
            .max((p2.1 - my2).abs());
        if depth >= 6 || d <= 16 {
            self.edges.push((p0.0, p0.1, p3.0, p3.1));
            return;
        }
        let q0 = ((p0.0 + p1.0) >> 1, (p0.1 + p1.1) >> 1);
        let q1 = ((p1.0 + p2.0) >> 1, (p1.1 + p2.1) >> 1);
        let q2 = ((p2.0 + p3.0) >> 1, (p2.1 + p3.1) >> 1);
        let r0 = ((q0.0 + q1.0) >> 1, (q0.1 + q1.1) >> 1);
        let r1 = ((q1.0 + q2.0) >> 1, (q1.1 + q2.1) >> 1);
        let s = ((r0.0 + r1.0) >> 1, (r0.1 + r1.1) >> 1);
        self.flatten_cubic(p0, q0, r0, s, depth + 1);
        self.flatten_cubic(s, r1, q2, p3, depth + 1);
    }
}

impl OutlineBuilder for IntOutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.to_26_6(x, y);
        self.start = p;
        self.cur = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.to_26_6(x, y);
        if p != self.cur {
            self.edges.push((self.cur.0, self.cur.1, p.0, p.1));
        }
        self.cur = p;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p1 = self.to_26_6(x1, y1);
        let p2 = self.to_26_6(x, y);
        self.flatten_quad(self.cur, p1, p2, 0);
        self.cur = p2;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p1 = self.to_26_6(x1, y1);
        let p2 = self.to_26_6(x2, y2);
        let p3 = self.to_26_6(x, y);
        self.flatten_cubic(self.cur, p1, p2, p3, 0);
        self.cur = p3;
    }

    fn close(&mut self) {
        if self.cur != self.start {
            self.edges
                .push((self.cur.0, self.cur.1, self.start.0, self.start.1));
            self.cur = self.start;
        }
    }
}
