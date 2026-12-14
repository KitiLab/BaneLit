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
