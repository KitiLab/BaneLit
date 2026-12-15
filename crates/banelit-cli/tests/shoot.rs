use std::fs;
use std::process::Command;

#[test]
fn banelit_shoot_runs_js_steps_and_saves_pngs() {
    let dir = std::env::temp_dir().join("banelit_shoot_test");
    let _ = fs::remove_dir_all(&dir);
    let shots = dir.join("out");
    fs::create_dir_all(&dir).unwrap();

    let html_path = dir.join("app.html");
    let steps_path = dir.join("steps.json");
    fs::write(
        &html_path,
        r#"<!DOCTYPE html>
<html><body>
  <input id="inp" type="text" />
  <button id="btn">Save</button>
  <div id="out">init</div>
  <script>
    localStorage.setItem("shoot_perm", "yes");
    document.getElementById("btn").addEventListener("click", () => {
      const v = document.getElementById("inp").getAttribute("value") || "";
      document.getElementById("out").textContent = v + ":" + localStorage.getItem("shoot_perm");
    });
  </script>
</body></html>"#,
    )
    .unwrap();
    fs::write(
        &steps_path,
        r#"[
  {"action": "type", "id": "inp", "text": "hello"},
  {"action": "click", "id": "btn"},
  {"action": "key", "key": "Tab"}
]"#,
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_banelit"))
        .args([
            "shoot",
            html_path.to_str().unwrap(),
            "--steps",
            steps_path.to_str().unwrap(),
            "-o",
            shots.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "shoot failed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );

    for name in [
        "00_initial.png",
        "01_type.png",
        "02_click.png",
        "03_key.png",
    ] {
        let p = shots.join(name);
        let data = fs::read(&p).unwrap_or_else(|e| panic!("missing {name}: {e}"));
        assert!(data.starts_with(b"\x89PNG"), "{name} not valid PNG");
    }
    assert_ne!(
        fs::read(shots.join("00_initial.png")).unwrap(),
        fs::read(shots.join("02_click.png")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}
