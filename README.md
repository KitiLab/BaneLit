<div align="center">

# BaneLit

**The bane of bloated apps.**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## Why BaneLit?

Modern desktop apps ship an entire Chromium browser or rely on OS WebViews that vary across platforms. BaneLit takes a different path:

- **One small executable (~3.22 MB)**: Embeds your HTML/CSS/JS app into a single native binary—no runtime installer, no `node_modules`, no WebView version drift.
- **Deterministic by design**: 26.6 fixed-point layout (`Fx`), integer-only Rust sRGB rasterizer, and an embedded open-source font (`JetBrainsMono-Regular.ttf`). No floats affect pixel output.
- **Record & replay**: Every external input (time, randomness, files, UI events) passes through one `Host` trait for deterministic session replay.
- **Strict subset, zero silent slop**: Unsupported HTML/CSS is rejected at parse time with a diagnostic (`file:line:col`, reason, suggested fix).

> **Honest status**: BaneLit is **early stage**. Benchmarks were measured on **one Intel Mac** (`Core i5-10210U`, macOS 26.7.3). Cross-OS **headless 1x/2x golden PNG identity** (12 PNGs across all supported HTML/CSS elements/properties) is **verified by CI** on `macos-latest`, `ubuntu-latest`, and `windows-latest`. IME preedit/commit + cursor area has automated pixel tests, while live OS input-method and VoiceOver (AccessKit) interactive testing are **unverified**. RTL/bidi text shaping is **missing** (interface reserved). See [docs/audit.md](docs/audit.md).

---

## Quick Start

```sh
git clone https://github.com/KitiLab/BaneLit.git
cd BaneLit

# Verify tests and lint
cargo test
(cd tools && go test ./...)

# Run the Notes reference app
cargo run --release -p banelit-cli -- run apps/notes/index.html

# Build a standalone single-file executable
go run -C tools ./cmd/banelit build apps/notes/index.html -o notes-app
./notes-app
```

---

## Example App

```html
<!DOCTYPE html>
<html>
<head>
<title>Counter</title>
<style>
.card {
  width: 360px;
  margin: 40px auto;
  padding: 20px;
  background-color: #f4f6f8;
  border: 1px solid #d0d7de;
  border-radius: 8px;
}
.btn {
  padding: 8px 14px;
  background-color: #2b6cb0;
  color: white;
  border-radius: 6px;
}
</style>
</head>
<body>
  <div class="card">
    <h2 id="count">Count: 0</h2>
    <button id="inc" class="btn">Increment</button>
  </div>
<script>
let n = 0;
document.getElementById("inc").addEventListener("click", () => {
  n++;
  document.getElementById("count").textContent = "Count: " + n;
});
</script>
</body>
</html>
```

Render headless to PNG or run interactively:
```sh
cargo run --release -p banelit-cli -- render app.html -o out.png
cargo run --release -p banelit-cli -- run app.html
```

---

## Architecture

```mermaid
flowchart LR
  HTML["HTML/CSS/JS App"] --> Core["banelit-core (DOM, Strict Parsers, Cascade, Host)"]
  Core --> Script["banelit-script (JsEngine + QuickJS)"]
  Core --> Layout["banelit-layout (26.6 Fixed-Point: Block, Inline, Flex, Table)"]
  Layout --> Raster["banelit-raster (Display List, Integer Glyph/Shape Rasterizer, sRGB FB)"]
  Raster --> Shell["banelit-shell (winit + softbuffer, Scroll, Editor, IME, Replay)"]
  Shell --> Core
```

---

## Benchmarks (Notes App, macOS)

