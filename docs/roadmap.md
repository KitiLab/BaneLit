# BaneLit Roadmap to Replace Electron & Tauri

Derived from [docs/gaps.md](gaps.md). Every item requires: spec entry in [docs/subset-spec.md](subset-spec.md), automated test, and usage in a real demo app (no mocks/stubs counted as done).

---

## Phase 1: UI Basics
1. **CSS Box & Shorthand Essentials:**
   - Per-side borders (`border-top`, `border-right`, `border-bottom`, `border-left`, `border-color`, `border-style`, `border-width`).
   - `display: inline-block`, `flex-wrap: wrap`, `flex` shorthand, `white-space: nowrap | pre-wrap`, `text-decoration: underline | line-through`, `cursor: pointer | text | default`.
2. **Positioning & Layering:**
   - `position: relative | absolute | fixed`, `top`, `right`, `bottom`, `left`, `z-index` (needed for dropdowns, tooltips, modals, sticky headers).
3. **CSS Variables & Units:**
   - `--custom-prop` + `var(--name, fallback)`, `rem`/`em`, `box-shadow`, `outline`.
4. **Form Controls & Semantics:**
   - `<label for="...">`, `<input type="checkbox">`, `<input type="radio">`, `<select>` / `<option>`, `placeholder` rendering, `tabindex` keyboard focus traversal.
5. **DOM Ergonomics:**
   - `el.children`, `el.parentNode`, `el.remove()`, `el.insertBefore()`, `el.dataset`, `el.style.<prop>`, `document.querySelectorAll()`, `focus()` / `blur()`.

## Phase 2: Web APIs
1. **Async Event Loop & Timers:**
   - `setTimeout`, `setInterval`, `clearTimeout`, `clearInterval`, `requestAnimationFrame`, `queueMicrotask` driven by `ShellRunner` event loop.
2. **Standard `fetch()` & `WebSocket`:**
   - Promise-based `fetch(url, { method, headers, body })` with Rust HTTP/TLS client (replacing `curl` subprocess), preserving `PermissionPolicy` per-redirect checks.
   - `WebSocket` client for real-time apps.
3. **Standard Storage & Events:**
   - `localStorage` alias/compatible API, `KeyboardEvent` (`key`, `code`, `shiftKey`/`ctrlKey`/`metaKey`), `MouseEvent` coordinates, `preventDefault()`, `stopPropagation()`, bubbling.
4. **Clipboard & Drag-and-Drop:**
   - Cross-platform native clipboard in `editor.rs` (Linux Wayland/X11 + Windows Win32), `WindowEvent::HoveredFile` / `DroppedFile` wired to DOM `drop` events.

## Phase 3: Frameworks
1. **Selector & DOM Completeness for Signals / Preact / Solid / Svelte / Vanilla JSX:**
   - `innerHTML` (parsed through strict `html.rs` allowlist), `createTextNode`, `DocumentFragment`, `replaceChildren`, `MutationObserver` (if needed) or direct VDOM/fine-grained DOM bindings.
2. **Real-World Framework Smoke Apps:**
   - Run unmodified Preact / Solid / Svelte compiled bundles inside BaneLit with automated UI + golden tests.

## Phase 4: Desktop Features
1. **Multi-Window Management:**
   - `ShellRunner` `BTreeMap<WindowId, WindowState>` so `app.openWindow` creates real OS windows with independent `BaneLitApp` instances and IPC/events.
2. **Native Menus & System Tray:**
   - Real OS menu bar (`muda` or native AppKit/Win32/GTK) and tray icon (`tray-icon` or native) with click callbacks into JS.
3. **Windows File Dialogs & OS Polish:**
   - Native Win32 `IFileOpenDialog`/`IFileSaveDialog`, multi-select, file extension filters, native notifications.
4. **Auto-Updater & Packaging:**
   - HTTPS manifest + binary download, OS code-signing/notarization hooks, `.dmg` / `.msi` / `.deb` / `AppImage` packaging.

## Phase 5: Media
1. **Canvas 2D (`<canvas>`)** for charts, custom drawing, and games.
2. **Expanded SVG** (`<g>`, `<defs>`, `<linearGradient>`, `<polygon>`, `<text>`, `transform`).
3. **Audio & Video** playback (`<audio>`, `<video>`) via OS/lightweight codecs.

## Phase 6: Plugins
1. **Typed Rust-to-JS Plugin Trait:**
   - Capability-gated native plugin registration (`PermissionPolicy` integration + `RecordingHost`/`ReplayHost` support).
2. **Filesystem & SQLite / Key-Value Plugins:**
   - Scoped directory access (`appDataDir`, `downloads`) and embedded storage plugins.

## Phase 7: DevTools
1. **Live Inspector Overlay / Side Window:**
   - Computed styles, box model, DOM tree, and layout bounds.
2. **JS Console & Error Overlay:**
   - Runtime errors, `console.log`/`warn`/`error` stream, and CSS/HTML hot-reload without losing state.
