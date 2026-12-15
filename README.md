<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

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

> **SECURITY WARNING (`v1.0.0-rc.1`):** Do **not** use `v1.0.0-rc.1` in production or with untrusted content. `v1.0.0-rc.1` has known critical security flaws (unpinned updater public key, updater downgrade/path-traversal gaps, `net.fetch` URL userinfo/redirect allowlist bypass, unchecked `app.*` JS APIs, and default-enabled clipboard access). See [docs/rc-review.md](docs/rc-review.md).

## Why BaneLit?

Modern desktop apps ship an entire Chromium browser or rely on OS WebViews that vary across platforms. BaneLit takes a different path:

- **One small executable (~3.6 MB)**: Embeds your HTML/CSS/JS app into a single native binary—no runtime installer, no `node_modules`, no WebView version drift.
- **Deterministic by design**: 26.6 fixed-point layout (`Fx`), integer-only Rust sRGB rasterizer, and an embedded open-source font (`JetBrainsMono-Regular.ttf`). No floats affect pixel output.
- **Record & replay**: Every external input (time, randomness, files, UI events) passes through one `Host` trait for deterministic session replay.
- **Strict subset, zero silent slop**: Unsupported HTML/CSS is rejected at parse time with a diagnostic (`file:line:col`, reason, suggested fix).

> **Honest status**: BaneLit is **early stage**. Benchmarks were measured on **one Intel Mac** (`Core i5-10210U`, macOS 26.7.3) at `v1.0.0-rc.1`. Cross-OS **headless 1x/2x golden PNG identity** (12 PNGs across supported elements/properties) is **verified by CI** on `macos-latest`, `ubuntu-latest`, and `windows-latest`. See [docs/status.md](docs/status.md) for the exact `real` / `partial` / `shim` / `optional-feature` status of every feature (including Preact, `preact/compat` React shim, Vue 3, pre-compiled Svelte 4, and `--features cjk`), [docs/human-checks.md](docs/human-checks.md) for unverified manual desktop checks (VoiceOver, Narrator/Orca, live OS IME, Windows/Linux live windows), and [docs/audit.md](docs/audit.md).

---

## Quick Start

Install prebuilt binaries (no Rust/Go required; verifies `minisign` if installed or falls back to SHA256 — see [docs/releasing.md](docs/releasing.md) for `BANELIT_VERSION`, `BANELIT_VERIFY=strict`, `BANELIT_UNINSTALL=1`):
```sh
curl -fsSL https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.sh | sh
```
```powershell
irm https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.ps1 | iex
```

Or build from source:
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

## Benchmarks (macOS, Clean Machine)

### Notes App

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **Repeat Launch (Runs 2–10 median)** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **Memory Footprint (All Processes)** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **Idle CPU (30s window)** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

### Snippet Vault

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **Repeat Launch (Runs 2–10 median)** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **Memory Footprint (All Processes)** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **Idle CPU (30s window)** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

### Method and Limits
- **Single Intel Mac (`i5-10210U`, `x86_64`), single OS version (`macOS 26.7.3`)**: results are not comparable to other machines or OSes.
- Installed BaneLit `v0.9.0-beta.2` via public `install.sh`; Tauri `2.13.1`; Electron `35.7.5`.
- 10 alternating runs per app, 30s idle CPU window, `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).

---

## Supported HTML & CSS Subset

- **HTML**: `<!DOCTYPE html>`, `<html>`, `<head>`, `<title>`, `<style>`, `<script>`, `<body>`, `<div>`, `<section>`, `<header>`, `<footer>`, `<main>`, `<nav>`, `<p>`, `<h1>`–`<h6>`, `<ul>`, `<ol>`, `<li>`, `<span>`, `<a>`, `<strong>`, `<em>`, `<code>`, `<br>`, `<img>`, `<svg>`, `<rect>`, `<circle>`, `<line>`, `<path>`, `<button>`, `<input>`, `<textarea>`, `<dialog>`, `<table>`, `<thead>`, `<tbody>`, `<tr>`, `<th>`, `<td>`, `<menu>`, `<menuitem>`.
- **Selectors**: `*`, type, `.class`, `#id`, `A B`, `A > B`, `A, B`, `:hover`, `:focus`, `:active`, `:disabled`.
- **Layout & Visual**: `display` (`block`, `inline`, `flex`, `grid`, `table`, `table-row`, `table-cell`, `none`), `grid-template-columns` (`px`, `fr`, `repeat`), `box-sizing`, `width`/`height`/`min-*`/`max-*` (`px`, `%`, `auto`), `margin`, `padding`, `border`, `border-radius`, `flex-direction`, `justify-content`, `align-items`, `flex-grow`/`shrink`/`basis`, `gap`, `overflow` (`visible`, `hidden`, `scroll`), `visibility`, `background-color`, `color`, `opacity`, `font-size`, `font-weight`, `line-height`, `text-align`, `direction` (`ltr`, `rtl`).
- Inline `style="..."` attributes are rejected; use `<style>`. Full frozen spec: [docs/subset-spec.md](docs/subset-spec.md) · [Getting Started](docs/getting-started.md) · [Compatibility Policy](docs/compatibility-policy.md) · [Security Review](docs/security-review.md).