- **Machine**: Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz, macOS 26.7.3 (`x86_64`), `1280x720` `.app` bundles.
- **Versions**: BaneLit `0.4.0` (`rustc 1.100.1`), Tauri `2` (`WKWebView`), Electron `35.7.5` (`Chromium`).
- **Method**: Release builds, 10 runs in alternating order, external `Popen` to `NOTES_VISIBLE` after first painted frame, `footprint` summed across all spawned processes ([bench/REPORT.md](bench/REPORT.md)).

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **3.22 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **772.47 ms** | 1504.03 ms | 1157.48 ms |
| **Repeat Launch (Runs 2–10 median)** | **343.12 ms** `[281.08..447.43]` | 969.27 ms `[727.83..1214.79]` | 874.51 ms `[680.68..1004.35]` |
| **Memory Footprint (All Processes)** | **25.0 MB** `[25.0..29.0]` | 57.7 MB `[55.2..66.3]` | 96.0 MB `[95.0..97.0]` |
| **Idle CPU (5s settled)** | **0.00%** `[0.00..1.60]` | 0.40% `[0.20..1.80]` | 0.10% `[0.00..4.20]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

### Limits of These Benchmarks
- Single Intel Mac only; ARM64 Macs, Linux, and Windows are not yet measured.
- `BaneLitNotes.app` repeat cold start (`343.12 ms`) is faster than Electron/Tauri here, but **exceeds our `< 100 ms` goal** due to macOS `winit` `EventLoop` + WindowServer startup.
- `TauriNotes.app` omitted `.icns` (`4.01 MB` binary + `Info.plist`).
- BaneLit ran 10,000-row virtualized scroll at `p99 = 2.33 ms` (`dom_nodes=65`, `laid_out_boxes=31`, `painted_rows=30`) via `banelit bench-rows 10000`.

---

## Supported HTML & CSS Subset

- **HTML**: `<!DOCTYPE html>`, `<html>`, `<head>`, `<title>`, `<style>`, `<script>`, `<body>`, `<div>`, `<section>`, `<header>`, `<footer>`, `<main>`, `<nav>`, `<p>`, `<h1>`–`<h6>`, `<ul>`, `<ol>`, `<li>`, `<span>`, `<a>`, `<strong>`, `<em>`, `<code>`, `<br>`, `<img>`, `<svg>`, `<rect>`, `<circle>`, `<line>`, `<path>`, `<button>`, `<input>`, `<textarea>`, `<dialog>`, `<table>`, `<thead>`, `<tbody>`, `<tr>`, `<th>`, `<td>`, `<menu>`, `<menuitem>`.
- **Selectors**: `*`, type, `.class`, `#id`, `A B`, `A > B`, `A, B`, `:hover`, `:focus`, `:active`, `:disabled`.
- **Layout & Visual**: `display` (`block`, `inline`, `flex`, `table`, `table-row`, `table-cell`, `none`), `box-sizing`, `width`/`height`/`min-*`/`max-*` (`px`, `%`, `auto`), `margin`, `padding`, `border`, `border-radius`, `flex-direction`, `justify-content`, `align-items`, `flex-grow`/`shrink`/`basis`, `gap`, `overflow` (`visible`, `hidden`, `scroll`), `visibility`, `background-color`, `color`, `opacity`, `font-size`, `font-weight`, `line-height`, `text-align`.
- Inline `style="..."` attributes are rejected; use `<style>`. Full spec: [docs/subset-spec.md](docs/subset-spec.md).

---

## Comparison

| Runtime | Renderer | Bundle Size | Memory (Notes) | Cross-OS Pixel Identity | License |
|---|---|---:|---:|---|---|
| **BaneLit** | Own integer Rust rasterizer | **3.22 MB** | **25.0 MB** | Verified in CI (headless 1x/2x PNGs) | MIT OR Apache-2.0 |
| **Tauri v2** | OS WebView (`WKWebView`/WebView2/WebKitGTK) | 4.01 MB | 57.7 MB | No (OS WebView differences) | MIT OR Apache-2.0 |
| **Electron** | Bundled Chromium + Node.js | 248.74 MB | 96.0 MB | High (Chromium) | MIT |
| **Sciter** | Own C++ engine | ~5–10 MB | ~20–40 MB | High | Proprietary / Commercial |
| **Blitz** | `stylo` + `taffy` + `vello`/`anyrender` | Varies | Varies | Depends on backend | MIT OR Apache-2.0 |

---

## Roadmap

- Verify Linux and Windows CI builds and cross-OS golden PNG identity.
- Reduce macOS GUI startup toward `< 100 ms`.
- Complete IME preedit pixel tests, RTL/Unicode bidi shaping, and platform accessibility bridges.
- Expand parser fuzzing with `cargo-fuzz` and add more layout/render golden fixtures.

## Contributing & License

See [CONTRIBUTING.md](CONTRIBUTING.md). Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
