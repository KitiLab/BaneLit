use std::fs;
use std::path::PathBuf;

use banelit_core::host::NativeHost;
use banelit_shell::{BaneLitApp, load_events, save_events_redacted};

fn app_from_repo(rel: &str) -> BaneLitApp {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    let src = fs::read_to_string(&path).expect("read example app");
    let storage = std::env::temp_dir().join("banelit_dx_test.storage.tsv");
    let _ = fs::remove_file(&storage);
    BaneLitApp::from_html(
        &path.to_string_lossy(),
        &src,
        storage,
        1280,
        720,
        Box::new(NativeHost::default()),
    )
    .expect("init app")
}

#[test]
fn calculator_test_by_role_and_label_and_redacted_replay() {
    let mut app = app_from_repo("apps/calculator/index.html");
    assert!(app.click_by_role_and_label("button", "7"));
    assert!(app.click_by_role_and_label("button", "+"));
    assert!(app.click_by_role_and_label("button", "5"));
    assert!(app.click_by_role_and_label("button", "="));
    assert!(app.find_by_role_and_label("status", "Result: 12").is_some());

    let trace = std::env::temp_dir().join("banelit_calc_redacted.trace");
    save_events_redacted(&trace, &app.recorded_events).expect("save redacted trace");
    let loaded = load_events(&trace).expect("load trace");
    assert!(!loaded.is_empty());

    let mut replayed = app_from_repo("apps/calculator/index.html");
    for ev in loaded {
        replayed.handle_event(ev);
    }
    replayed.render_if_needed();
    assert!(
        replayed
            .find_by_role_and_label("status", "Result: 12")
            .is_some()
    );
    let _ = fs::remove_file(&trace);
}

#[test]
fn todo_type_and_add_by_role_and_label() {
    let mut app = app_from_repo("apps/todo/index.html");
    assert!(app.type_by_role_and_label("textbox", "New task", "SecretTask"));
    assert!(app.click_by_role_and_label("button", "Add"));

    let trace = std::env::temp_dir().join("banelit_todo_redacted.trace");
    save_events_redacted(&trace, &app.recorded_events).expect("save redacted trace");
    let raw = fs::read_to_string(&trace).expect("read trace");
    assert!(!raw.contains(&format!("char {}", 'S' as u32)));
    let _ = fs::remove_file(&trace);
}

#[test]
fn ime_preedit_and_commit_updates_focused_input() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/todo/index.html");
    assert!(app.click_by_role_and_label("textbox", "New task"));
    app.handle_event(UiEvent::ImePreedit {
        text: "nihon".into(),
    });
    assert_eq!(app.ime_preedit, "nihon");
    app.handle_event(UiEvent::ImeCommit {
        text: "日本".into(),
    });
    assert!(app.ime_preedit.is_empty());
    let inp = app.find_by_role_and_label("textbox", "New task").unwrap();
    assert_eq!(app.state.doc.get_attribute(inp, "value"), Some("日本"));
}

