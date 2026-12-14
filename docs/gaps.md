# BaneLit Feature Gap Analysis (vs Electron / Tauri)

Grounded in the codebase (`crates/banelit-core`, `crates/banelit-layout`, `crates/banelit-raster`, `crates/banelit-script`, `crates/banelit-shell`, `crates/banelit-cli`). Statuses: **working**, **partial**, **missing**.

---

## 1. HTML (`crates/banelit-core/src/html.rs`)

| Feature | Status | Code Reality |
|---|---|---|
| Document & structure tags (`html`, `head`, `title`, `style`, `script`, `body`, `div`, `section`, `header`, `footer`, `main`, `nav`) | **working** | `ALLOWED_TAGS` (`html.rs:5-10`) |
| Typography & list tags (`p`, `h1`–`h6`, `ul`, `ol`, `li`, `span`, `a`, `strong`, `em`, `code`, `br`) | **working** | `ALLOWED_TAGS`; `<a>` has no navigation/click default yet |
| Form & interactive tags (`button`, `input`, `textarea`, `dialog`) | **partial** | Text `input`, `textarea`, `button`, `dialog` work; missing `<label>`, `<select>`, `<option>`, `<form>`, `<fieldset>`, `checkbox`/`radio`/`range`/`file` inputs |
| Data & menu tags (`table`, `thead`, `tbody`, `tr`, `th`, `td`, `menu`, `menuitem`) | **partial** | Layout & basic table/menu rendering work; no `colspan`/`rowspan`, no native OS menu binding |
| Media & vector tags (`img`, `svg`, `rect`, `circle`, `line`, `path`) | **partial** | PNG/JPEG `img` (`data:` or file) and 4 SVG primitives work; missing `<video>`, `<audio>`, `<canvas>`, `<iframe>`, `<polygon>`, `<text>`, `<g>`, `<defs>`, `<use>` |
| Attributes (`id`, `class`, `type`, `value`, `placeholder`, `disabled`, `open`, `dir`, `role`, `aria-label`, `href`, `src`, `alt`, `width`, `height`, `viewbox`, `data-*`, SVG attrs) | **partial** | `ALLOWED_ATTRS` (`html.rs:14-46`); `placeholder` parsed but not rendered; `style="..."` inline attr rejected; missing `tabindex`, `name`, `checked`, `for`, `title`, `aria-*` beyond `aria-label` |
| External `<link rel="stylesheet">` / `<script src="...">` | **missing** | Only inline `<style>` and `<script>` supported |

---

## 2. CSS (`crates/banelit-core/src/css.rs`, `banelit-layout`, `banelit-raster`)

| Feature | Status | Code Reality |
|---|---|---|
| Selectors (`*`, `tag`, `.class`, `#id`, `A B`, `A > B`, `A, B`, `:hover`, `:focus`, `:active`, `:disabled`) | **partial** | Missing attribute selectors (`[type="text"]`), `:first-child`/`:nth-child`, `:checked`, `:not()`, `::before`/`::after`, `+`/`~` combinators |
| Box model (`display: block|inline|flex|grid|table|table-row|table-cell|none`, `box-sizing`, `width`/`height`/`min-*`/`max-*`, `margin`, `padding`, `border`, `border-radius`) | **partial** | Missing `inline-block`, `inline-flex`, `border-top/right/bottom/left` shorthands, `rem`/`em`/`vw`/`vh` units, `calc()`, per-corner `border-radius` |
| Flexbox (`flex-direction`, `justify-content`, `align-items`, `flex-grow`, `flex-shrink`, `flex-basis`, `gap`) | **partial** | Missing `flex-wrap`, `row-gap`/`column-gap`, `align-self`, `align-content`, `order`, `flex` shorthand |
| Grid (`grid-template-columns` with `px`, `fr`, `repeat`) | **partial** | Missing `grid-template-rows`, `grid-column`/`grid-row` spans, `minmax()`, `auto-fit`/`auto-fill` |
| Positioning (`position: static|relative|absolute|fixed|sticky`, `top`, `right`, `bottom`, `left`, `z-index`) | **missing** | Not in `Decl` (`css.rs:269-308`) |
| Visual (`background-color`, `color`, `opacity`, `overflow`, `visibility`) | **partial** | Missing `background` shorthand, `linear-gradient`, `background-image`, `box-shadow`, `outline`, `cursor`, `transform`, `filter`, `transition`/`animation` |
| Typography (`font-size`, `font-weight`, `line-height`, `text-align`, `direction`) | **partial** | `rtl` parsed in `Direction`, not shaped via bidi; missing `font-family`, `font-style` (italic), `text-decoration` (underline/line-through), `white-space` (`nowrap`/`pre`), `text-overflow: ellipsis`, `letter-spacing` |
| At-rules & variables (`--var`, `var()`, `@media`, `@keyframes`, `@font-face`) | **missing** | CSS custom properties and media queries rejected at parse time |

