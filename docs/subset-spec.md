# BaneLit HTML & CSS Subset Spec

**Version**: `1.0.0-rc.1` (Frozen)

Unsupported elements, attributes, selectors, properties, or values are rejected at parse time with a diagnostic (`file`, `line`, `col`, `reason`, `suggested_fix`). Never panic on bad input.

## HTML Subset
- Document: `<!DOCTYPE html>`, `<html>`, `<head>`, `<title>`, `<meta>`, `<link>` (local `rel="stylesheet"` loaded; icon/manifest metadata ignored), `<noscript>`, `<style>`, `<body>`.
- Block/Container: `<div>`, `<section>`, `<header>`, `<footer>`, `<main>`, `<nav>`, `<form>`, `<p>`, `<pre>`, `<h1>`..`<h6>`, `<ul>`, `<ol>`, `<li>`, `<hr>`.
- Inline/Text: `<span>`, `<a>`, `<strong>`, `<em>`, `<i>`, `<small>`, `<code>`, `<br>`.
- Media & Vector (v0.2+): `<img>` (`src`, `alt`, `width`, `height` — PNG/JPEG), `<canvas>` (`width`, `height`, `getContext("2d")`: `fillRect`, `strokeRect`, `clearRect`, `beginPath`, `moveTo`, `lineTo`, `arc`, `fill`, `stroke`), `<svg>` (`viewBox`, `width`, `height`), `<rect>` (`x`, `y`, `width`, `height`, `rx`, `fill`, `stroke`, `stroke-width`), `<circle>` (`cx`, `cy`, `r`, `fill`, `stroke`, `stroke-width`), `<line>` (`x1`, `y1`, `x2`, `y2`, `stroke`, `stroke-width`), `<path>` (`d` with `M/L/H/V/Q/C/Z`, `fill`, `stroke`, `stroke-width`).
- Interactive/Controls: `<button>`, `<input>` (`type="text"` | `"password"` | `"number"` | `"email"` | `"search"` | `"url"` | `"range"` | `"date"` | `"file"` | `"checkbox"` | `"radio"` | `"submit"`), `<textarea>`, `<select>`, `<option>`, `<dialog>`, `<label>`.
- Data/M5: `<table>`, `<thead>`, `<tbody>`, `<tr>`, `<th>`, `<td>`, `<menu>`, `<menuitem>`.
- Attributes: `id`, `class`, `style` (disallowed in static HTML; mutable via JS `el.style.*`), `lang`, `charset`, `content`, `http-equiv`, `rel`, `sizes`, `media`, `crossorigin`, `integrity`, `type`, `name`, `value`, `placeholder`, `disabled`, `checked`, `selected`, `for`, `open`, `dir`, `role`, `aria-label`, `title`, `tabindex`, `autocomplete`, `autofocus`, `href`, `src`, `alt`, `width`, `height`, `viewBox`, `x`, `y`, `rx`, `cx`, `cy`, `r`, `x1`, `y1`, `x2`, `y2`, `d`, `fill`, `stroke`, `stroke-width`, `data-*`.
- Entities: `&lt;`, `&gt;`, `&amp;`, `&quot;`, `&#39;`.

## CSS Subset
### Selectors
- Universal: `*`
- Type: `div`, `p`, `span`, etc.
- Class: `.name`
- ID: `#name`
- Descendant: `A B`, Child: `A > B`
- Pseudo-classes: `:hover`, `:focus`, `:active`, `:disabled`, `:nth-child(even|odd|N)`
- Attribute selectors: `[attr]`, `[attr="val"]`
- Grouping: `A, B`

### Cascade & Specificity
- Specificity `(id, class+pseudo, type)`, source order tiebreak.
- Inherited properties: `color`, `font-size`, `font-weight`, `line-height`, `text-align`, `direction`, `visibility`.

### Units & Values
- Lengths: `px` (integer or decimal parsed to 1/64 px fixed-point), `em`, `rem`, `vw`, `vh`, `%` (where specified), `0`.
- Colors: `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r,g,b)`, `rgba(r,g,b,a)`, named (`black`, `white`, `red`, `green`, `blue`, `gray`, `transparent`).
- Keywords: `auto`, `none`, `inherit`.

### Properties
- Box model: `display` (`block`, `inline`, `inline-block`, `flex`, `grid`, `none`, `table`, `table-row`, `table-cell`), `width`, `height`, `min-width`, `max-width`, `min-height`, `max-height`, `margin` (`-top/right/bottom/left`), `padding` (`-top/right/bottom/left`), `border` / `border-top` / `border-right` / `border-bottom` / `border-left` (`-width`, `-top/right/bottom/left-width`, `-color`, `-style`: `solid` | `none`), `box-sizing` (`border-box` | `content-box`).
- Flex: `flex` (`none` | `auto` | `<grow> [<shrink> [<basis>]]`), `flex-direction` (`row` | `column`), `flex-wrap` (`nowrap` | `wrap`), `justify-content` (`flex-start` | `center` | `flex-end` | `space-between`), `align-items` (`stretch` | `flex-start` | `center` | `flex-end`), `flex-grow`, `flex-shrink`, `flex-basis`, `gap`.
- Grid (v0.4): `display: grid`, `grid-template-columns` (`<px>`, `<n>fr`, `repeat(N, <track>)`), `gap`.
- Positioning & Overflow: `position` (`static` | `relative` | `absolute` | `fixed`), `top`, `right`, `bottom`, `left`, `z-index`, `overflow` (`visible` | `hidden` | `scroll`), `visibility` (`visible` | `hidden`).
- Visual: `background` / `background-color`, `color`, `opacity` (0..1 -> 0..255), `border-radius` (single px), `box-shadow` (`none` | `<x> <y> [<blur> [<spread>]] <color>`), `transform` (`none` | `translate(x, y)` | `translateX(x)` | `translateY(y)`), `transition` (`none` | `<prop> <duration>`), `cursor` (`auto` | `default` | `pointer` | `text` | `not-allowed` | `grab` | `move`), CSS custom properties (`--name`, `var(--name[, fallback])`).
- Typography & Bidi: `font-family` (stored; bundled/system font fallback), `font-size`, `font-weight` (`normal` | `bold` | `400` | `700`), `line-height`, `text-align` (`left` | `center` | `right`), `text-decoration` (`none` | `underline` | `line-through`), `direction` (`ltr` | `rtl`).
- At-rules: `@media` (`screen`, `all`, `print`, `(min-width: <len>)`, `(max-width: <len>)`).

