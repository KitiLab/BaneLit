use std::fs;
use std::path::Path;

use banelit_core::host::NativeHost;
use banelit_shell::{BaneLitApp, SpecialKey, UiEvent, load_events, save_events};

#[test]
fn notes_app_interactive_flow_and_replay() {
    let html_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/notes/index.html");
    let src = fs::read_to_string(&html_path).expect("read notes index.html");
    let storage1 = std::env::temp_dir().join("banelit_notes_test_1.tsv");
    let storage2 = std::env::temp_dir().join("banelit_notes_test_2.tsv");
    let trace_path = std::env::temp_dir().join("banelit_notes_trace.txt");
    let _ = fs::remove_file(&storage1);
    let _ = fs::remove_file(&storage2);
    let _ = fs::remove_file(&trace_path);

    let storage_perms = banelit_core::permissions::PermissionPolicy {
        storage: true,
        ..Default::default()
    };
    let mut app1 = BaneLitApp::from_html_with_permissions(
        "index.html",
        &src,
        storage1.clone(),
        1280,
        720,
        Box::new(NativeHost::new(7)),
        storage_perms,
    )
    .expect("init notes app");

    // Click title input (x=400, y=40), select all, type new title
    app1.handle_event(UiEvent::Click { x: 400, y: 40 });
    app1.handle_event(UiEvent::KeySpecial {
        key: SpecialKey::SelectAll,
        shift: false,
    });
    for ch in "My Note".chars() {
        app1.handle_event(UiEvent::KeyChar { ch });
    }
    app1.render_if_needed();

    // Save trace and replay on fresh app2
    save_events(&trace_path, &app1.recorded_events).expect("save trace");
    let loaded = load_events(&trace_path).expect("load trace");

    let mut app2 = BaneLitApp::from_html(
        "index.html",
        &src,
        storage2.clone(),
        1280,
        720,
        Box::new(NativeHost::new(7)),
    )
    .expect("init app2");
    for ev in loaded {
        app2.handle_event(ev);
    }
    app2.render_if_needed();

    assert_eq!(app1.fb.pixels, app2.fb.pixels, "replay pixels must match");
    let title_id = app1.state.doc.get_element_by_id("note-title").unwrap();
    assert_eq!(
        app1.state.doc.get_attribute(title_id, "value"),
        Some("My Note")
    );

    // Test continuous virtualized wheel scroll on sidebar (#note-list-scroll)
    app1.handle_event(UiEvent::MouseMove { x: 100, y: 200 });
    app1.handle_event(UiEvent::Scroll { dy: 3000 });
    let row0 = app1.state.doc.get_element_by_id("row-0").unwrap();
    let row0_txt_id = app1.state.doc.node(row0).children[0];
    if let banelit_core::dom::NodeKind::Text(t) = &app1.state.doc.node(row0_txt_id).kind {
        assert_eq!(t, "Note 101");
    } else {
        panic!("expected text in row-0 after scroll");
    }

    // Test search filter, dialog reopen, and persisted theme
    let search_id = app1.state.doc.get_element_by_id("search-input").unwrap();
    app1.state.doc.set_attribute(search_id, "value", "Note 999");
    app1.js
        .dispatch_event(search_id, "input", &mut app1.state)
        .unwrap();
    let row0 = app1.state.doc.get_element_by_id("row-0").unwrap();
    let row0_txt_id = app1.state.doc.node(row0).children[0];
    if let banelit_core::dom::NodeKind::Text(t) = &app1.state.doc.node(row0_txt_id).kind {
        assert_eq!(t, "Note 999");
    } else {
        panic!("expected text in row-0");
    }

    // Dialog open -> cancel -> reopen -> confirm
    let del_btn = app1.state.doc.get_element_by_id("delete-btn").unwrap();
    let cancel_btn = app1.state.doc.get_element_by_id("cancel-delete").unwrap();
    let dlg = app1.state.doc.get_element_by_id("confirm-dialog").unwrap();
    app1.js
        .dispatch_event(del_btn, "click", &mut app1.state)
        .unwrap();
    assert_eq!(app1.state.doc.get_attribute(dlg, "open"), Some("true"));
    app1.js
        .dispatch_event(cancel_btn, "click", &mut app1.state)
        .unwrap();
    assert_eq!(app1.state.doc.get_attribute(dlg, "open"), None);
    app1.js
        .dispatch_event(del_btn, "click", &mut app1.state)
        .unwrap();
    assert_eq!(app1.state.doc.get_attribute(dlg, "open"), Some("true"));

    // Theme toggle persists to storage
    let theme_btn = app1.state.doc.get_element_by_id("theme-btn").unwrap();
    app1.js
        .dispatch_event(theme_btn, "click", &mut app1.state)
        .unwrap();
    assert_eq!(
        app1.state.storage.get("theme").map(String::as_str),
        Some("dark")
    );

    let _ = fs::remove_file(&storage1);
    let _ = fs::remove_file(&storage2);
    let _ = fs::remove_file(&trace_path);
}

