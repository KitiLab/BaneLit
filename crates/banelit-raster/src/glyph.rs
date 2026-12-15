use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

use banelit_core::css::FontWeight;
use banelit_core::fx::Fx;
use banelit_layout::TextMeasurer;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

static PRIMARY_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Inter.ttf");
static MONO_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");
#[cfg(feature = "font-cjk-jp")]
static CJK_JP_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/MPLUS1p-Regular.ttf");
#[cfg(feature = "font-cjk-sc")]
static CJK_SC_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansSC-Regular.ttf");
#[cfg(feature = "font-cjk-tc")]
static CJK_TC_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansTC-Regular.ttf");
#[cfg(feature = "font-cjk-kr")]
static CJK_KR_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansKR-Regular.ttf");
#[cfg(feature = "font-arabic")]
static ARABIC_FONT_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/NotoSansArabic-Regular.ttf");
#[cfg(feature = "font-hebrew")]
static HEBREW_FONT_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/NotoSansHebrew-Regular.ttf");
#[cfg(feature = "font-thai")]
static THAI_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansThai-Regular.ttf");
#[cfg(feature = "font-emoji")]
static EMOJI_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoEmoji-Regular.ttf");
#[cfg(feature = "font-cyrillic-greek-vietnamese")]
static EXT_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansExt-Regular.ttf");
#[cfg(feature = "font-symbols")]
static SYMBOLS_FONT_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/NotoSansSymbols2-Regular.ttf");
#[cfg(feature = "font-math")]
static MATH_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/NotoSansMath-Regular.ttf");
#[cfg(feature = "font-indic")]
static INDIC_FONTS: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/NotoSansDevanagari-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansBengali-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansTamil-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansTelugu-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansGujarati-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansMalayalam-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSansGurmukhi-Regular.ttf"),
];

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

/// Shaped glyph output from rustybuzz in 26.6 fixed-point coordinates.
#[derive(Debug, Clone, Copy)]
pub struct ShapedGlyph {
    pub font_idx: usize,
    pub gid: GlyphId,
    pub x_advance: Fx,
    pub x_offset: i32,
    pub y_offset: i32,
}

struct FontEntry {
    bytes: &'static [u8],
    face: Face<'static>,
    buzz: OnceLock<rustybuzz::Face<'static>>,
    units_per_em: i64,
}

impl FontEntry {
    fn from_bytes(bytes: &'static [u8]) -> Self {
        let face = Face::parse(bytes, 0).expect("embedded TTF font must be valid");
        let units_per_em = face.units_per_em() as i64;
        Self {
            bytes,
            face,
            buzz: OnceLock::new(),
            units_per_em,
        }
    }

    fn buzz_face(&self) -> &rustybuzz::Face<'static> {
        self.buzz
            .get_or_init(|| rustybuzz::Face::from_slice(self.bytes, 0).expect("valid TTF"))
    }
}

/// Embedded TTF font stack with rustybuzz shaping, fallback, and 4x4 scanline cache.
pub struct EmbeddedFont {
    faces: Vec<FontEntry>,
    cache: BTreeMap<(usize, u16, i32), RasterizedGlyph>,
    warned_missing: Mutex<BTreeSet<u32>>,
    dev_mode: bool,
}

