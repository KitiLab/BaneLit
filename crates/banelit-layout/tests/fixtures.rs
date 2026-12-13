use std::fs;
use std::path::Path;

use banelit_core::css::{InteractionState, cascade, parse_css};
use banelit_core::fx::Fx;
use banelit_core::html::parse_html;
use banelit_layout::{FixedMeasurer, dump_layout, layout_document};

#[test]
fn all_layout_fixtures_match_expected() {
    let fixtures_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let mut entries: Vec<_> = fs::read_dir(&fixtures_dir)
        .expect("read fixtures dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("html"))
        .collect();
    entries.sort();
    assert!(
        entries.len() >= 10,
        "expected at least 10 fixtures, found {}",
        entries.len()
    );

    let measurer = FixedMeasurer;
    for html_path in entries {
        let expected_path = html_path.with_extension("expected");
        let name = html_path.file_name().unwrap().to_string_lossy();
        let src = fs::read_to_string(&html_path).expect("read html");
        let expected = fs::read_to_string(&expected_path)
            .expect("read expected")
            .replace("\r\n", "\n");

        let doc = parse_html(&name, &src).unwrap_or_else(|d| panic!("{name}: {d}"));
        let mut sheets = Vec::new();
        for sb in &doc.styles {
            sheets.push(
                parse_css(&name, &sb.css, sb.start_line).unwrap_or_else(|d| panic!("{name}: {d}")),
            );
        }
        let styles = cascade(&doc, &sheets, &InteractionState::default());
        let root = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &measurer,
        )
        .expect("layout root");
        let actual = dump_layout(&root);
        assert_eq!(actual, expected, "fixture mismatch for {name}");
    }
}
