use std::fs;
use std::path::Path;

use banelit_core::fx::Fx;
use banelit_raster::render_html_scaled;

#[test]
fn golden_png_renders_are_deterministic_and_match() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("read golden dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("html"))
        .collect();
    entries.sort();
    assert!(entries.len() >= 6);

    for html_path in entries {
        let name = html_path.file_name().unwrap().to_string_lossy();
        let src = fs::read_to_string(&html_path).expect("read html");

        for &(suffix, w, h, scale) in &[
            ("png", 400u32, 300u32, Fx::ONE),
            ("2x.png", 800, 600, Fx::from_int(2)),
        ] {
            let fb1 = render_html_scaled(&name, &src, w, h, scale).expect("render 1");
            let fb2 = render_html_scaled(&name, &src, w, h, scale).expect("render 2");
            assert_eq!(
                fb1.pixels, fb2.pixels,
                "non-deterministic pixels for {name} ({suffix})"
            );
            assert!(
                fb1.pixels
                    .chunks_exact(4)
                    .any(|px| px != [255, 255, 255, 255]),
                "rendered image for {name} ({suffix}) is blank"
            );

            let png_bytes = fb1.encode_png().expect("encode png");
            let stem = html_path.file_stem().unwrap().to_string_lossy();
            let golden_path = dir.join(format!("{stem}.{suffix}"));
            if std::env::var_os("UPDATE_GOLDEN").is_some() {
                fs::write(&golden_path, &png_bytes).expect("write golden");
            } else {
                let expected = fs::read(&golden_path).unwrap_or_else(|e| {
                    panic!("missing golden png {}: {e}", golden_path.display());
                });
                assert_eq!(
                    png_bytes, expected,
                    "golden PNG mismatch for {name} ({suffix})"
                );
            }
        }
    }
}