impl Default for EmbeddedFont {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddedFont {
    pub fn new() -> Self {
        #[allow(unused_mut)]
        let mut faces = vec![
            FontEntry::from_bytes(PRIMARY_FONT_BYTES),
            FontEntry::from_bytes(MONO_FONT_BYTES),
        ];
        #[cfg(feature = "font-cjk-jp")]
        faces.push(FontEntry::from_bytes(CJK_JP_FONT_BYTES));
        #[cfg(feature = "font-cjk-sc")]
        faces.push(FontEntry::from_bytes(CJK_SC_FONT_BYTES));
        #[cfg(feature = "font-cjk-tc")]
        faces.push(FontEntry::from_bytes(CJK_TC_FONT_BYTES));
        #[cfg(feature = "font-cjk-kr")]
        faces.push(FontEntry::from_bytes(CJK_KR_FONT_BYTES));
        #[cfg(feature = "font-arabic")]
        faces.push(FontEntry::from_bytes(ARABIC_FONT_BYTES));
        #[cfg(feature = "font-hebrew")]
        faces.push(FontEntry::from_bytes(HEBREW_FONT_BYTES));
        #[cfg(feature = "font-thai")]
        faces.push(FontEntry::from_bytes(THAI_FONT_BYTES));
        #[cfg(feature = "font-indic")]
        for bytes in INDIC_FONTS {
            faces.push(FontEntry::from_bytes(bytes));
        }
        #[cfg(feature = "font-emoji")]
        faces.push(FontEntry::from_bytes(EMOJI_FONT_BYTES));
        #[cfg(feature = "font-cyrillic-greek-vietnamese")]
        faces.push(FontEntry::from_bytes(EXT_FONT_BYTES));
        #[cfg(feature = "font-symbols")]
        faces.push(FontEntry::from_bytes(SYMBOLS_FONT_BYTES));
        #[cfg(feature = "font-math")]
        faces.push(FontEntry::from_bytes(MATH_FONT_BYTES));
        #[cfg(feature = "system-fallback")]
        for bytes in load_system_fallback_fonts() {
            faces.push(FontEntry::from_bytes(bytes));
        }
        Self {
            faces,
            cache: BTreeMap::new(),
            warned_missing: Mutex::new(BTreeSet::new()),
            dev_mode: std::env::var_os("BANELIT_DEV").is_some(),
        }
    }

    pub fn add_font_bytes(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let leaked: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        let face = Face::parse(leaked, 0).map_err(|e| format!("invalid font bytes: {e}"))?;
        let units_per_em = face.units_per_em() as i64;
        self.faces.push(FontEntry {
            bytes: leaked,
            face,
            buzz: OnceLock::new(),
            units_per_em,
        });
        self.cache.clear();
        Ok(())
    }

    pub fn enable_system_fallback(&mut self) {
        for bytes in load_system_fallback_fonts() {
            self.faces.push(FontEntry::from_bytes(bytes));
        }
        self.cache.clear();
    }

    pub fn ascender_px(&self, font_size: Fx) -> i32 {
        let primary = &self.faces[0];
        let asc = primary.face.ascender() as i64;
        let scaled = (asc * font_size.raw() as i64) / primary.units_per_em;
        Fx::from_raw(scaled as i32).to_int_round()
    }

    pub fn is_cjk_char(ch: char) -> bool {
        let cp = ch as u32;
        matches!(
            cp,
            0x1100..=0x11FF
                | 0x3000..=0x303F
                | 0x3040..=0x309F
                | 0x30A0..=0x30FF
                | 0x3130..=0x318F
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xAC00..=0xD7AF
                | 0xF900..=0xFAFF
                | 0xFF00..=0xFFEF
        )
    }

    pub fn has_glyph(&self, ch: char) -> bool {
        self.faces.iter().any(|e| e.face.glyph_index(ch).is_some())
    }

    pub fn suggested_pack(ch: char) -> &'static str {
        let cp = ch as u32;
        match cp {
            0xAC00..=0xD7AF | 0x3130..=0x318F | 0x1100..=0x11FF => "cjk-kr",
            0x3040..=0x30FF => "cjk-jp",
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3000..=0x303F | 0xFF00..=0xFFEF => "cjk-sc",
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFEFF => "arabic",
            0x0590..=0x05FF => "hebrew",
            0x0900..=0x0D7F => "indic",
            0x0E00..=0x0E7F => "thai",
            0x0370..=0x052F | 0x1E00..=0x1EFF => "cyrillic-greek-vietnamese",
            0x2200..=0x22FF | 0x2A00..=0x2AFF | 0x1D400..=0x1D7FF => "math",
            0x2190..=0x21FF | 0x2500..=0x27BF => "symbols",
            0x1F000..=0x1FAFF => "emoji",
            _ => "all",
        }
    }

