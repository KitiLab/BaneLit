# BaneLit Feature Status

Every feature listed in the Batch 18 progress summary is classified below as **real**, **partial**, **shim**, or **optional-feature**, with the exact test or demo that proves it.

## UI & CSS

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| `innerHTML` | **real** | Parses HTML fragment via strict parser; rejects unsupported tags/attrs | `crates/banelit-script/src/lib.rs::inner_html_works_and_fails_loudly_on_unsupported_input`, `apps/todo` |
| Flexbox (`flex`, `flex-wrap`) & Grid | **real** | Fixed-point 26.6 layout for `flex`, `flex-wrap`, and `grid` | `crates/banelit-layout/src/lib.rs::grid_layout_two_columns_with_gap`, `crates/banelit-shell/tests/dx.rs::todomvc_add_complete_filter_and_delete` |
| `position` (`relative`, `absolute`, `fixed`) | **real** | Offset layout relative to containing block or viewport | `crates/banelit-shell/tests/dx.rs::todomvc_add_complete_filter_and_delete`, `crates/banelit-raster/tests/golden.rs` |
| CSS variables (`--var`, `var(...)`) | **real** | Custom property inheritance and `var()` resolution | `crates/banelit-shell/tests/dx.rs::todomvc_add_complete_filter_and_delete` |
| `box-shadow` | **real** | Integer-only sRGB shadow rasterization | `crates/banelit-shell/tests/dx.rs::todomvc_add_complete_filter_and_delete` |
| `[attr]`, `:nth-child`, `@media`, `em`/`rem` | **real** | Selector matching, media queries on viewport resize, relative font units | `crates/banelit-core/src/css.rs::attr_and_nth_child_selectors`, `crates/banelit-shell/tests/dx.rs::link_stylesheet_meta_lang_el_style_and_media_work` |
| `<select>` popup & `<input type="radio">` | **real** | Interactive popup list with mouse/keyboard selection; named radio groups | `crates/banelit-shell/tests/dx.rs::todomvc_add_complete_filter_and_delete` |
| `<input type="password">` masking | **real** | Masks rendered value with `•` in layout/raster while preserving raw value | `crates/banelit-shell/tests/dx.rs::tab_focus_cycling_and_password_input_work` |
| `<input type="range">` | **partial** | Track + knob rasterization and click-to-set value + `input`/`change`; no drag-scrubbing | `crates/banelit-shell/tests/dx.rs::range_slider_file_input_and_shortcut_work` |
| `<input type="file">` | **partial** | Click opens permissioned `open_file_dialog` and sets `value`; renders blank box (no filename label) and no multi-select/`accept` filter | `crates/banelit-shell/tests/dx.rs::range_slider_file_input_and_shortcut_work` |
| CSS `transition` | **partial** | Parses duration into `ComputedStyle::transition_ms`; does **not** interpolate/animate frames | `crates/banelit-shell/tests/dx.rs::range_slider_file_input_and_shortcut_work` |
| `Tab` focus cycling | **real** | `Tab` / `Shift+Tab` cycles focus across interactive controls | `crates/banelit-shell/tests/dx.rs::tab_focus_cycling_and_password_input_work` |
| CJK text shaping & line breaking | **optional-feature** | Requires `--features cjk` (bundles subsetted `MPLUS1p`, `NotoSansSC`, `NotoSansKR`) | `cargo test -p banelit-raster --features cjk`, `apps/notes-cjk` |

