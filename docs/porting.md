# Porting Log: 3 Real Open-Source Desktop-Style Apps

Tested unmodified against `./target/release/banelit check` and static/source inspection.

## Apps Selected

1. **TodoMVC (Preact)** — `tastejs/todomvc` (`examples/preact/dist/index.html`, MIT License)
   - First `banelit check` failure: `unsupported attribute 'lang' on <html>` (`index.html:2:7`).
2. **React Calculator** — `ahfarmer/calculator` (`public/index.html` + `src/`, MIT License)
   - First `banelit check` failure: `unsupported attribute 'lang' on <html>` (`public/index.html:2:7`).
3. **Markdown Editor** — `jbt/markdown-editor` (`index.html` + `index.css` + `index.js`, ISC License)
   - First `banelit check` failure: `unsupported HTML element '<meta>'` (`index.html:4:5`).

---

## Blockers Ranked by App Count

### Tier 1 — Affects 3 of 3 Apps
1. **HTML metadata & external stylesheets (`<meta>`, `<link rel="stylesheet">`, `lang` attribute on `<html>`)**
   - `banelit check` rejects `<html lang="en">`, `<meta charset="...">`, and `<link>` tags instead of ignoring metadata or loading local stylesheets.
2. **CSS `font-family` and font stacks**
   - Used in `todomvc/examples/preact/dist/app.css`, `calculator/src/component/*.css`, and `markdown-editor/index.css`. Currently errors with `unsupported CSS property 'font-family'`.
3. **CSS `@media` queries**
   - Used in all 3 apps (responsive layout, print/high-DPI rules).
4. **Relative CSS length units (`em`, `rem`)**
   - Used in all 3 apps alongside `px` and `%`.

### Tier 2 — Affects 2 of 3 Apps
5. **CSS `cursor` property (`cursor: pointer`, etc.)** — `todomvc`, `markdown-editor`.
6. **DOM inline style object (`el.style.*`)** — `todomvc`, `markdown-editor` (and required by React/Preact style props).
7. **Browser `window` & `location` (`window.location.hash`, `hashchange`, `window.addEventListener`)** — `todomvc` (routing), `markdown-editor` (URL hash/state).

### Tier 3 — Affects 1 of 3 Apps
8. **CSS `flex` shorthand (`flex: 1 0 auto`)** — `calculator` (currently only `flex-grow`/`flex-shrink`/`flex-basis` are separate).
9. **`localStorage` alias** — `markdown-editor` (BaneLit exposes `storage.*`, not `window.localStorage`).
10. **Non-JSX / Node-bundled CRA / Webpack entrypoints (`<noscript>`, `%PUBLIC_URL%`, CommonJS/CJS bundles without importmaps)** — `calculator` (unbuilt CRA `src/` uses bare `"react"` without an `importmap`), `markdown-editor` (uses pre-bundled CodeMirror/marked globals + `<i>` icon tags).
11. **`<form>` submit synthesis on `<button type="submit">`** — surfaced during `apps/react-app` integration (`<button type="submit">` click does not dispatch `form` `submit`).

---

## Reordered Priority Based on Ranking

1. **UI & CSS (Immediate Next Batch):**
   - Accept/ignore `<meta>`, `html[lang]`, `<noscript>`, and load local `<link rel="stylesheet" href="...">`.
   - CSS `font-family` (mapped to bundled/system font fallback), `cursor`, `flex` shorthand, `em`/`rem` units, and `@media` queries.
   - `el.style.*` inline style mutation + `<form>` submit synthesis on `<button type="submit">`.
2. **Web APIs:**
   - `window` global alias, `window.location` / `hashchange`, `localStorage` alias over `storage.*`, `URL` / `URLSearchParams`, `Blob` / `FileReader`, WebSocket, Workers, streams.
3. **Frameworks:**
   - Bare package import ergonomics / automatic `importmap` resolution for React, Vue, and Svelte apps.
