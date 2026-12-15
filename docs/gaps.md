# BaneLit Feature Gap Analysis (vs Electron / Tauri)

Grounded in the codebase (`crates/banelit-core`, `crates/banelit-layout`, `crates/banelit-raster`, `crates/banelit-script`, `crates/banelit-shell`, `crates/banelit-cli`). Statuses: **working**, **partial**, **missing**.

---

## 1. HTML (`crates/banelit-core/src/html.rs`)

| Feature | Status | Code Reality |
|---|---|---|
| Document & structure tags (`html`, `head`, `title`, `style`, `script`, `body`, `div`, `section`, `header`, `footer`, `main`, `nav`) | **working** | `ALLOWED_TAGS` (`html.rs:5-10`) |
| Typography & list tags (`p`, `h1`–`h6`, `ul`, `ol`, `li`, `span`, `a`, `strong`, `em`, `code`, `br`) | **working** | `ALLOWED_TAGS`; `<a>` has no navigation/click default yet |
| Form & interactive tags (`button`, `input`, `textarea`, `select`, `option`, `label`, `dialog`) | **partial** | Text `input`, `checkbox`, `radio`, `range`, `file`, `textarea`, `select`/`option`, `label for`, `button`, `dialog` work; missing `<form>`, `<fieldset>`, `date` input |
| Data & menu tags (`table`, `thead`, `tbody`, `tr`, `th`, `td`, `menu`, `menuitem`) | **partial** | Layout & basic table/menu rendering work; no `colspan`/`rowspan`, no native OS menu binding |
| Media & vector tags (`img`, `svg`, `rect`, `circle`, `line`, `path`) | **partial** | PNG/JPEG `img` (`data:` or file) and 4 SVG primitives work; missing `<video>`, `<audio>`, `<canvas>`, `<iframe>`, `<polygon>`, `<text>`, `<g>`, `<defs>`, `<use>` |
| Attributes (`id`, `class`, `type`, `value`, `placeholder`, `disabled`, `open`, `dir`, `role`, `aria-label`, `href`, `src`, `alt`, `width`, `height`, `viewbox`, `data-*`, SVG attrs) | **partial** | `ALLOWED_ATTRS` (`html.rs:14-46`); `placeholder` parsed but not rendered; `style="..."` inline attr rejected; missing `tabindex`, `name`, `checked`, `for`, `title`, `aria-*` beyond `aria-label` |
| External `<link rel="stylesheet">` / `<script src="...">` | **missing** | Only inline `<style>` and `<script>` supported |

---

## 2. CSS (`crates/banelit-core/src/css.rs`, `banelit-layout`, `banelit-raster`)

| Feature | Status | Code Reality |
|---|---|---|
| Selectors (`*`, `tag`, `.class`, `#id`, `A B`, `A > B`, `A, B`, `:hover`, `:focus`, `:active`, `:disabled`) | **partial** | Missing attribute selectors (`[type="text"]`), `:first-child`/`:nth-child`, `:checked`, `:not()`, `::before`/`::after`, `+`/`~` combinators |
| Box model (`display: block|inline|inline-block|flex|grid|table|table-row|table-cell|none`, `box-sizing`, `width`/`height`/`min-*`/`max-*`, `margin`, `padding`, `border`/`border-top/right/bottom/left`, `border-radius`) | **partial** | Missing `inline-flex`, `rem`/`em`/`vw`/`vh` units, `calc()`, per-corner `border-radius` |
| Flexbox (`flex-direction`, `flex-wrap`, `justify-content`, `align-items`, `flex-grow`, `flex-shrink`, `flex-basis`, `gap`) | **partial** | Missing `row-gap`/`column-gap`, `align-self`, `align-content`, `order`, `flex` shorthand |
| Grid (`grid-template-columns` with `px`, `fr`, `repeat`) | **partial** | Missing `grid-template-rows`, `grid-column`/`grid-row` spans, `minmax()`, `auto-fit`/`auto-fill` |
| Positioning (`position: static|relative|absolute|fixed`, `top`, `right`, `bottom`, `left`, `z-index`) | **partial** | `static`/`relative`/`absolute`/`fixed` + `z-index` work; missing `sticky` |
| Visual (`background`/`background-color`, `color`, `opacity`, `box-shadow`, `overflow`, `visibility`) | **partial** | `transition` duration parsed (`transition_ms`); missing `linear-gradient`, `background-image`, `outline`, `cursor`, `filter`, `animation` |
| Typography (`font-size`, `font-weight`, `line-height`, `text-align`, `text-decoration`, `direction`) | **partial** | `rtl` parsed in `Direction`, not shaped via bidi; `underline`/`line-through` work; missing `font-family`, `font-style`, `white-space`, `text-overflow: ellipsis`, `letter-spacing` |
| At-rules & variables (`--var`, `var()`, `@media`, `@keyframes`, `@font-face`) | **partial** | `--var` and `var(--name, fallback)` work; `@media`, `@keyframes`, `@font-face` rejected at parse time |

---

## 3. DOM & JavaScript (`crates/banelit-script/src/lib.rs`)