#[test]
fn nested_overflow_scroll_container_scrolls_and_hit_tests() {
    let html = r#"<!DOCTYPE html>
<html>
<head>
<style>
.outer { width: 200px; height: 100px; overflow: scroll; }
.row { height: 50px; background-color: #eeeeee; }
.target { height: 50px; background-color: #2b6cb0; }
</style>
</head>
<body>
  <div id="scroller" class="outer">
    <div class="row">A</div>
    <div class="row">B</div>
    <div id="target" class="target">C</div>
  </div>
  <div id="out">none</div>
<script>
document.getElementById("target").addEventListener("click", () => {
  document.getElementById("out").textContent = "hit";
});
</script>
</body>
</html>"#;
    let storage = std::env::temp_dir().join("banelit_nested_scroll.tsv");
    let _ = fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "scroll.html",
        html,
        storage.clone(),
        400,
        300,
        Box::new(NativeHost::new(1)),
    )
    .unwrap();

    // Move inside #scroller and scroll down 50px so #target moves from y=100..150 to y=50..100
    app.handle_event(UiEvent::MouseMove { x: 50, y: 70 });
    app.handle_event(UiEvent::Scroll { dy: 50 });
    let scroller = app.state.doc.get_element_by_id("scroller").unwrap();
    assert_eq!(app.state.scroll_offsets.get(&scroller).copied(), Some(50));

    // Clicking at (50, 70) now hits #target!
    app.handle_event(UiEvent::Click { x: 50, y: 70 });
    app.render_if_needed();
    // Scrollbar thumb is painted on the right edge of #scroller (x=193..198, y=50..100)
    let thumb_px = (75 * 400 + 195) * 4;
    assert_ne!(
        app.fb.pixels[thumb_px..thumb_px + 3],
        [255, 255, 255],
        "scrollbar thumb should be painted"
    );
    let out = app.state.doc.get_element_by_id("out").unwrap();
    let out_txt = app.state.doc.node(out).children[0];
    if let banelit_core::dom::NodeKind::Text(t) = &app.state.doc.node(out_txt).kind {
        assert_eq!(t, "hit");
    } else {
        panic!("expected text in #out");
    }

    // Click track above thumb (x=195, y=10) -> page up back to 0
    app.handle_event(UiEvent::Click { x: 195, y: 10 });
    assert_eq!(app.state.scroll_offsets.get(&scroller).copied(), Some(0));

    // Click track below thumb (x=195, y=90) -> page down to 50 (clamped to max_scroll)
    app.handle_event(UiEvent::Click { x: 195, y: 90 });
    assert_eq!(app.state.scroll_offsets.get(&scroller).copied(), Some(50));

    // Drag thumb from y=80 up to y=10 -> scrolls back to 0
    app.handle_event(UiEvent::Click { x: 195, y: 80 });
    app.handle_event(UiEvent::MouseMove { x: 195, y: 10 });
    app.handle_event(UiEvent::MouseUp { x: 195, y: 10 });
    assert_eq!(app.state.scroll_offsets.get(&scroller).copied(), Some(0));
    let _ = fs::remove_file(&storage);
}

#[test]
fn dpi_scaling_layout_raster_and_input_at_all_factors() {
    let html = r#"<!DOCTYPE html>
<html>
<head>
<style>
.box { width: 200px; height: 100px; background-color: #ff0000; }
</style>
</head>
<body>
  <div id="btn" class="box">Hi</div>
  <div id="out">0</div>
<script>
let n = 0;
document.getElementById("btn").addEventListener("click", () => {
  n++;
  document.getElementById("out").textContent = String(n);
});
</script>
</body>
</html>"#;

    // 1x (64), 1.25x (80), 1.5x (96), 2x (128)
    for &(raw_fx, fb_w, fb_h, exp_w, exp_h) in &[
        (64i32, 400u32, 300u32, 200i32, 100i32),
        (80, 500, 375, 250, 125),
        (96, 600, 450, 300, 150),
        (128, 800, 600, 400, 200),
    ] {
        let storage = std::env::temp_dir().join(format!("banelit_dpi_{raw_fx}.tsv"));
        let _ = fs::remove_file(&storage);
        let mut app = BaneLitApp::from_html(
            "dpi.html",
            html,
            storage.clone(),
            fb_w,
            fb_h,
            Box::new(NativeHost::new(1)),
        )
        .unwrap();
        app.handle_event(UiEvent::SetScaleFactor { raw_fx });
        app.render_if_needed();

        // Logical layout box stays 200x100
        let root = app.layout.as_ref().unwrap();
        assert_eq!(root.children[0].width, banelit_core::fx::Fx::from_int(200));
        assert_eq!(root.children[0].height, banelit_core::fx::Fx::from_int(100));

        // Rasterized physical pixel inside (exp_w - 5, exp_h - 5) is red; outside (exp_w + 5, 5) is white
        let px_inside = ((exp_h as usize - 5) * fb_w as usize + (exp_w as usize - 5)) * 4;
        assert_eq!(app.fb.pixels[px_inside..px_inside + 3], [255, 0, 0]);
        let px_outside = (5 * fb_w as usize + (exp_w as usize + 5)) * 4;
        assert_eq!(app.fb.pixels[px_outside..px_outside + 3], [255, 255, 255]);

        // Physical input hit-testing at (exp_w - 10, exp_h - 10) hits #btn; (exp_w + 10, 10) misses
        app.handle_event(UiEvent::Click {
            x: exp_w - 10,
            y: exp_h - 10,
        });
        app.handle_event(UiEvent::Click {
            x: exp_w + 10,
            y: 10,
        });
        let out = app.state.doc.get_element_by_id("out").unwrap();
        let out_txt = app.state.doc.node(out).children[0];
        if let banelit_core::dom::NodeKind::Text(t) = &app.state.doc.node(out_txt).kind {
            assert_eq!(t, "1", "scale raw_fx={raw_fx} click hit count mismatch");
        } else {
            panic!("expected text in #out");
        }
        let _ = fs::remove_file(&storage);
    }
}

#[test]
fn ime_preedit_and_commit_renders_underline_and_commits_text() {
    let html = r#"<!DOCTYPE html>
<html>
<head>
<style>
.inp { display: block; width: 300px; height: 32px; padding: 4px; border: 1px solid #000; font-size: 16px; }
</style>
</head>
<body>
  <input id="box" class="inp" type="text" value="" />
</body>
</html>"#;
    let storage = std::env::temp_dir().join("banelit_ime_test.tsv");
    let _ = fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "ime.html",
        html,
        storage.clone(),
        400,
        100,
        Box::new(NativeHost::new(1)),
    )
    .unwrap();

    app.handle_event(UiEvent::Click { x: 20, y: 15 });
    app.render_if_needed();
    let baseline = app.fb.pixels.clone();

    // Preedit draws underlined text without committing value yet
    app.handle_event(UiEvent::ImePreedit {
        text: "nihon".to_string(),
    });
    app.render_if_needed();
    assert_ne!(app.fb.pixels, baseline, "preedit must paint pixels");
    let box_id = app.state.doc.get_element_by_id("box").unwrap();
    assert_eq!(app.state.doc.get_attribute(box_id, "value"), Some(""));

    // Commit inserts text and clears preedit
    app.handle_event(UiEvent::ImeCommit {
        text: "cafe".to_string(),
    });
    app.render_if_needed();
    assert_eq!(app.state.doc.get_attribute(box_id, "value"), Some("cafe"));
    assert!(app.ime_preedit.is_empty());
    let _ = fs::remove_file(&storage);
}
