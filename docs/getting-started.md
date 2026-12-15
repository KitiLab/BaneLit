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
