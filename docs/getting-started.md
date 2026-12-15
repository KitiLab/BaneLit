# Getting Started with BaneLit

## Prerequisites
- Rust toolchain (`cargo`, `rustc`)
- Go (`1.27+`) for the `tools/` CLI wrapper (optional if invoking `banelit-cli` directly)

## 1. Clone and Verify
```bash
git clone https://github.com/KitiLab/BaneLit.git
cd BaneLit
cargo test
```

## 2. Check All Example Apps
```bash
cargo run -p banelit-cli -- check apps/
```
All 4 example apps (`notes`, `notes-cjk`, `todo`, `calculator`) should report `PASS`.

## 3. Inspect Matched CSS Rules, Layout, and Accessibility
```bash
cargo run -p banelit-cli -- inspect apps/calculator/index.html
```
Prints `=== MATCHED RULES ===` (with selector specificity), `=== LAYOUT ===` boxes, and `=== ACCESSIBILITY ===` tree.

## 4. Run Headless UI Tests by Role and Label
```bash
cargo run -p banelit-cli -- test apps/calculator/index.html \
  --click-role button --click-label 7 \
  --click-role button --click-label + \
  --click-role button --click-label 5 \
  --click-role button --click-label = \
  --expect-role status --expect-label "Result: 12"
```

## 5. Render Headlessly to PNG
```bash
cargo run -p banelit-cli -- render apps/notes-cjk/index.html -o /tmp/notes.png --width 800 --height 600
```

## 6. Record and Replay Redacted Traces
```bash
# Run interactively and save redacted crash trace on panic:
BANELIT_CRASH_TRACE=/tmp/crash.trace cargo run -p banelit-cli -- run apps/todo/index.html

# Replay any recorded trace headlessly:
cargo run -p banelit-cli -- replay apps/todo/index.html /tmp/crash.trace
```

## 7. Run a Live Desktop Window
```bash
cargo run -p banelit-cli -- run apps/todo/index.html
```


## Automated Screenshots (`banelit shoot`)

Run an app headlessly with packaged permissions, execute UI steps (`click`, `type`, `key`, `wait`), and save PNGs per step:

```sh
banelit shoot app.html --steps steps.json -o shots
```

Example `steps.json`:
```json
[
  {"action": "type", "id": "note-title", "text": "Hello"},
  {"action": "click", "id": "save-btn"},
  {"action": "key", "key": "Tab"},
  {"action": "wait", "ms": 50}
]
```

## Gotchas

1. **Inline `style="..."` is rejected**: BaneLit enforces a strict HTML/CSS subset; move styles into `<style>` or `<link rel="stylesheet" href="...">`.
2. **Permissions are strict by default**: `localStorage` (`storage`) is enabled in dev (`run`, `test`, `dev`, `shoot`) and packaged apps; `clipboard`, `filesystem`, `network`, `notifications`, `menu`, `tray`, and `windows` are denied by default and throw a JS `Error` + log a warning when called without permission.
3. **Form controls & unfocused values**: `<input>`, `<textarea>`, and `<select>` default to `display: inline-block` with built-in intrinsic sizes (`180x28`, `240x80`, `140x28`) and paint values/placeholders when unfocused.
4. **Font packs & non-Latin input**: Default builds include `latin` only (`3.6 MB`). Use `--fonts <pack,...>`, `--fonts auto`, `--fonts all`, or `--fonts system-fallback` (note: `system-fallback` breaks cross-OS pixel identity).
5. **Cross-packaging & no-overwrite**: `banelit package` includes `<target>` in output names and refuses to overwrite existing bundles/archives.
6. **Installers without `minisign`**: `install.sh` and `install.ps1` fall back to HTTPS `SHA256SUMS` verification with a warning when `minisign` is absent; set `BANELIT_VERIFY=strict` to require `minisign`.
