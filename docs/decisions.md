# BaneLit Architecture Decisions

## Allowed Crates (per master prompt)
- Windowing & pixel presentation: `winit`, `softbuffer` (or minimal platform wrapper).
- Font parsing & shaping: `ttf-parser` (outline reading), `rustybuzz` (OpenType shaping with integer/fixed-point advances).
- JS engine: `rquickjs` (or `quickjs_runtime` / `libquickjs-sys` behind `JsEngine` trait).
- Image decoding/encoding: `png` crate (PNG encode/decode), `zune-jpeg` (pure-Rust JPEG decode).
- Accessibility OS bridge: `accesskit` + `accesskit_winit` (bridges `A11yNode` to macOS NSAccessibility/VoiceOver, Windows UIA, and Linux AT-SPI).
- Any additional crate must be justified here before adding to `Cargo.toml`.

## Workspace Structure
- `crates/banelit-diag`: Diagnostic types (`file`, `line`, `col`, `reason`, `suggested_fix`).
- `crates/banelit-core`: Host trait, record/replay, DOM tree, style invalidation, HTML/CSS parsers.
- `crates/banelit-layout`: Fixed-point (`Fx` 26.6) layout engine (block, inline, flex, table).
- `crates/banelit-raster`: Display list, integer glyph & shape rasterizer, sRGB framebuffer, PNG output.
- `crates/banelit-script`: `JsEngine` trait + QuickJS backend + DOM/storage bindings.
- `crates/banelit-shell`: Native window, event loop, text editing, clipboard, IME/a11y hooks.
- `crates/banelit-cli`: `banelit` CLI (`render`, `run`, etc.).
- `tools/`: Go CLI tooling (`banelit new`, `dev`, `build`, `bench`, `size`, `check`, `test`).