## Web APIs

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| Timers, microtasks, `requestAnimationFrame` | **real** | Driven by `Host::now_ms()` and event loop ticks | `crates/banelit-script/src/lib.rs::timers_and_promises_run_asynchronously` |
| Non-blocking `fetch()` | **real** | Background thread HTTP/HTTPS with `Permission::Network` + `allowed_hosts` + redirect checks | `crates/banelit-script/src/lib.rs::async_fetch_is_nonblocking_and_enforces_permissions`, `net_fetch_blocks_redirect_to_disallowed_host` |
| `Worker(url)` | **real** | OS-thread QuickJS runtime confined to app directory with `postMessage`/`terminate` | `crates/banelit-script/src/lib.rs::worker_stream_and_filereader_work` |
| `WebSocket(url)` | **partial** | RFC-6455 `ws://` client gated by `network` + `allowed_hosts`; `wss://` TLS not verified | `crates/banelit-script/src/lib.rs::websocket_indexeddb_and_event_bubbling_work` |
| `indexedDB` | **partial** | Persistent `storage.*` object stores gated by `Permission::Storage`; subset of IDB cursor/index API | `crates/banelit-script/src/lib.rs::websocket_indexeddb_and_event_bubbling_work` |
| `localStorage` / `sessionStorage` | **real** | Atomic disk-backed `localStorage` (permissioned) + in-memory `sessionStorage` | `crates/banelit-script/src/lib.rs::web_apis_window_location_storage_url_encoding_blob_and_fragment` |
| `ReadableStream` & `FileReader` | **real** | `getReader()`/`read()`/`cancel()` and `readAsText`/`readAsDataURL`/`readAsArrayBuffer` | `crates/banelit-script/src/lib.rs::worker_stream_and_filereader_work` |
| `URL`, `URLSearchParams`, `TextEncoder`/`Decoder`, `Blob`, `crypto` | **real** | Standard JS constructors/encoders + `crypto.randomUUID`/`getRandomValues` | `crates/banelit-script/src/lib.rs::web_apis_window_location_storage_url_encoding_blob_and_fragment` |
| DOM event bubbling (`stopPropagation`) | **real** | Bubbles up parent chain unless `stopPropagation()` called | `crates/banelit-script/src/lib.rs::websocket_indexeddb_and_event_bubbling_work` |

## Frameworks

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| ES modules + `importmap` | **real** | Relative file imports + `<script type="importmap">` + module-graph bundling in `banelit build` | `crates/banelit-script/src/lib.rs::es_modules_import_and_export_work`, `tools/cmd/banelit/main_test.go::TestCollectModulesExcludesUnreferencedSecret` |
| Zero-Node `.jsx` transpiler | **real** | Rust JSX-to-`h()` transform without Node/npm | `crates/banelit-shell/tests/dx.rs::react_compat_jsx_app_works_end_to_end` |
| Preact (`banelit new --template preact`) | **real** | Unmodified Preact ESM + hooks + keyed list; offline CLI template | `crates/banelit-shell/tests/dx.rs::preact_todo_multifile_app_works_end_to_end`, `tools/cmd/banelit/main_test.go::TestNewPreactTemplateOffline`, `apps/preact-todo` |
| `preact/compat` (`apps/react-app`) | **shim** | Aliases `react` / `react-dom` to `preact/compat` via `importmap`, not upstream React 18/19 | `crates/banelit-shell/tests/dx.rs::react_compat_jsx_app_works_end_to_end`, `apps/react-app` |
| Vue 3 | **partial** | Unmodified `vue.esm-browser.prod.js` runs reactivity/templates/events; no `.vue` SFC compiler or `banelit new` template | `crates/banelit-shell/tests/dx.rs::vue3_todo_app_works_end_to_end`, `apps/vue-todo` |
| Svelte 4 | **partial** | Real `svelte/internal` runtime on pre-compiled JS; no `.svelte` SFC compiler or `banelit new` template | `crates/banelit-shell/tests/dx.rs::svelte4_todo_app_works_end_to_end`, `apps/svelte-app` |

