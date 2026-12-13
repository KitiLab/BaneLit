#![cfg(feature = "cjk")]

use std::fs;
use std::path::Path;

use banelit_core::fx::Fx;
use banelit_raster::render_html_scaled;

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