#[test]
fn checkbox_label_for_border_bottom_and_text_decoration() {
    use banelit_core::host::NativeHost;

    let html = r#"<!DOCTYPE html>
<html><head><style>
.row { padding: 10px; border-bottom: 1px solid #cbd5e1; display: flex; gap: 8px; align-items: center; }
.done { text-decoration: line-through; color: #64748b; }
</style></head>
<body>
  <div class="row">
    <input id="chk" type="checkbox" />
    <label id="lbl" for="chk" class="done">Task</label>
  </div>
  <div id="out">0</div>
  <script>
    document.getElementById("chk").addEventListener("change", () => {
      document.getElementById("out").textContent = "1";
    });
  </script>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_chk_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "chk.html",
        html,
        storage.clone(),
        400,
        160,
        Box::new(NativeHost::default()),
    )
    .unwrap();

    // Click label -> forwards to checkbox, toggles checked, dispatches change
    assert!(app.click_by_role_and_label("generic", "Task"));
    let chk = app.state.doc.get_element_by_id("chk").unwrap();
    assert_eq!(app.state.doc.get_attribute(chk, "checked"), Some(""));
    app.render_if_needed();
    let out = app.state.doc.get_element_by_id("out").unwrap();
    let text_id = app.state.doc.node(out).children[0];
    match &app.state.doc.node(text_id).kind {
        banelit_core::dom::NodeKind::Text(t) => assert_eq!(t, "1"),
        _ => panic!("expected text"),
    }
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn todomvc_add_complete_filter_and_delete() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/todo/index.html");
    let badge_text = |a: &BaneLitApp| -> String {
        let id = a.state.doc.get_element_by_id("count-badge").unwrap();
        let tid = a.state.doc.node(id).children[0];
        match &a.state.doc.node(tid).kind {
            banelit_core::dom::NodeKind::Text(t) => t.clone(),
            _ => String::new(),
        }
    };
    assert_eq!(badge_text(&app), "1 left");

    // 1. Add item "Buy milk"
    assert!(app.click_by_role_and_label("textbox", "New task"));
    for ch in "Buy milk".chars() {
        app.handle_event(UiEvent::KeyChar { ch });
    }
    assert!(app.click_by_role_and_label("button", "Add"));
    assert_eq!(badge_text(&app), "2 left");
    assert!(app.state.doc.get_element_by_id("lbl-3").is_some());

    // 2. Complete item #2 ("Write docs")
    let chk2 = app.state.doc.get_element_by_id("chk-2").unwrap();
    assert!(app.click_node(chk2));
    assert_eq!(badge_text(&app), "1 left");

    // 3. Filter: Active -> only lbl-3 visible; Completed -> lbl-1 & lbl-2; All -> all 3
    let f_act = app.state.doc.get_element_by_id("f-active").unwrap();
    assert!(app.click_node(f_act));
    assert!(app.state.doc.get_element_by_id("lbl-3").is_some());
    assert!(app.state.doc.get_element_by_id("lbl-1").is_none());

    let f_done = app.state.doc.get_element_by_id("f-done").unwrap();
    assert!(app.click_node(f_done));
    assert!(app.state.doc.get_element_by_id("lbl-3").is_none());
    assert!(app.state.doc.get_element_by_id("lbl-1").is_some());
    assert!(app.state.doc.get_element_by_id("lbl-2").is_some());

    let f_all = app.state.doc.get_element_by_id("f-all").unwrap();
    assert!(app.click_node(f_all));
    assert!(app.state.doc.get_element_by_id("lbl-3").is_some());

    // 4. Open <select> popup, navigate with keyboard (Down + Enter), then Escape, then Up + Enter
    let sel = app.state.doc.get_element_by_id("sort-select").unwrap();
    assert!(app.click_node(sel));
    assert!(app.open_select.is_some());
    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Down,
        shift: false,
    });
    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Enter,
        shift: false,
    });
    assert!(app.open_select.is_none());
    assert_eq!(app.state.doc.get_attribute(sel, "value"), Some("desc"));

    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Enter,
        shift: false,
    });
    assert!(app.open_select.is_some());
    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Escape,
        shift: false,
    });
    assert!(app.open_select.is_none());
    assert_eq!(app.state.doc.get_attribute(sel, "value"), Some("desc"));

    assert!(app.click_node(sel));
    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Up,
        shift: false,
    });
    app.handle_event(UiEvent::KeySpecial {
        key: banelit_shell::SpecialKey::Enter,
        shift: false,
    });
    assert_eq!(app.state.doc.get_attribute(sel, "value"), Some("asc"));

    // 5. Delete item #3 ("Buy milk")
    let del3 = app.state.doc.get_element_by_id("del-3").unwrap();
    assert!(app.click_node(del3));
    assert!(app.state.doc.get_element_by_id("lbl-3").is_none());
    assert_eq!(badge_text(&app), "0 left");
}