    pub fn warn_missing_glyph(&self, ch: char) {
        let non_ascii = !ch.is_ascii() && !ch.is_control();
        if ch.is_control() || (!Self::is_cjk_char(ch) && !(self.dev_mode && non_ascii)) {
            return;
        }
        let cp = ch as u32;
        if let Ok(mut set) = self.warned_missing.lock()
            && set.insert(cp)
        {
            let pack = Self::suggested_pack(ch);
            eprintln!(
                "banelit: missing glyph for '{ch}' (U+{cp:04X}); rebuild with --fonts {pack}"
            );
        }
    }

    pub fn missing_glyph_warnings(&self) -> Vec<u32> {
        self.warned_missing
            .lock()
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }

    fn resolve_font_for_char(&self, ch: char) -> Option<usize> {
        self.faces
            .iter()
            .position(|entry| entry.face.glyph_index(ch).is_some())
    }

    fn resolve_char_or_fallback(&self, ch: char) -> (usize, char) {
        if let Some(idx) = self.resolve_font_for_char(ch) {
            return (idx, ch);
        }
        if !ch.is_control() {
            self.warn_missing_glyph(ch);
            if Self::is_cjk_char(ch) {
                return (0, '?');
            }
        }
        (0, ch)
    }

    pub fn glyph_advance(&self, ch: char, font_size: Fx) -> Fx {
        let (font_idx, resolved) = self.resolve_char_or_fallback(ch);
        let entry = &self.faces[font_idx];
        let gid = entry.face.glyph_index(resolved).unwrap_or(GlyphId(0));
        let adv = entry.face.glyph_hor_advance(gid).unwrap_or(0) as i64;
        let raw = (adv * font_size.raw() as i64) / entry.units_per_em;
        Fx::from_raw(raw as i32)
    }

    /// Shape text with per-character font fallback using rustybuzz.
    pub fn shape_text(&self, text: &str, font_size: Fx) -> Vec<ShapedGlyph> {
        self.shape_text_dir(text, font_size, false)
    }

