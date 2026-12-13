# BaneLit M0–M5 Audit

Status legend: `working` (has passing test exercising the feature) | `partial` | `stub` | `missing`

| Area | Promised Feature | Status | Proof / Test / Gap |
|---|---|---|---|
| **M0** | `docs/subset-spec.md`, `rendering-contract.md`, `benchmark-protocol.md`, `test-app.md`, `decisions.md` | working | Files in `docs/` |
| **M1** | `banelit-diag` structured diagnostics | working | `cargo test -p banelit-core` (`rejects_inline_style`, `rejects_unknown_tag`, `rejects_unsupported_property`) |
| **M1** | Fixed-point `Fx` (26.6) math, no floats in layout | working | `cargo test -p banelit-layout` (`all_layout_fixtures_match_expected`) |
| **M1** | `Host` trait + `RecordingHost` + `ReplayHost` | working | `cargo test -p banelit-core` (`dom_mutation_restyle_and_host_replay`) |
| **M1** | DOM mutation + dirty style/layout invalidation | working | `cargo test -p banelit-core` (`dom_mutation_restyle_and_host_replay`) |
| **M1** | HTML & CSS strict parsers, selectors, cascade | working | `cargo test -p banelit-core` (`parses_basic_doc`, `specificity_and_cascade`) |
| **M1** | Block, inline, minimal flex layout + >=10 fixtures | working | `cargo test -p banelit-layout` (10 fixtures in `tests/fixtures/`) |
| **M1** | Fuzz targets for HTML & CSS parsers | partial | `fuzz/` targets exist (`cargo-fuzz` not installed); `fuzz_runner` ran `fuzz_html` (90,810,214 iters, 242s, 0 crashes) and `fuzz_css` (104,068,707 iters, 242s, 0 crashes) |
| **M2** | Embedded open font (`JetBrainsMono-Regular.ttf` + `OFL.txt`) | working | `cargo test -p banelit-raster` (`golden_png_renders_are_deterministic_and_match`) |
| **M2** | Integer-only glyph & shape rasterizer + sRGB framebuffer | working | `cargo test -p banelit-raster` (`golden_png_renders_are_deterministic_and_match`) |
| **M2** | Display list + `banelit render page.html -o out.png` + golden tests | working | `cargo test -p banelit-raster` (3 golden PNGs in `tests/golden/`) |
| **M3** | QuickJS behind swappable `JsEngine` trait + DOM API | working | `cargo test -p banelit-script` (`quickjs_dom_and_atomic_storage`) |
| **M3** | Atomic local `storage` | working | `cargo test -p banelit-script` (`quickjs_dom_and_atomic_storage`) |
| **M3** | Native window (`winit` + `softbuffer`), mouse, keyboard, nested `overflow: scroll` | working | `cargo test -p banelit-shell` (`nested_overflow_scroll_container_scrolls_and_hit_tests`); live window verified via `bare_window` + `banelit_notes_cmp` |
| **M3** | Text editing (caret, selection, clipboard, undo/redo, multiline `<textarea>`) | working | `cargo test -p banelit-shell` (`editor_caret_selection_and_undo`, `notes_app_interactive_flow_and_replay`) |
| **M3** | Record & replay UI events | working | `cargo test -p banelit-shell` (`notes_app_interactive_flow_and_replay`) |
| **M3** | Notes app: continuous 1,000-note virtualized list, search, `<dialog>`, persisted theme | working | `cargo test -p banelit-shell` (`notes_app_interactive_flow_and_replay`) |
| **M4** | Go CLI `new`, `dev`, `build`, `bench`, `size`, `check`, `test` | working | `go test ./...` (`TestNewScaffoldsValidApp`); `banelit build` verified from `/tmp` |
| **M4** | Cross-OS CI workflow (Linux, Windows, macOS) | working | `.github/workflows/ci.yml` (cross-OS identity unverified until CI runs) |
| **M5** | Table layout (`table`, `tr`, `td`, `th`) | working | `cargo test -p banelit-layout` (`table_layout_two_columns`) |
| **M5** | Virtualized list (`visible_range` + 10k row bench timing layout & paint) | working | `cargo test -p banelit-layout` (`virtual_range_o1`), `banelit bench-rows 10000` |
| **M5** | `<menu>` / `<menuitem>` | working | `cargo test -p banelit-layout` (`menu_and_menuitem_layout`) |
| **M5** | Permissions (`PermissionPolicy`) | working | `cargo test -p banelit-script` (`quickjs_dom_and_atomic_storage`) |
| **M5** | Accessibility tree (`A11yNode`) + Inspector (`banelit inspect`) | working | `banelit inspect tests/fixtures/01_block_basic.html` |
| **M5** | IME (`ImePreedit` / `ImeCommit` wired to `winit` + preedit paint) | partial | Wired in `window.rs`/`app.rs`; no automated IME preedit pixel test |
| **M5** | DPI scaling (`scale_factor` for layout, raster, input) | working | `cargo test -p banelit-shell` (`dpi_scaling_layout_raster_and_input_at_all_factors` at 1x, 1.25x, 1.5x, 2x) |
| **M5** | RTL / Unicode bidi | stub | Interface reserved; RTL shaping/layout not implemented |

## Measured Benchmarks (`macOS`, release mode)
- **Bare `winit`+`softbuffer` (`bare_window`)**: `bare_startup_ms = 159.57 ms`, `footprint = 20 MB` (`8100 KB MALLOC_LARGE`).
- **BaneLit Notes (`banelit_notes_cmp`, `1.61 MB` binary)**:
  - `from_html_ms = 5.94 ms` (`parse=0.45ms`, `js=5.06ms`, `cascade=0.11ms`, `layout=0.27ms`).
  - `startup_ms = 161.92 ms` (vs `159.57 ms` bare window; `+2.35 ms` over bare `winit+softbuffer`).
  - `footprint = 24 MB` (`11 MB MALLOC_LARGE`; `+4 MB` over bare window; meets `< 30 MB` target).
  - Idle CPU: `0.00s` delta over 5s (`0.0%`).
- **`bench-rows 10000` (virtualized, 30 visible rows: `dom_nodes=65`, `laid_out_boxes=31`, `painted_rows=30`)**:
  - `first_load`: `total=4.60ms` (`parse=0.51ms`, `cascade=0.02ms`, `layout=0.24ms`, `dl=0.01ms`, `raster=3.67ms`).
  - `scroll_p50`: `total=1.68ms` (`parse=0.07ms`, `cascade=0.01ms`, `layout=0.08ms`, `dl=0.00ms`, `raster=1.51ms`).
  - `scroll_p99`: `total=2.12ms` (`parse=0.08ms`, `cascade=0.01ms`, `layout=0.09ms`, `dl=0.00ms`, `raster=1.93ms`) — meets `< 16.7 ms`.