## Desktop & Media

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| OS file dialogs (`openFile`, `saveFile`) | **partial** | macOS (`osascript`), Linux (`zenity`), Windows (PowerShell); automated tests use `ReplayHost`, live Win/Linux unverified | `crates/banelit-script/src/lib.rs::host_apis_permissioned_and_replayable`, `docs/human-checks.md` |
| `app.notify`, `app.openExternal`, `app.acquireSingleInstance` | **partial** | Real OS calls (`osascript`/`notify-send`/PowerShell, `open`/`xdg-open`/`cmd`, OS lockfile) gated by permissions; live Win/Linux unverified | `crates/banelit-script/src/lib.rs::desktop_notify_open_external_and_single_instance`, `hardening_all_new_host_apis_enforce_permissions_and_bounds` |
| `filedrop`, `app.getLaunchUrl`, `app.setAutoStart` | **partial** | `winit` `DroppedFile`, `--url=`/`BANELIT_LAUNCH_URL`, LaunchAgent/`.desktop`/HKCU Run; `DroppedFile`/autostart tested headless | `crates/banelit-shell/tests/dx.rs::filedrop_and_autostart_respect_permissions` |
| `app.registerShortcut` | **partial** | In-app `mod+<key>` shortcut (`UiEvent::Shortcut`); **not** global OS hotkey when unfocused | `crates/banelit-shell/tests/dx.rs::range_slider_file_input_and_shortcut_work` |
| `.app` / `.dmg` / `.deb` packaging | **partial** | `.app` + `.dmg` (`hdiutil` macOS) + pure-Go `.deb` (`ar`+`tar.gz`); `.deb`/`.dmg` install on fresh machines in `docs/human-checks.md` | `tools/cmd/banelit/main_test.go::TestPackageBundlesPerOS`, `TestPackageDebArchive` |
| `<canvas>` 2D | **real** | `getContext("2d")` (`fillRect`, `strokeRect`, `clearRect`, `beginPath`, `moveTo`, `lineTo`, `arc`, `fill`, `stroke`) to `Framebuffer` | `crates/banelit-shell/tests/dx.rs::canvas_2d_and_css_transform_render_pixels` |
| CSS `transform` | **real** | `none`, `translate(x, y)`, `translateX(x)`, `translateY(y)` | `crates/banelit-shell/tests/dx.rs::canvas_2d_and_css_transform_render_pixels` |

## DevTools, Plugins & Hardening

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| Multi-file `banelit dev` | **partial** | Watches `.html`/`.css`/`.js`/`.jsx`/`.mjs` and restarts on change; no live HMR state preservation | `tools/cmd/banelit/main_test.go::TestDirMaxModTime`, `tools/cmd/banelit/main.go` |
| `banelit inspect --json` | **real** | Outputs DOM count, styles, JS heap objects, and captured `console_logs` | `crates/banelit-shell/tests/dx.rs::devtools_inspect_json_and_console_logs_work` |
| Sandboxed `PluginRegistry` (`app.callPlugin`) | **real** | Rust `BaneLitPlugin` trait gated by `PermissionPolicy`; no dynamic `.dylib`/`.so` loader | `crates/banelit-core/src/plugin.rs::plugin_registry_denies_without_required_permission` |
| Permission & bounds hardening | **real** | Deny-by-default permissions + URL/host/bounds checks across all JS host APIs | `crates/banelit-script/src/lib.rs::hardening_all_new_host_apis_enforce_permissions_and_bounds` |

## Font Packs & Script Shaping

| Feature | Status | Notes | Proof (Test / Demo) |
|---|---|---|---|
| `latin` (default) | **real** | `Inter.ttf` + `JetBrainsMono-Regular.ttf` (`3.6 MB` release binary, unchanged) | `crates/banelit-raster/src/glyph.rs::proportional_font_and_shaping` |
| `cjk-sc`, `cjk-tc`, `cjk-jp`, `cjk-kr` | **optional-feature** | `cjk-kr` covers all 11,172 Hangul syllables + Jamo; `--fonts cjk` enables all 4 | `crates/banelit-raster/tests/cjk_notes.rs`, `crates/banelit-raster/tests/font_packs.rs` |
| `arabic`, `hebrew`, `indic`, `thai` | **optional-feature** | OpenType shaping via `rustybuzz` (`guess_segment_properties` + RTL bidi grouping) | `crates/banelit-raster/tests/font_packs.rs::arabic_hebrew_bidi_and_indic_shaping_produce_shaped_glyphs` |
| `emoji`, `cyrillic-greek-vietnamese`, `symbols`, `math` | **optional-feature** | Monochrome vector `NotoEmoji` + `NotoSansExt` + `NotoSansSymbols2` + `NotoSansMath` | `crates/banelit-raster/tests/font_packs.rs::every_font_pack_has_glyphs_and_renders_deterministically` |
| `--fonts <pack,...>`, `--fonts all`, `--fonts auto` | **real** | CLI flag + `banelit.json` manifest; `auto` scans app HTML/JS/CSS for used packs | `tools/cmd/banelit/main_test.go::TestResolveFontsOptionAndWarnings` |
| `--fonts system-fallback` | **optional-feature** | Opt-in OS font directory scan; **breaks identical pixels across OSes** | `crates/banelit-raster/Cargo.toml` (`system-fallback`), `tools/cmd/banelit/main_test.go` |