---

## Comparison

| Runtime | Renderer | Bundle Size | Memory (Notes) | Cross-OS Pixel Identity | License |
|---|---|---:|---:|---|---|
| **BaneLit** | Own integer Rust rasterizer | **3.57 MB** | **25.0 MB** | Verified in CI (headless 1x/2x PNGs) | MIT OR Apache-2.0 |
| **Tauri v2** | OS WebView (`WKWebView`/WebView2/WebKitGTK) | 4.01 MB | 57.3 MB | No (OS WebView differences) | MIT OR Apache-2.0 |
| **Electron** | Bundled Chromium + Node.js | 248.74 MB | 96.0 MB | High (Chromium) | MIT |
| **Sciter** | Own C++ engine | ~5–10 MB | ~20–40 MB | High | Proprietary / Commercial |
| **Blitz** | `stylo` + `taffy` + `vello`/`anyrender` | Varies | Varies | Depends on backend | MIT OR Apache-2.0 |

---

## Font Packs

By default, BaneLit embeds only `latin` (`Inter.ttf` + `JetBrainsMono-Regular.ttf`, keeping the default release binary at `3.6 MB`). Select extra SIL OFL 1.1 packs (see [assets/fonts/LICENSES.txt](assets/fonts/LICENSES.txt)) via `--fonts` on `banelit dev`, `build`, or `package`, or set `{"fonts": "..."}` in `banelit.json`:

- `--fonts <pack,...>`: comma-separated packs (`latin`, `cjk-sc`, `cjk-tc`, `cjk-jp`, `cjk-kr`, `cjk`, `emoji`, `arabic`, `hebrew`, `indic`, `thai`, `cyrillic-greek-vietnamese`, `symbols`, `math`)
- `--fonts auto`: scans the app's HTML/JS/CSS and includes only the packs it uses
- `--fonts all`: bundles every pack (`15.4 MB` release binary)
- `--fonts system-fallback` (opt-in): loads OS font files for missing glyphs; **breaks identical pixels across OSes**

| Pack | Font(s) | Font Size |
|---|---|---:|
| `latin` (default) | `Inter` + `JetBrainsMono` | 1.1 MB |
| `cjk-sc` | `NotoSansSC` (subset) | 2.1 MB |
| `cjk-tc` | `NotoSansTC` (subset) | 1.4 MB |
| `cjk-jp` | `MPLUS1p` | 1.7 MB |
| `cjk-kr` | `NotoSansKR` (all 11,172 Hangul + Jamo) | 2.3 MB |
| `emoji` | `NotoEmoji` (monochrome vector) | 866 KB |
| `arabic` | `NotoSansArabic` | 190 KB |
| `hebrew` | `NotoSansHebrew` | 47 KB |
| `indic` | Devanagari, Bengali, Tamil, Telugu, Gujarati, Malayalam, Gurmukhi | 985 KB |
| `thai` | `NotoSansThai` | 47 KB |
| `cyrillic-greek-vietnamese` | `NotoSans` subset | 147 KB |
| `symbols` | `NotoSansSymbols2` | 1.2 MB |
| `math` | `NotoSansMath` | 992 KB |

---

## Status & Roadmap

- Feature-by-feature truth table (`real`, `partial`, `shim`, `optional-feature` + proving tests/demos): [docs/status.md](docs/status.md).
- Verified in CI (`ubuntu-latest`, `windows-latest`, `macos-latest`): `cargo fmt`, `clippy`, unit/integration/compat tests, 1x/2x golden PNGs (`--features cjk` / `--features font-all`), `go test`, and `cargo-fuzz`.
- Pending human verification ([docs/human-checks.md](docs/human-checks.md)): VoiceOver / Narrator / Orca screen-reader walk-throughs, real OS IME composition, live Windows/Linux windows and native dialogs/notifications, `.dmg`/`.deb` install checks, code-signing certs, and outside developer feedback.
- Post-1.0 goals: reduce macOS GUI cold start from `~301 ms` toward `< 100 ms`.

## Contributing & License

See [CONTRIBUTING.md](CONTRIBUTING.md). Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