| Feature | Status | Code Reality |
|---|---|---|
| Engine (`QuickJsEngine`) | **working** | ES2023 via `rquickjs`; synchronous eval & event dispatch |
| DOM queries (`document.getElementById`, `querySelector`, `createElement`, `createElementNS`, `createTextNode`) | **partial** | `querySelector` only handles `#id`, `.class`, `tag`; missing `querySelectorAll`, `document.body`, `document.head` |
| Element properties & tree (`textContent`, `innerHTML`, `value`, `checked`, `disabled`, `id`, `className`, `nodeType`, `data`, `childNodes`, `firstChild`, `nextSibling`, `parentNode`, `insertBefore`, `remove`, `attributes`, `scrollTop`, `getAttribute`, `setAttribute`, `removeAttribute`, `appendChild`, `removeChild`, `classList`) | **partial** | `innerHTML` parses strictly and frees detached nodes; missing `outerHTML`, `children`, `replaceChildren()`, `dataset`, `style.*`, `focus()`, `blur()` |
| Events (`addEventListener`, `removeEventListener`, `click`, `input`, `change`) | **partial** | Cached node wrappers + `onclick`/`oninput`/`onchange`/`onscroll` props; missing bubbling/capture, `KeyboardEvent`, `MouseEvent` coords, `submit`, `focus`/`blur` events, `DOMContentLoaded` |
| Timers & async (`setTimeout`, `setInterval`, `clearTimeout`, `clearInterval`, `requestAnimationFrame`, `queueMicrotask`, `Promise` job queue) | **working** | QuickJS job queue drained after eval/events; `ShellRunner::about_to_wait` pumps timers via `ControlFlow::WaitUntil` |
| Storage (`storage.getItem`, `setItem`, `removeItem`) | **partial** | Custom `storage` global (not `localStorage`/`sessionStorage`); TSV-backed; denied by default unless permitted |
| Networking (async `fetch(url)` & `net.fetch(url)`) | **partial** | Non-blocking `Promise`-based `fetch()` GET with `PermissionPolicy` + per-redirect checks; missing `POST`/`PUT`/`DELETE`, request headers, `WebSocket`, `EventSource` |
| Errors & diagnostics (`console.log`) | **partial** | Only `console.log`; missing `console.warn`/`error`, `window.onerror`, `JSON`/`URL`/`TextEncoder` polyfills beyond QuickJS builtins |

---

## 4. OS & Desktop Features (`crates/banelit-core/src/host.rs`, `crates/banelit-shell/src/`)

| Feature | Status | Code Reality |
|---|---|---|
| Single native window (`winit` + `softbuffer`) | **working** | Resizing, HiDPI scale factor, scrollbars, mouse/keyboard input |
| Accessibility (`accesskit_winit`) | **partial** | Tree update & `Focus`/`Click`/`SetValue` actions implemented; interactive screen-reader walk-throughs unverified |
| IME & text editing (`TextEditor`, `WindowEvent::Ime`) | **partial** | Preedit/commit & cursor area wired; live OS CJK IME interactive testing unverified |
| Clipboard (`clipboard.readText`/`writeText`, editor copy/paste) | **partial** | `NativeHost` uses `pbcopy`/`pbpaste`, `xclip`, `powershell`/`clip`; `editor.rs` only uses `pbcopy`/`pbpaste` on macOS (in-memory fallback on Linux/Windows) |
| File dialogs (`dialog.openFile`/`saveFile`) | **partial** | macOS (`osascript`) and Linux (`zenity`) work; Windows returns `"unsupported"`; no multi-select, directory picker, or file filters |
| Application menu (`app.setMenu`) | **missing** | `NativeHost::set_menu` returns `Err("unsupported")` |
| System tray (`app.setTray`) | **missing** | `NativeHost::set_tray` returns `Err("unsupported")` |
| Multiple windows (`app.openWindow`) | **missing** | `ShellRunner` holds single `window: Option<Rc<Window>>`; `NativeHost::open_window` returns `Err("unsupported")` |
| Notifications, deep links, drag-and-drop, in-app shortcuts, power/screen info | **partial** | `app.notify`, `app.getLaunchUrl`, `filedrop`, `app.setAutoStart`, `app.registerShortcut` work; missing global OS shortcuts, power/screen info |
| Auto-updater (`banelit-cli/src/updater.rs`) | **partial** | Local signed file-swapper with `BANELIT_UPDATE_PUBKEY` pinning, downgrade & traversal checks; disabled by default, no HTTP manifest/download |
| Code signing, notarization, installers (`.dmg`, `.msi`, `.deb`/AppImage) | **missing** | Only basic `.app` / binary bundling in `tools/cmd/banelit` |
| DevTools (inspector, console, profiler, hot-reload) | **partial** | `banelit dev` restarts on HTML file change; no live DOM/style inspector, JS console, or network panel |

---

## 5. Real Open-Source UI Probes

- **TodoMVC excerpt**: now passes `HTML_OK` + `CSS_OK` (full `apps/todo/index.html` runs end-to-end: add, complete, filter, `<select>` popup, delete).
- **Card + Toolbar excerpt** (`flex-wrap`, `border-bottom`, `inline-block`, `text-decoration: underline`, `cursor`, `<label for="...">`, `<input type="checkbox">`):
  - `cursor` now supported; remaining CSS gaps tracked in `docs/porting.md` (`window`, `location`, `localStorage`).
- **Unmodified Preact 10.25.4, Vue 3.5.13, and Svelte 4.2.19**:
  - `apps/preact-todo/` (`preact` + `hooks`), `apps/react-app/` (`preact/compat` + zero-Node `.jsx`), `apps/vue-todo/` (`vue.esm-browser.prod.js` template compiler + reactivity), and `apps/svelte-app/` (`svelte/internal` compiled component) all run end-to-end (add, toggle, delete).
  - Remaining gaps: native menus/tray/multi-window, global OS shortcuts, `.msi` installer, interpolated CSS transitions/animations, audio/video; manual human checks in `docs/human-checks.md`.

