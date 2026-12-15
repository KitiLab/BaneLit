use banelit_core::fx::Fx;
use banelit_raster::{EmbeddedFont, render_html_scaled_with_font};

#[cfg(feature = "font-all")]
#[test]
fn every_font_pack_has_glyphs_and_renders_deterministically() {
    use banelit_raster::render_html_scaled;
    let font = EmbeddedFont::new();
    let samples = [
        ("latin", "Hello BaneLit 123!"),
        ("cjk-sc", "简体中文测试"),
        ("cjk-tc", "繁體中文測試"),
        ("cjk-jp", "日本語ひらがなカタカナ"),
        ("cjk-kr", "한국어 뷁 ㄱㄴㅏ"),
        ("emoji", "😀🚀🔥"),
        ("arabic", "مرحبا بالعالم"),
        ("hebrew", "שָׁלוֹם עוֹלָם"),
        ("indic-deva", "नमस्ते क्षत्रिय"),
        ("indic-beng", "বাংলা"),
        ("indic-tamil", "தமிழ்"),
        ("indic-telugu", "తెలుగు"),
        ("indic-guj", "ગુજરાતી"),
        ("indic-mlym", "മലയാളം"),
        ("indic-guru", "ਪੰਜਾਬੀ"),
        ("thai", "สวัสดีครับ"),
        ("cyr-grk-vi", "Привет Ελλάδα Tiếng Việt"),
        ("symbols", "← → ★ ✓"),
        ("math", "∑ ∫ √ ∞ ≠ ≤ ≥"),
    ];

    for (pack, text) in samples {
        for ch in text.chars().filter(|c| !c.is_whitespace()) {
            assert!(
                font.has_glyph(ch),
                "pack `{pack}` missing glyph for {ch:?} (U+{:04X})",
                ch as u32
            );
        }
        let html = format!(
            r#"<!DOCTYPE html><html><head><style>body {{ background: #ffffff; color: #111111; }}</style></head><body><p>{text}</p></body></html>"#
        );
        let fb1 = render_html_scaled("pack.html", &html, 320, 80, Fx::ONE).expect("render 1");
        let fb2 = render_html_scaled("pack.html", &html, 320, 80, Fx::ONE).expect("render 2");
        assert_eq!(fb1.pixels, fb2.pixels, "pack `{pack}` non-deterministic");
        assert!(
            fb1.pixels.chunks(4).any(|px| px[0] < 240),
            "pack `{pack}` rendered blank pixels"
        );
    }

    // Missing unassigned supplementary PUA glyph check
    assert!(!font.has_glyph('\u{10FFFD}'));
}

#[cfg(feature = "font-all")]
#[test]
fn arabic_hebrew_bidi_and_indic_shaping_produce_shaped_glyphs() {
    let font = EmbeddedFont::new();
    let sz = Fx::from_int(18);

    // Arabic joining + RTL multi-word phrase
    let ar = font.shape_text_dir("مرحبا بالعالم", sz, true);
    assert!(ar.len() >= 10);
    assert!(ar.iter().all(|g| g.gid.0 != 0));

    // Mixed LTR + multi-word Arabic in LTR base still keeps Arabic phrase RTL
    let mixed = font.shape_text_dir("Hi مرحبا بالعالم!", sz, false);
    assert!(mixed.len() >= 13);

    // Hebrew with niqqud vowel points
    let he = font.shape_text_dir("שָׁלוֹם עוֹלָם", sz, true);
    assert!(he.len() >= 8);
    assert!(he.iter().all(|g| g.gid.0 != 0));

    // Devanagari conjunct क्ष (ka + virama + ssa -> conjunct ligature)
    let deva = font.shape_text_dir("क्षत्रिय", sz, false);
    assert!(!deva.is_empty());
    assert!(deva.iter().all(|g| g.gid.0 != 0));
}

#[cfg(not(feature = "font-all"))]
#[test]
fn runtime_font_packs_match_golden_pixels_without_compile_features() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("apps/notes-cjk/index.html")).unwrap();
    let mut font = EmbeddedFont::new();
    for file in [
        "MPLUS1p-Regular.ttf",
        "NotoSansSC-Regular.ttf",
        "NotoSansKR-Regular.ttf",
    ] {
        let bytes = std::fs::read(root.join("assets/fonts").join(file)).unwrap();
        font.add_font_bytes(bytes).unwrap();
    }
    let fb =
        render_html_scaled_with_font("notes-cjk.html", &src, 480, 320, Fx::ONE, &mut font).unwrap();
    let png = fb.encode_png().unwrap();
    let golden = std::fs::read(root.join("tests/golden/cjk_notes.png")).unwrap();
    assert_eq!(png, golden);
}
