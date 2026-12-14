use std::fs;
use std::path::PathBuf;

use banelit_core::css::{InteractionState, cascade, parse_css};
use banelit_core::fx::Fx;
use banelit_core::host::NativeHost;
use banelit_core::html::parse_html;
use banelit_layout::{FixedMeasurer, layout_document};
use banelit_raster::render_html;
use banelit_shell::BaneLitApp;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn all_v1_example_apps_parse_layout_and_render() {
    for rel in [
        "apps/notes/index.html",
        "apps/notes-cjk/index.html",
        "apps/todo/index.html",
        "apps/calculator/index.html",
    ] {
        let p = repo_path(rel);
        let src = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let doc = parse_html(rel, &src).unwrap_or_else(|d| panic!("parse {rel}: {d}"));
        let mut sheets = Vec::new();
        for sb in &doc.styles {
            sheets.push(
                parse_css(rel, &sb.css, sb.start_line).unwrap_or_else(|d| panic!("css {rel}: {d}")),
            );
        }
        let styles = cascade(&doc, &sheets, &InteractionState::default());
        assert!(
            layout_document(
                &doc,
                &styles,
                Fx::from_int(800),
                Fx::from_int(600),
                &FixedMeasurer
            )
            .is_some(),
            "layout failed for {rel}"
        );
        let fb = render_html(rel, &src, 400, 300).unwrap_or_else(|d| panic!("render {rel}: {d}"));
        assert!(
            fb.pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| *px != [255, 255, 255, 255]),
            "blank render for {rel}"
        );

        let storage = std::env::temp_dir().join("banelit_compat_test.tsv");
        let _ = fs::remove_file(&storage);
        let mut app = BaneLitApp::from_html(
            rel,
            &src,
            storage,
            800,
            600,
            Box::new(NativeHost::default()),
        )
        .unwrap_or_else(|d| panic!("app init {rel}: {d}"));
        app.render_if_needed();
    }
}