    fn sanitize_missing_text<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        let needs_fallback = text.chars().any(|ch| {
            if !ch.is_control() && !self.has_glyph(ch) {
                self.warn_missing_glyph(ch);
                Self::is_cjk_char(ch)
            } else {
                false
            }
        });
        if needs_fallback {
            let mut s = String::with_capacity(text.len());
            for ch in text.chars() {
                if !ch.is_control() && !self.has_glyph(ch) && Self::is_cjk_char(ch) {
                    s.push('?');
                } else {
                    s.push(ch);
                }
            }
            std::borrow::Cow::Owned(s)
        } else {
            std::borrow::Cow::Borrowed(text)
        }
    }

    /// Shape text with bidi run splitting/reordering (`rtl_base = true` for RTL base direction).
    pub fn shape_text_dir(&self, text: &str, font_size: Fx, rtl_base: bool) -> Vec<ShapedGlyph> {
        let sanitized = self.sanitize_missing_text(text);
        let text = sanitized.as_ref();

        // Split into contiguous (font_idx, is_rtl) runs in logical order.
        // Neutral characters (spaces/punctuation) inherit neighboring RTL direction so
        // multi-word Arabic/Hebrew phrases stay together and reorder properly.
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut char_rtl = vec![false; chars.len()];
        for (i, &(_, ch)) in chars.iter().enumerate() {
            if is_rtl_char(ch) {
                char_rtl[i] = true;
            } else if is_bidi_neutral(ch) {
                let prev_rtl = i > 0 && char_rtl[i - 1];
                let next_rtl = chars[i + 1..]
                    .iter()
                    .find(|&&(_, nc)| !is_bidi_neutral(nc))
                    .is_some_and(|&(_, nc)| is_rtl_char(nc));
                char_rtl[i] = (prev_rtl && next_rtl) || (rtl_base && (prev_rtl || next_rtl));
            }
        }

        let mut runs: Vec<(usize, bool, &str)> = Vec::new();
        let mut run_start = 0;
        let mut run_key: Option<(usize, bool)> = None;

        for (i, &(idx, ch)) in chars.iter().enumerate() {
            let rtl = char_rtl[i];
            let font_idx = if rtl && is_bidi_neutral(ch) {
                run_key
                    .map(|k| k.0)
                    .unwrap_or_else(|| self.resolve_font_for_char(ch).unwrap_or(0))
            } else {
                self.resolve_font_for_char(ch).unwrap_or(0)
            };
            let key = (font_idx, rtl);
            match run_key {
                Some(cur) if cur != key => {
                    runs.push((cur.0, cur.1, &text[run_start..idx]));
                    run_start = idx;
                    run_key = Some(key);
                }
                None => {
                    run_start = idx;
                    run_key = Some(key);
                }
                _ => {}
            }
        }
        if let Some(cur) = run_key
            && run_start < text.len()
        {
            runs.push((cur.0, cur.1, &text[run_start..]));
        }

        if rtl_base && runs.len() > 1 {
            runs.reverse();
        } else {
            // Even in LTR base, reverse contiguous RTL spans so multi-word RTL phrases order RTL.
            let mut i = 0;
            while i < runs.len() {
                if runs[i].1 {
                    let start = i;
                    while i < runs.len() && runs[i].1 {
                        i += 1;
                    }
                    runs[start..i].reverse();
                } else {
                    i += 1;
                }
            }
        }

        let mut out = Vec::new();
        for (font_idx, is_rtl, slice) in runs {
            self.shape_run(font_idx, slice, font_size, is_rtl, &mut out);
        }
        out
    }

    fn shape_run(
        &self,
        font_idx: usize,
        slice: &str,
        font_size: Fx,
        rtl: bool,
        out: &mut Vec<ShapedGlyph>,
    ) {
        let entry = &self.faces[font_idx];
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(slice);
        buffer.guess_segment_properties();
        if rtl {
            buffer.set_direction(rustybuzz::Direction::RightToLeft);
        }
        let shaped = rustybuzz::shape(entry.buzz_face(), &[], buffer);
        let scale = font_size.raw() as i64;
        let upem = entry.units_per_em;

        for (info, pos) in shaped
            .glyph_infos()
            .iter()
            .zip(shaped.glyph_positions().iter())
        {
            let x_adv = Fx::from_raw(((pos.x_advance as i64 * scale) / upem) as i32);
            let x_off = Fx::from_raw(((pos.x_offset as i64 * scale) / upem) as i32).to_int_round();
            let y_off = Fx::from_raw(((pos.y_offset as i64 * scale) / upem) as i32).to_int_round();
            out.push(ShapedGlyph {
                font_idx,
                gid: GlyphId(info.glyph_id as u16),
                x_advance: x_adv,
                x_offset: x_off,
                y_offset: y_off,
            });
        }
    }

    pub fn rasterize_char(&mut self, ch: char, font_size: Fx) -> &RasterizedGlyph {
        let (font_idx, resolved) = self.resolve_char_or_fallback(ch);
        let gid = self.faces[font_idx]
            .face
            .glyph_index(resolved)
            .unwrap_or(GlyphId(0));
        self.rasterize_glyph_id(font_idx, gid, font_size)
    }

    pub fn rasterize_glyph_id(
        &mut self,
        font_idx: usize,
        gid: GlyphId,
        font_size: Fx,
    ) -> &RasterizedGlyph {
        let key = (font_idx, gid.0, font_size.raw());
        if !self.cache.contains_key(&key) {
            let glyph = self.rasterize_glyph(font_idx, gid, font_size);
            self.cache.insert(key, glyph);
        }
        &self.cache[&key]
    }

    fn rasterize_glyph(&self, font_idx: usize, gid: GlyphId, font_size: Fx) -> RasterizedGlyph {
        let entry = &self.faces[font_idx];
        let adv = entry.face.glyph_hor_advance(gid).unwrap_or(0) as i64;
        let advance_px = Fx::from_raw(((adv * font_size.raw() as i64) / entry.units_per_em) as i32);

        let mut builder = IntOutlineCollector {
            scale_raw: font_size.raw() as i64,
            units_per_em: entry.units_per_em,
            edges: Vec::new(),
            start: (0, 0),
            cur: (0, 0),
        };
        if entry.face.outline_glyph(gid, &mut builder).is_none() || builder.edges.is_empty() {
            return RasterizedGlyph {
                width: 0,
                height: 0,
                bearing_x: 0,
                bearing_y: 0,
                advance_px,
                alpha: Vec::new(),
            };
        }

        let (px_x0, px_y0, width, height, alpha) = rasterize_edges(&builder.edges);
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

fn is_bidi_neutral(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t' | '-' | ',' | '.' | '!' | '?' | ':' | ';' | '(' | ')' | '"' | '\''
    )
}