---

## 3. DOM & JavaScript (`crates/banelit-script/src/lib.rs`)

| Feature | Status | Code Reality |
|---|---|---|
| Engine (`QuickJsEngine`) | **working** | ES2023 via `rquickjs`; synchronous eval & event dispatch |
| DOM queries (`document.getElementById`, `querySelector`, `createElement`) | **partial** | `querySelector` only handles `#id`, `.class`, `tag`; missing `querySelectorAll`, `createTextNode`, `document.body`, `document.head` |
| Element properties & tree (`textContent`, `value`, `scrollTop`, `getAttribute`, `setAttribute`, `removeAttribute`, `appendChild`, `removeChild`, `classList`) | **partial** | Missing `innerHTML`/`outerHTML`, `children`, `parentNode`, `nextElementSibling`, `remove()`, `insertBefore()`, `replaceChildren()`, `dataset`, `style.*`, `focus()`, `blur()`, `checked`, `disabled` property |
| Events (`addEventListener`, `click`, `input`, `keydown`? etc.) | **partial** | `addEventListener` registers JS callback; missing `removeEventListener`, bubbling/capture, `preventDefault()`, `stopPropagation()`, `KeyboardEvent` (`key`, `code`, `ctrlKey`), `MouseEvent` coords, `change`, `submit`, `focus`/`blur` events, `DOMContentLoaded` |
| Timers & async (`setTimeout`, `setInterval`, `clearTimeout`, `requestAnimationFrame`, `queueMicrotask`, `Promise` resolution loop) | **missing** | No event-loop timer/microtask pump in `ShellRunner` |
| Storage (`storage.getItem`, `setItem`, `removeItem`) | **partial** | Custom `storage` global (not `localStorage`/`sessionStorage`); TSV-backed; denied by default unless permitted |
| Networking (`net.fetch`) | **partial** | Synchronous `curl` GET-only wrapper returning `{ok, text|error}`; missing standard `fetch()`, `POST`/`PUT`/`DELETE`, headers, JSON body, `WebSocket`, `EventSource` |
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
| Notifications, deep links, drag-and-drop, global shortcuts, power/screen info | **missing** | Not implemented |
| Auto-updater (`banelit-cli/src/updater.rs`) | **partial** | Local signed file-swapper with `BANELIT_UPDATE_PUBKEY` pinning, downgrade & traversal checks; disabled by default, no HTTP manifest/download |
| Code signing, notarization, installers (`.dmg`, `.msi`, `.deb`/AppImage) | **missing** | Only basic `.app` / binary bundling in `tools/cmd/banelit` |
| DevTools (inspector, console, profiler, hot-reload) | **partial** | `banelit dev` restarts on HTML file change; no live DOM/style inspector, JS console, or network panel |

---

## 5. Real Open-Source UI Probes

- **TodoMVC excerpt** (`<section>`, `<header>`, `<input type="checkbox">`, `<label for="...">`, `border-bottom`, `text-decoration: line-through`):
  - Before Batch 1: failed at HTML (`unsupported HTML element <label>`).
  - After Batch 1: `HTML_OK (nodes=38)`; next blocker `CSS_ERR: unsupported CSS property background` (and `position`, `box-shadow`).
- **Card + Toolbar excerpt** (`flex-wrap`, `border-bottom`, `inline-block`, `text-decoration: underline`, `cursor`, `<label for="...">`, `<input type="checkbox">`):
  - Before Batch 1: failed at HTML (`unsupported HTML element <label>`).
  - After Batch 1: `HTML_OK (nodes=23)`; next blocker `CSS_ERR: unsupported CSS property flex-wrap` (and `display: inline-block`, `cursor`).