## JavaScript Host API (M3)
- `document.getElementById(id)`, `document.querySelector(sel)`, `document.createElement(tag)`
- `el.textContent`, `el.innerHTML` (strictly validated; throws `Error` on unsupported HTML/inline `style`), `el.value`, `el.checked`, `el.disabled`, `el.id`, `el.className`, `el.nodeType`, `el.data`, `el.childNodes`, `el.firstChild`, `el.nextSibling`, `el.parentNode`, `el.attributes`, `el.contains(other)`, `el.classList` (`add`, `remove`, `toggle`, `contains`), `el.getAttribute(k)`, `el.setAttribute(k, v)`, `el.removeAttribute(k)`, `el.appendChild(c)`, `el.insertBefore(c, r)`, `el.removeChild(c)`, `el.remove()`, `el.addEventListener(type, fn)`, `el.removeEventListener(type, fn)`
- `document.createElementNS(ns, tag)`, `document.createTextNode(text)`, `document.createComment(text)`, `document.createDocumentFragment()`, `document.head`, `document.body`, `el.tagName`, `Node`/`Element`/`HTMLElement`/`SVGElement`, `navigator`
- Frameworks: Preact (`preact`, `preact/hooks`), React-compatible (`preact/compat` via `importmap`), Vue 3 (`vue.esm-browser.prod.js`), and Svelte 4 (`svelte/internal`)
- `window` global alias, `window.addEventListener`/`removeEventListener`, `window.location` (`href`, `hash`, `pathname`, `search`) with `hashchange` event, `window.history` (`pushState`, `replaceState`)
- Web APIs: `localStorage`, `sessionStorage`, `indexedDB` (persistent object stores gated by `storage` permission), `WebSocket(url)` (real RFC-6455 `ws://` gated by `network` + `allowed_hosts`), `URL`, `URLSearchParams`, `TextEncoder`, `TextDecoder`, `atob`, `btoa`, `Blob`, `FileReader`, `ReadableStream`, `Worker(url)` (real OS-thread QuickJS worker confined to app directory)
- ES modules: `<script type="module">` (inline or `src`), `<script type="importmap">`, relative disk imports, extensionless `.js`/`.jsx`/`.mjs` resolution, zero-Node `.jsx` transpilation (`h` / `React.createElement` + fragments + spreads), and module-graph-only + local `<link rel="stylesheet">` bundling in `banelit build`/`package`
- Frameworks: Preact (`preact`, `preact/hooks`) and React-compatible apps via `preact/compat` (`importmap` mapping `react` / `react-dom`)
- `fetch(url)` (async `Promise`-based, non-blocking, host-allowlisted with per-redirect checks)
- `setTimeout`, `setInterval`, `clearTimeout`, `clearInterval`, `queueMicrotask`, `requestAnimationFrame`, `cancelAnimationFrame`
- `storage.getItem(k)`, `storage.setItem(k, v)`, `storage.removeItem(k)` (atomic local storage)
- `console.log(...)`
- `net.fetch(url)` (v0.4, permissioned host allowlist with per-redirect checks, replayable via `Host`)
- `dialog.openFile(title)`, `dialog.saveFile(title, defaultName)` (v0.4+, macOS/Linux/Windows native OS dialogs; replayable via `Host`)
- `clipboard.readText()`, `clipboard.writeText(text)` (v0.4, permissioned, replayable via `Host`)
- `app.notify(title, body)` (permissioned OS desktop notification, replayable via `Host`)
- `app.openExternal(url)` (permissioned `http://`/`https://` host-allowlisted OS browser launch)
- `app.acquireSingleInstance(name)` (OS lockfile single-instance check)
- `app.registerShortcut(combo, fn)` (in-app keyboard shortcut listener, e.g. `"mod+k"` / `"ctrl+s"`)
- `app.setAutoStart(name, enabled)` (permissioned OS login item: LaunchAgent / `.desktop` autostart / HKCU Run)
- `app.getLaunchUrl()` (returns deep-link URL passed via launch args, if any)
- `window` `"filedrop"` event (`{ type: "filedrop", path }`, gated by `filesystem` permission)
- `banelit package`: macOS `.app` / `.dmg`, Linux `.tar.gz` / `.deb`, Windows `.zip` (with `icon.icns` / `icon.png` / `icon.ico`)
- Developer tools: `banelit dev` (hot reload across `.html`/`.css`/`.js`/`.jsx`/`.mjs`), `banelit inspect --json` (DOM, computed styles, layout, JS heap, frame profile, console logs), and sandboxed `BaneLitPlugin` API (`app.callPlugin(name, op, arg)` gated by `PermissionPolicy`)
- `app.setMenu(items)`, `app.setTray(title)`, `app.openWindow(title, html)` (unsupported; permission-gated and returns `"unsupported"`)