fn load_system_fallback_fonts() -> Vec<&'static [u8]> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        dirs.push("/System/Library/Fonts/Supplemental".into());
        dirs.push("/System/Library/Fonts".into());
        dirs.push("/Library/Fonts".into());
    }
    #[cfg(target_os = "linux")]
    {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
    }
    #[cfg(target_os = "windows")]
    {
        dirs.push(r"C:\Windows\Fonts".into());
    }
    let mut out = Vec::new();
    for dir in dirs {
        collect_ttf_in_dir(&dir, &mut out, 16);
        if out.len() >= 16 {
            break;
        }
    }
    out
}

fn collect_ttf_in_dir(dir: &std::path::Path, out: &mut Vec<&'static [u8]>, limit: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        if out.len() >= limit {
            break;
        }
        let p = ent.path();
        if p.is_dir() {
            collect_ttf_in_dir(&p, out, limit);
        } else if p
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ttf"))
            && let Ok(bytes) = std::fs::read(&p)
            && Face::parse(&bytes, 0).is_ok()
        {
            out.push(Box::leak(bytes.into_boxed_slice()));
        }
    }
}

fn is_rtl_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x0590..=0x05FF
            | 0x0600..=0x06FF
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

/// 4x4 supersampled non-zero winding scanline rasterizer over 26.6 fixed-point edges.
pub(crate) fn rasterize_edges(edges: &[(i64, i64, i64, i64)]) -> (i32, i32, i32, i32, Vec<u8>) {
    if edges.is_empty() {
        return (0, 0, 0, 0, Vec::new());
    }
    let mut min_x = i64::MAX;
    let mut max_x = i64::MIN;
    let mut min_y = i64::MAX;
    let mut max_y = i64::MIN;
    for &(x0, y0, x1, y1) in edges {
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
        return (0, 0, 0, 0, Vec::new());
    }

    let sub_w = width * 4;
    let sub_h = height * 4;
    let origin_x_26_6 = (px_x0 as i64) * 64;
    let origin_y_26_6 = (px_y0 as i64) * 64;
    let mut counts = vec![0u8; (width * height) as usize];

    let mut crossings: Vec<(i64, i8)> = Vec::new();
    for sy in 0..sub_h {
        let scan_y = origin_y_26_6 + (sy as i64) * 16 + 8;
        crossings.clear();

        for &(x0, y0, x1, y1) in edges {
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

    (px_x0, px_y0, width, height, alpha)
}

impl TextMeasurer for EmbeddedFont {
    fn measure_text(&self, text: &str, font_size: Fx, _weight: FontWeight) -> Fx {
        let mut sum = Fx::ZERO;
        let mut run_start = 0;
        let mut run_font: Option<usize> = None;
        let measure_run = |font_idx: usize, slice: &str| -> Fx {
            let entry = &self.faces[font_idx];
            let mut buffer = rustybuzz::UnicodeBuffer::new();
            buffer.push_str(slice);
            let shaped = rustybuzz::shape(entry.buzz_face(), &[], buffer);
            let scale = font_size.raw() as i64;
            let upem = entry.units_per_em;
            let mut acc = 0i32;
            for pos in shaped.glyph_positions() {
                acc += ((pos.x_advance as i64 * scale) / upem) as i32;
            }
            Fx::from_raw(acc)
        };

        let sanitized = self.sanitize_missing_text(text);
        let text = sanitized.as_ref();
        for (idx, ch) in text.char_indices() {
            let f = self.resolve_font_for_char(ch).unwrap_or(0);
            match run_font {
                Some(cur) if cur != f => {
                    sum += measure_run(cur, &text[run_start..idx]);
                    run_start = idx;
                    run_font = Some(f);
                }
                None => {
                    run_start = idx;
                    run_font = Some(f);
                }
                _ => {}
            }
        }
        if let Some(cur) = run_font
            && run_start < text.len()
        {
            sum += measure_run(cur, &text[run_start..]);
        }
        sum
    }

    fn line_height(&self, font_size: Fx, specified: Option<Fx>) -> Fx {
        let primary = &self.faces[0];
        specified.unwrap_or_else(|| {
            let h = (primary.face.ascender() as i64 - primary.face.descender() as i64
                + primary.face.line_gap() as i64)
                * font_size.raw() as i64
                / primary.units_per_em;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_font_and_shaping() {
        let font = EmbeddedFont::new();
        let sz = Fx::from_int(16);
        let wi = font.measure_text("iiii", sz, FontWeight::Normal);
        let ww = font.measure_text("WWWW", sz, FontWeight::Normal);
        assert!(
            wi < ww,
            "proportional i ({wi}) must be narrower than W ({ww})"
        );
        let shaped = font.shape_text("Hello", sz);
        assert_eq!(shaped.len(), 5);
        assert_eq!(shaped[0].font_idx, 0);
    }

    #[test]
    fn rtl_bidi_reorders_mixed_runs() {
        let font = EmbeddedFont::new();
        let sz = Fx::from_int(16);
        let ltr = font.shape_text_dir("ab\u{0627}\u{0628}", sz, false);
        let rtl = font.shape_text_dir("ab\u{0627}\u{0628}", sz, true);
        assert!(ltr.len() >= 4);
        assert!(rtl.len() >= 4);
        // Under RTL base direction, visual order places the Arabic run before the Latin run.
        assert_ne!(ltr[0].gid, rtl[0].gid);
    }

    #[cfg(not(feature = "cjk"))]
    #[test]
    fn missing_cjk_glyph_logs_and_falls_back_to_question_mark() {
        let font = EmbeddedFont::new();
        let sz = Fx::from_int(16);
        let shaped = font.shape_text("한", sz);
        let q_shaped = font.shape_text("?", sz);
        assert_eq!(shaped[0].gid, q_shaped[0].gid);
        assert_ne!(shaped[0].gid, GlyphId(0));
        assert_eq!(font.missing_glyph_warnings(), vec!['한' as u32]);
    }

    #[cfg(feature = "cjk")]
    #[test]
    fn cjk_fallback_selects_cjk_font() {
        let mut font = EmbeddedFont::new();
        let sz = Fx::from_int(16);
        let shaped = font.shape_text("A中", sz);
        assert_eq!(shaped.len(), 2);
        assert_eq!(shaped[0].font_idx, 0);
        assert_eq!(shaped[1].font_idx, 2);
        let g = font.rasterize_glyph_id(shaped[1].font_idx, shaped[1].gid, sz);
        assert!(g.width > 0 && g.height > 0);
    }
}