#[test]
fn preact_todo_multifile_app_works_end_to_end() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/preact-todo/index.html");
    let flush = |a: &mut BaneLitApp| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.pump_async();
        a.render_if_needed();
    };
    let badge_text = |a: &BaneLitApp| -> String {
        let id = a.state.doc.get_element_by_id("count-badge").unwrap();
        let tid = a.state.doc.node(id).children[0];
        match &a.state.doc.node(tid).kind {
            banelit_core::dom::NodeKind::Text(t) => t.clone(),
            _ => String::new(),
        }
    };
    assert_eq!(badge_text(&app), "1 left");

    // 1. Add item "Ship Preact"
    assert!(app.click_by_role_and_label("textbox", "New task"));
    for ch in "Ship Preact".chars() {
        app.handle_event(UiEvent::KeyChar { ch });
    }
    assert!(app.click_by_role_and_label("button", "Add"));
    flush(&mut app);
    assert_eq!(badge_text(&app), "2 left");
    assert!(app.state.doc.get_element_by_id("lbl-3").is_some());

    // 2. Toggle item #2 ("Test Preact hooks")
    let chk2 = app.state.doc.get_element_by_id("chk-2").unwrap();
    assert!(app.click_node(chk2));
    flush(&mut app);
    assert_eq!(badge_text(&app), "1 left");

    // 3. Filter Active -> only lbl-3 visible
    let f_act = app.state.doc.get_element_by_id("f-active").unwrap();
    assert!(app.click_node(f_act));
    flush(&mut app);
    assert!(app.state.doc.get_element_by_id("lbl-3").is_some());
    assert!(app.state.doc.get_element_by_id("lbl-1").is_none());

    // 4. Filter All -> delete item #3
    let f_all = app.state.doc.get_element_by_id("f-all").unwrap();
    assert!(app.click_node(f_all));
    flush(&mut app);
    let del3 = app.state.doc.get_element_by_id("del-3").unwrap();
    assert!(app.click_node(del3));
    flush(&mut app);
    assert!(app.state.doc.get_element_by_id("lbl-3").is_none());
    assert_eq!(badge_text(&app), "0 left");
}

#[test]
fn react_compat_jsx_app_works_end_to_end() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/react-app/index.html");
    let flush = |a: &mut BaneLitApp| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.pump_async();
        a.render_if_needed();
    };
    let heading_text = |a: &BaneLitApp| -> String {
        let id = a.state.doc.get_element_by_id("count-heading").unwrap();
        a.state
            .doc
            .node(id)
            .children
            .iter()
            .fold(String::new(), |mut acc, &cid| {
                if let banelit_core::dom::NodeKind::Text(t) = &a.state.doc.node(cid).kind {
                    acc.push_str(t);
                }
                acc
            })
    };
    assert_eq!(heading_text(&app), "React Compat Tasks (1 left)");

    // 1. Add task via JSX form
    let input = app.state.doc.get_element_by_id("new-task").unwrap();
    assert!(app.click_node(input));
    for ch in "Ship JSX".chars() {
        app.handle_event(UiEvent::KeyChar { ch });
    }
    let add_btn = app.state.doc.get_element_by_id("add-btn").unwrap();
    assert!(app.click_node(add_btn));
    flush(&mut app);
    assert_eq!(heading_text(&app), "React Compat Tasks (2 left)");
    assert!(app.state.doc.get_element_by_id("toggle-3").is_some());

    // 2. Toggle item #1
    let tog1 = app.state.doc.get_element_by_id("toggle-1").unwrap();
    assert!(app.click_node(tog1));
    flush(&mut app);
    assert_eq!(heading_text(&app), "React Compat Tasks (1 left)");

    // 3. Delete item #3
    let del3 = app.state.doc.get_element_by_id("del-3").unwrap();
    assert!(app.click_node(del3));
    flush(&mut app);
    assert!(app.state.doc.get_element_by_id("toggle-3").is_none());
    assert_eq!(heading_text(&app), "React Compat Tasks (0 left)");
}

