use banelit_core::host::NativeHost;
use banelit_shell::BaneLitApp;

#[test]
fn redraw_10000_times_keeps_node_count_and_memory_flat() {
    let html = r#"<!DOCTYPE html>
<html><body>
  <div id="list"></div>
  <button id="tick">tick</button>
  <script>
    let n = 0;
    document.getElementById("tick").addEventListener("click", () => {
      n++;
      document.getElementById("list").innerHTML = "<span id=\"it\">Item " + n + "</span>";
      document.getElementById("it").addEventListener("click", () => {});
    });
  </script>
</body></html>"#;
    let storage = std::env::temp_dir().join("banelit_10k_test.storage.tsv");
    let _ = std::fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        "10k.html",
        html,
        storage.clone(),
        400,
        200,
        Box::new(NativeHost::default()),
    )
    .unwrap();
    let tick = app.state.doc.get_element_by_id("tick").unwrap();
    app.js
        .dispatch_event(tick, "click", &mut app.state)
        .unwrap();
    app.render_if_needed();
    let baseline_live = app.state.doc.live_node_count();
    let baseline_cap = app.state.doc.nodes.len();
    let baseline_rss = current_rss_kb();
    let baseline_js_objs = app
        .js
        .as_any()
        .downcast_ref::<banelit_script::QuickJsEngine>()
        .map(|q| q.memory_usage().obj_count)
        .unwrap_or(0);

    for _ in 0..10_000 {
        app.js
            .dispatch_event(tick, "click", &mut app.state)
            .unwrap();
        app.render_if_needed();
    }
    assert_eq!(app.state.doc.live_node_count(), baseline_live);
    assert_eq!(app.state.doc.nodes.len(), baseline_cap);
    assert_eq!(app.styles.len(), baseline_cap);
    if let Some(q) = app
        .js
        .as_any()
        .downcast_ref::<banelit_script::QuickJsEngine>()
    {
        let after_objs = q.memory_usage().obj_count;
        assert!(
            after_objs <= baseline_js_objs + 64,
            "JS object count grew: {baseline_js_objs} -> {after_objs}"
        );
    }
    let after_rss = current_rss_kb();
    if baseline_rss > 0 && after_rss > 0 {
        assert!(
            after_rss <= baseline_rss + 8192,
            "process RSS grew: {baseline_rss} KB -> {after_rss} KB"
        );
    }
    let _ = std::fs::remove_file(&storage);
}

fn current_rss_kb() -> u64 {
    let pid = std::process::id().to_string();
    std::process::Command::new("ps")
        .args(["-p", &pid, "-o", "rss="])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(0)
}
