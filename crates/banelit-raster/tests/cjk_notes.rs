#![cfg(feature = "cjk")]

use std::fs;
use std::path::Path;

use banelit_core::fx::Fx;
use banelit_core::html::parse_html;
use banelit_raster::{EmbeddedFont, render_html_scaled};

#[test]
fn cjk_sample_text_has_no_missing_glyphs() {
    let font = EmbeddedFont::new();
    let samples = [
        "中文测试笔记：这是一段用于验证跨平台字节级确定性渲染与自动换行的中文文本内容。在此输入笔记，已保存，未保存，已加载。",
        "日本語ノート：ひらがな・カタカナ・漢字が同じピクセルで描画されます。メモを入力。",
        "한국어 노트: 안녕하세요, 반갑습니다. 메모 입력.",
    ];
    for s in samples {
        for ch in s.chars().filter(|c| !c.is_whitespace()) {
            assert!(
                font.has_glyph(ch),
                "missing glyph for CJK char {ch:?} (U+{:04X})",
                ch as u32
            );
        }
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let html_path = root.join("apps/notes-cjk/index.html");
    let src = fs::read_to_string(&html_path).expect("read cjk notes html");
    let doc = parse_html("notes-cjk.html", &src).expect("parse cjk notes html");
    for node in &doc.nodes {
        if let banelit_core::dom::NodeKind::Text(t) = &node.kind {
            for ch in t.chars().filter(|c| !c.is_whitespace()) {
                assert!(
                    font.has_glyph(ch),
                    "missing glyph in notes-cjk HTML for {ch:?} (U+{:04X})",
                    ch as u32
                );
            }
        }
    }
}

#[test]
fn all_11172_hangul_syllables_and_jamo_have_glyphs() {
    let font = EmbeddedFont::new();
    let mut count = 0usize;
    for cp in 0xAC00u32..=0xD7A3u32 {
        let ch = char::from_u32(cp).unwrap();
        assert!(
            font.has_glyph(ch),
            "missing Hangul syllable {ch:?} (U+{cp:04X})"
        );
        count += 1;
    }
    assert_eq!(count, 11_172);
    for cp in 0x3131u32..=0x3163u32 {
        let ch = char::from_u32(cp).unwrap();
        assert!(
            font.has_glyph(ch),
            "missing Hangul Jamo {ch:?} (U+{cp:04X})"
        );
    }
}

#[test]
fn cjk_notes_app_renders_byte_identically() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let html_path = root.join("apps/notes-cjk/index.html");
    let src = fs::read_to_string(&html_path).expect("read cjk notes html");

    for &(suffix, w, h, scale) in &[
        ("png", 480u32, 320u32, Fx::ONE),
        ("2x.png", 960, 640, Fx::from_int(2)),
    ] {
        let fb1 = render_html_scaled("notes-cjk.html", &src, w, h, scale).expect("render 1");
        let fb2 = render_html_scaled("notes-cjk.html", &src, w, h, scale).expect("render 2");
        assert_eq!(fb1.pixels, fb2.pixels);

        let png_bytes = fb1.encode_png().expect("encode png");
        let golden_path = root.join(format!("tests/golden/cjk_notes.{suffix}"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            fs::write(&golden_path, &png_bytes).expect("write cjk golden");
        } else {
            let expected = fs::read(&golden_path).unwrap_or_else(|e| {
                panic!("missing golden png {}: {e}", golden_path.display());
            });
            assert_eq!(
                png_bytes, expected,
                "CJK notes golden PNG mismatch ({suffix})"
            );
        }
    }
}
