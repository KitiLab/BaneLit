# BaneLit Progress

## Current Milestone
Batch 18 Complete (`input[type="range"]`, `input[type="file"]`, CSS `transition`, `app.registerShortcut`; Batches 5–18 complete, remaining manual checks in docs/human-checks.md)

## Done
- **Batch 18 (Form Controls, Transitions & Shortcuts)**:
  - `<input type="range">` slider (layout, raster track+thumb, click-to-set value + `input`/`change` events) and `<input type="file">` (permissioned `open_file_dialog`, sets `value` + `change`).
  - CSS `transition` parsing (`transition_ms` on `ComputedStyle`).
  - `app.registerShortcut(combo, fn)` (`UiEvent::Shortcut` wired from `winit` `cmd/ctrl + key` -> `dispatch_shortcut`).
  - Layout fix: `input[type="range"]` and `input[type="file"]` are no longer swallowed as empty inline runs.
- **Batch 17 (Hardening & Security Audit)**:
  - Added `hardening_all_new_host_apis_enforce_permissions_and_bounds` in `crates/banelit-script/src/lib.rs` covering `Worker`, `WebSocket`, `app.notify`, `app.openExternal`, `app.setAutoStart`, and `PluginRegistry`.
  - Updated `docs/security-review.md` (Batches 5–16 surface) and `docs/human-checks.md` (manual Windows/Linux dialogs, notifications, `.dmg`/`.deb` installer checks).
- **Batch 16 (DevTools & Sandboxed Plugins)**:
  - `banelit dev` multi-file hot reload across `.html`/`.css`/`.js`/`.jsx`/`.mjs`.
  - `BaneLitApp::inspect_json()` + `banelit inspect --json` (DOM count, styles, JS heap objects, captured `console_logs`).
  - `banelit_core::plugin::{BaneLitPlugin, PluginRegistry}` + JS `app.callPlugin(name, op, arg)` gated by `PermissionPolicy`.
- **Batch 15 (Media: `<canvas>` 2D + CSS `transform`)**:
  - `<canvas>` 2D (`getContext("2d")`: `fillRect`, `strokeRect`, `clearRect`, `beginPath`, `moveTo`, `lineTo`, `arc`, `fill`, `stroke`) rendered to `Framebuffer`.
  - CSS `transform` (`none`, `translate(x, y)`, `translateX(x)`, `translateY(y)`).
- **Batch 14 (Desktop Installers, DnD, Deep Links, Auto-Start)**:
  - `WindowEvent::DroppedFile` -> permissioned `window` `"filedrop"` event.
  - `app.getLaunchUrl()`, permissioned `app.setAutoStart(name, enabled)` (macOS LaunchAgent / Linux `.desktop` / Windows HKCU Run).
  - `banelit package --format dmg` (`hdiutil`) and `--format deb` (pure-Go `.deb` `ar` + `tar.gz`).
- **Batch 13 (Desktop OS Integrations)**:
  - Windows PowerShell `OpenFileDialog` / `SaveFileDialog` (env-var parameterized).
  - Permissioned `app.notify(title, body)` (`Permission::Notifications`, `HostEvent::Notify`, macOS/Linux/Windows).
  - Permissioned `app.openExternal(url)` (host-allowlisted) and `app.acquireSingleInstance(name)` (OS lockfile).
- **Batch 12 (Frameworks: Vue 3 + Svelte 4)**:
  - `SVGElement`/`HTMLElement`/`Element`/`Node`, `document.createComment`, `document.head`/`body`, `el.tagName`, `navigator`.
  - Verified end-to-end apps for Vue 3 (`apps/vue-todo`) and Svelte 4 (`apps/svelte-app`) alongside Preact (`apps/preact-todo`) and React compat (`apps/react-app`).
  - Untracked `bench/electron-notes/package-lock.json` (eliminated all 47 Dependabot alerts).
- **Batch 11 (WebSocket, indexedDB, Event Bubbling)**:
  - `WebSocket(url)` (`ws://` RFC-6455 client gated by `network` + `allowed_hosts`), persistent `indexedDB` object stores (gated by `storage` permission), and DOM `Event` bubbling with `stopPropagation()`.