#[test]
fn link_stylesheet_meta_lang_el_style_and_media_work() {
    use banelit_shell::UiEvent;

    let tmp = std::env::temp_dir().join(format!("banelit_css_batch7_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("app.css"),
        r#"
        body { font-family: "Inter", sans-serif; cursor: pointer; }
        .box { flex: 1; padding: 1.5rem; background: #112233; }
        @media (max-width: 500px) { .box { padding: 4px; } }
        "#,
    )
    .unwrap();
    let html_path = tmp.join("index.html");
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>CSS Batch 7</title>
  <link rel="stylesheet" href="./app.css">
</head>
<body>
  <div id="box" class="box">hi</div>
  <script>
    const b = document.getElementById("box");
    b.style.backgroundColor = "#445566";
  </script>
</body>
</html>"##;
    std::fs::write(&html_path, html).unwrap();

    let mut app = BaneLitApp::from_html(
        html_path.to_str().unwrap(),
        html,
        tmp.join("storage.tsv"),
        800,
        600,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let box_id = app.state.doc.get_element_by_id("box").unwrap();
    assert_eq!(
        app.styles[box_id.0].background_color,
        banelit_core::fx::Color::rgb(0x44, 0x55, 0x66)
    );
    assert_eq!(
        app.styles[box_id.0].padding.top,
        banelit_core::fx::Fx::from_int(24)
    );
    app.handle_event(UiEvent::Resize { w: 400, h: 600 });
    assert_eq!(
        app.styles[box_id.0].padding.top,
        banelit_core::fx::Fx::from_int(4)
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn tab_focus_cycling_and_password_input_work() {
    use banelit_shell::{SpecialKey, UiEvent};

    let html = r#"<!DOCTYPE html>
<html><body>
  <input id="u" type="text" placeholder="user">
  <input id="p" type="password" placeholder="pass">
  <button id="b" type="button">Go</button>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_tab_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "tab.html",
        html,
        storage.clone(),
        800,
        600,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let u = app.state.doc.get_element_by_id("u").unwrap();
    let p = app.state.doc.get_element_by_id("p").unwrap();
    let b = app.state.doc.get_element_by_id("b").unwrap();

    app.handle_event(UiEvent::KeySpecial {
        key: SpecialKey::Tab,
        shift: false,
    });
    assert_eq!(app.interaction.focused, Some(u));

    app.handle_event(UiEvent::KeySpecial {
        key: SpecialKey::Tab,
        shift: false,
    });
    assert_eq!(app.interaction.focused, Some(p));
    app.handle_event(UiEvent::KeyChar { ch: 's' });
    app.handle_event(UiEvent::KeyChar { ch: 'e' });
    app.render_if_needed();
    assert_eq!(app.state.doc.get_attribute(p, "value"), Some("se"));

    app.handle_event(UiEvent::KeySpecial {
        key: SpecialKey::Tab,
        shift: false,
    });
    assert_eq!(app.interaction.focused, Some(b));

    app.handle_event(UiEvent::KeySpecial {
        key: SpecialKey::Tab,
        shift: true,
    });
    assert_eq!(app.interaction.focused, Some(p));
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn vue3_todo_app_works_end_to_end() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/vue-todo/index.html");
    let flush = |a: &mut BaneLitApp| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.pump_async();
        a.render_if_needed();
    };
    let heading_text = |a: &BaneLitApp| -> String {
        let id = a.state.doc.get_element_by_id("vue-heading").unwrap();
        a.state
            .doc
            .node(id)
            .children
            .iter()
            .fold(String::new(), |mut acc, &cid| {
                if let banelit_core::dom::NodeKind::Text(t) = &a.state.doc.node(cid).kind {
                    acc.push_str(t);
                }
                acc
            })
    };
    assert_eq!(heading_text(&app), "Vue 3 Tasks (1 left)");

    let inp = app.state.doc.get_element_by_id("vue-input").unwrap();
    assert!(app.click_node(inp));
    for ch in "Ship Vue".chars() {
        app.handle_event(UiEvent::KeyChar { ch });
    }
    let add = app.state.doc.get_element_by_id("vue-add").unwrap();
    assert!(app.click_node(add));
    flush(&mut app);
    assert_eq!(heading_text(&app), "Vue 3 Tasks (2 left)");
    assert!(app.state.doc.get_element_by_id("vtoggle-3").is_some());

    let t1 = app.state.doc.get_element_by_id("vtoggle-1").unwrap();
    assert!(app.click_node(t1));
    flush(&mut app);
    assert_eq!(heading_text(&app), "Vue 3 Tasks (1 left)");

    let d3 = app.state.doc.get_element_by_id("vdel-3").unwrap();
    assert!(app.click_node(d3));
    flush(&mut app);
    assert!(app.state.doc.get_element_by_id("vtoggle-3").is_none());
    assert_eq!(heading_text(&app), "Vue 3 Tasks (0 left)");
}

#[test]
fn svelte4_todo_app_works_end_to_end() {
    use banelit_shell::UiEvent;

    let mut app = app_from_repo("apps/svelte-app/index.html");
    let flush = |a: &mut BaneLitApp| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.pump_async();
        a.render_if_needed();
    };
    let heading_text = |a: &BaneLitApp| -> String {
        let id = a.state.doc.get_element_by_id("svelte-heading").unwrap();
        a.state
            .doc
            .node(id)
            .children
            .iter()
            .fold(String::new(), |mut acc, &cid| {
                if let banelit_core::dom::NodeKind::Text(t) = &a.state.doc.node(cid).kind {
                    acc.push_str(t);
                }
                acc
            })
    };
    assert_eq!(heading_text(&app), "Svelte Tasks (1 left)");

    let inp = app.state.doc.get_element_by_id("svelte-input").unwrap();
    assert!(app.click_node(inp));
    for ch in "Ship Svelte".chars() {
        app.handle_event(UiEvent::KeyChar { ch });
    }
    let add = app.state.doc.get_element_by_id("svelte-add").unwrap();
    assert!(app.click_node(add));
    flush(&mut app);
    assert_eq!(heading_text(&app), "Svelte Tasks (2 left)");
    assert!(app.state.doc.get_element_by_id("stoggle-3").is_some());

    let t1 = app.state.doc.get_element_by_id("stoggle-1").unwrap();
    assert!(app.click_node(t1));
    flush(&mut app);
    assert_eq!(heading_text(&app), "Svelte Tasks (1 left)");

    let d3 = app.state.doc.get_element_by_id("sdel-3").unwrap();
    assert!(app.click_node(d3));
    flush(&mut app);
    assert!(app.state.doc.get_element_by_id("stoggle-3").is_none());
    assert_eq!(heading_text(&app), "Svelte Tasks (0 left)");
}

#[test]
fn filedrop_and_autostart_respect_permissions() {
    use banelit_shell::UiEvent;

    let html = r#"<!DOCTYPE html>
<html><body>
  <div id="out">none</div>
  <script>
    window.addEventListener("filedrop", (e) => {
      document.getElementById("out").textContent = e.path;
    });
    let msg = (() => { try { return app.setAutoStart("Demo", true); } catch (e) { return e.message; } })();
    document.getElementById("out").setAttribute("data-auto", msg);
  </script>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_drop_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "drop.html",
        html,
        storage.clone(),
        400,
        200,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let out = app.state.doc.get_element_by_id("out").unwrap();
    assert!(
        app.state
            .doc
            .get_attribute(out, "data-auto")
            .unwrap()
            .contains("permission denied")
    );

    // Denied by default -> filedrop must not fire
    app.handle_event(UiEvent::DropFile {
        path: "/tmp/secret.txt".into(),
    });
    let out = app.state.doc.get_element_by_id("out").unwrap();
    let txt = match &app.state.doc.node(app.state.doc.node(out).children[0]).kind {
        banelit_core::dom::NodeKind::Text(t) => t.clone(),
        _ => String::new(),
    };
    assert_eq!(txt, "none");

    // Allowed -> filedrop fires with dropped path
    app.state.permissions.filesystem = true;
    app.handle_event(UiEvent::DropFile {
        path: "/tmp/readme.md".into(),
    });
    let txt2 = match &app.state.doc.node(app.state.doc.node(out).children[0]).kind {
        banelit_core::dom::NodeKind::Text(t) => t.clone(),
        _ => String::new(),
    };
    assert_eq!(txt2, "/tmp/readme.md");
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn canvas_2d_and_css_transform_render_pixels() {
    let html = r##"<!DOCTYPE html>
<html>
<head>
  <style>
    body { margin: 0; background: #ffffff; }
    #c { display: block; transform: translate(20px, 10px); }
  </style>
</head>
<body>
  <canvas id="c" width="40" height="40"></canvas>
  <script>
    const ctx = document.getElementById("c").getContext("2d");
    ctx.fillStyle = "#ff0000";
    ctx.fillRect(0, 0, 20, 20);
  </script>
</body>
</html>"##;
    let storage = std::env::temp_dir().join("banelit_canvas_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "canvas.html",
        html,
        storage.clone(),
        100,
        100,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    app.render_if_needed();
    let i_in = (15 * 100 + 25) * 4;
    let i_out = (5 * 100 + 5) * 4;
    assert_eq!(&app.fb.pixels[i_in..i_in + 4], &[255, 0, 0, 255]);
    assert_eq!(&app.fb.pixels[i_out..i_out + 4], &[255, 255, 255, 255]);
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn devtools_inspect_json_and_console_logs_work() {
    let html = r#"<!DOCTYPE html>
<html><body>
  <div id="a">hello</div>
  <script>console.log("booted", 123);</script>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_devtools_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let app = BaneLitApp::from_html(
        "dev.html",
        html,
        storage.clone(),
        400,
        200,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let json = app.inspect_json();
    assert!(json.contains("\"live_nodes\":"));
    assert!(json.contains("\"js_objects\":"));
    assert!(json.contains("\"booted 123\""));
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn range_slider_file_input_and_shortcut_work() {
    use banelit_core::host::{HostEvent, ReplayHost};
    use banelit_shell::UiEvent;

    let html = r#"<!DOCTYPE html>
<html>
<head><style>.fade { transition: opacity 250ms; }</style></head>
<body>
  <input id="rng" type="range" min="0" max="100" value="10" class="fade">
  <input id="f" type="file">
  <div id="out"></div>
  <script>
    app.registerShortcut("mod+k", () => {
      document.getElementById("out").setAttribute("data-sc", "hit");
    });
  </script>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_range_file_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "rf.html",
        html,
        storage.clone(),
        400,
        200,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    app.state.permissions.filesystem = true;

    let rng = app.state.doc.get_element_by_id("rng").unwrap();
    assert_eq!(app.styles[rng.0].transition_ms, 250);
    assert!(app.click_node(rng));
    let val: i32 = app
        .state
        .doc
        .get_attribute(rng, "value")
        .unwrap()
        .parse()
        .unwrap();
    assert!((40..=60).contains(&val), "expected ~50, got {val}");

    let f = app.state.doc.get_element_by_id("f").unwrap();
    app.state.host = Box::new(ReplayHost::new(vec![HostEvent::OpenFileDialog(Ok(Some(
        "/tmp/chosen.txt".into(),
    )))]));
    assert!(app.click_node(f));
    assert_eq!(
        app.state.doc.get_attribute(f, "value"),
        Some("/tmp/chosen.txt")
    );

    app.handle_event(UiEvent::Shortcut {
        combo: "mod+k".into(),
    });
    let out = app.state.doc.get_element_by_id("out").unwrap();
    assert_eq!(app.state.doc.get_attribute(out, "data-sc"), Some("hit"));
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn cjk_typing_in_svelte_vue_and_preact_apps() {
    use banelit_shell::UiEvent;

    let sample = "中文 日本語 한국어 뷁";
    for (rel, input_id, add_id) in [
        ("apps/svelte-app/index.html", "svelte-input", "svelte-add"),
        ("apps/vue-todo/index.html", "vue-input", "vue-add"),
        ("apps/preact-todo/index.html", "todo-input", "add-btn"),
    ] {
        let mut app = app_from_repo(rel);
        let inp = app.state.doc.get_element_by_id(input_id).unwrap();
        assert!(app.click_node(inp));
        app.handle_event(UiEvent::ImeCommit {
            text: sample.to_string(),
        });
        assert_eq!(
            app.state.doc.get_attribute(inp, "value"),
            Some(sample),
            "input value mismatch in {rel}"
        );
        if let Some(btn) = app.state.doc.get_element_by_id(add_id) {
            assert!(app.click_node(btn));
        } else {
            assert!(app.click_by_role_and_label("button", "Add"));
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
        app.pump_async();
        app.render_if_needed();

        let has_sample = app.state.doc.nodes.iter().any(
            |n| matches!(&n.kind, banelit_core::dom::NodeKind::Text(t) if t.contains("한국어 뷁")),
        );
        assert!(has_sample, "expected CJK typed text in DOM for {rel}");

        #[cfg(feature = "cjk")]
        {
            assert!(
                app.font.missing_glyph_warnings().is_empty(),
                "unexpected missing glyph warnings in {rel}: {:?}",
                app.font.missing_glyph_warnings()
            );
        }
        #[cfg(not(feature = "cjk"))]
        {
            assert!(
                !app.font.missing_glyph_warnings().is_empty(),
                "expected missing glyph warning without cjk feature in {rel}"
            );
            assert!(
                app.state
                    .console_logs
                    .iter()
                    .any(|l| l.contains("missing glyph")),
                "expected missing glyph console log in {rel}"
            );
        }
    }
}

#[test]
fn dev_mode_grants_packaged_permissions_and_denied_calls_throw() {
    let html = r#"<!DOCTYPE html><html><body>
      <div id="out"></div>
      <script>
        localStorage.setItem("devkey", "ok");
        let clipErr = "";
        try { clipboard.readText(); } catch (e) { clipErr = e.message; }
        document.getElementById("out").textContent = localStorage.getItem("devkey") + "|" + clipErr;
      </script>
    </body></html>"#;
    let storage = std::env::temp_dir().join("banelit_dev_perms_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let app = BaneLitApp::from_html(
        "dev_perms.html",
        html,
        storage.clone(),
        400,
        200,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let out = app.state.doc.get_element_by_id("out").unwrap();
    let tid = app.state.doc.node(out).children[0];
    let text = match &app.state.doc.node(tid).kind {
        banelit_core::dom::NodeKind::Text(t) => t.clone(),
        _ => String::new(),
    };
    assert!(text.starts_with("ok|permission denied: clipboard.readText"));
    assert!(
        app.state
            .console_logs
            .iter()
            .any(|l| l.contains("permission denied: clipboard.readText"))
    );
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn pre_tag_and_vh_vw_units_work() {
    let html = r#"<!DOCTYPE html>
<html>
<head><style>#box { width: 50vw; height: 25vh; }</style></head>
<body>
  <div id="box"></div>
  <pre id="p">line1
line2</pre>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_pre_vhvw_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "pre.html",
        html,
        storage.clone(),
        400,
        400,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    app.render_if_needed();
    let doc = &app.state.doc;
    let box_id = doc.get_element_by_id("box").unwrap();
    let pre_id = doc.get_element_by_id("p").unwrap();
    let root = app.layout.as_ref().unwrap();
    fn find(
        b: &banelit_layout::LayoutBox,
        id: banelit_core::dom::NodeId,
    ) -> Option<&banelit_layout::LayoutBox> {
        if b.node == Some(id) {
            return Some(b);
        }
        b.children.iter().find_map(|c| find(c, id))
    }
    let lb = find(root, box_id).unwrap();
    assert_eq!(lb.width.to_int_round(), 200);
    assert_eq!(lb.height.to_int_round(), 100);
    let lp = find(root, pre_id).unwrap();
    assert_eq!(lp.lines.len(), 2);
    let _ = std::fs::remove_file(&storage);
}

#[test]
fn document_title_extracts_html_title() {
    let html = "<!DOCTYPE html><html><head><title>Snippet Vault</title></head><body><div>hi</div></body></html>";
    let storage =
        std::env::temp_dir().join(format!("banelit_title_test_{}.tsv", std::process::id()));
    let app = BaneLitApp::from_html(
        "t.html",
        html,
        storage.clone(),
        400,
        300,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    assert_eq!(app.document_title().as_deref(), Some("Snippet Vault"));
    let _ = std::fs::remove_file(&storage);
}