- **Batch 10 (Async Web APIs)**:
  - `Worker(url)`: real OS-thread QuickJS runtime confined to app directory with `postMessage`/`onmessage`/`terminate()`.
  - `ReadableStream` (`getReader()`, `read()`, `cancel()`, `releaseLock()`) and `FileReader` (`readAsText`, `readAsDataURL`, `readAsArrayBuffer`).
- **Batch 9 (UI & CSS polish)**:
  - CSS selectors: `[attr]` / `[attr="val"]` and `:nth-child(even|odd|N)`.
  - Keyboard & controls: `Tab` / `Shift+Tab` focus cycling across controls, `<input type="password">` masking (`•`), and local `<link rel="stylesheet">` inlining in `banelit build`/`package`.
- **Batch 8 (Web APIs)**:
  - `window` global alias, `window.addEventListener`/`removeEventListener`/`dispatchEvent`, `window.location` (`hashchange`), `window.history` (`pushState`/`replaceState`).
  - `localStorage` (backed by atomic `storage.*` with permission checks) + `sessionStorage`, `URL`, `URLSearchParams`, `TextEncoder`, `TextDecoder`, `atob`, `btoa`, `Blob`, `crypto.randomUUID`/`getRandomValues`, and `document.createDocumentFragment()`.
- **Batch 7 (UI & CSS)**:
  - HTML metadata & stylesheets: `<html lang>`, `<meta>`, `<noscript>`, `<form>`, `<i>`, `<small>`, `<hr>`, and local `<link rel="stylesheet" href="...">` confined to app dir.
  - CSS: `font-family`, `cursor`, `flex` shorthand, `em`/`rem` length units, `@media` queries (with viewport resize restyle).
  - DOM/Events: JS `el.style.*` inline style Proxy + `<button type="submit">` form submit synthesis.
- **Batches 1–6**:
  - DOM mutation (`innerHTML`), timers/microtasks/`rAF`, async non-blocking `fetch()`, `<select>` popup, CSS variables/shorthand/box-shadow/positioning, detached-node & JS wrapper cache pruning over 10,000 redraws.
  - Relative ES module imports, `<script type="importmap">`, `banelit new --template preact`, module-graph-only bundling in `build`/`package` (unreferenced files excluded), zero-Node `.jsx` transpilation (`crates/banelit-script/src/jsx.rs`), and `preact/compat` (`apps/react-app`).
- **v0.1.0 (M0–M5 + Refinement)**: Core HTML/CSS/JS runtime, virtualized notes app, DPI scaling, AccessKit + IME, 1x/2x golden PNGs across Linux/macOS/Windows CI.
- **v0.2.0 (Text and images)**: `Inter.ttf` + `rustybuzz` shaping, `--features cjk`, CJK line breaking, PNG/JPEG `<img>`, `<svg>` subset, CJK notes byte-identical across CI (`3.12 MB`, `282.60 ms`, `26.5 MB`, `0.00%` idle CPU).
- **v0.3.0 (Developer experience)**: `format_with_source`, `banelit check`, `inspect` matched rules, `test` by role/label, redacted crash replay, 4 apps, `docs/getting-started.md` (`3.14 MB`, `300.71 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v0.4.0 (Real apps)**: CSS Grid, permissioned/replayable Host APIs, per-OS packaging, Ed25519 signed updates with rollback (`3.22 MB`, `343.12 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v0.5.0 (Global and accessible)**: RTL & bidi, atomic IME preedit+commit, full AccessKit roles & `Focus`/`Click`/`SetValue` actions (`3.22 MB`, `301.05 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v1.0.0-rc.1 (Stability)**:
  - Frozen & versioned [docs/subset-spec.md](docs/subset-spec.md) (`1.0.0-rc.1`).
  - [docs/compatibility-policy.md](docs/compatibility-policy.md) + permanent compatibility suite (`crates/banelit-shell/tests/compat_apps.rs`) across all 4 example apps.
  - [docs/security-review.md](docs/security-review.md) + `MAX_HTML_DEPTH = 128` recursion guard in `html.rs`.
  - Docs finalized (`README.md`, translations, `PROGRESS.md`).

## Human Checks Pending
- See [docs/human-checks.md](docs/human-checks.md) for VoiceOver, Narrator/Orca, OS IME, live Linux/Windows GUI checks, code signing, and outside developer feedback.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `cargo test -p banelit-raster --features cjk`
- `(cd tools && go test ./...)`
- `cargo run -p banelit-cli -- check apps/`
