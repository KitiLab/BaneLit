# BaneLit Compatibility Policy (`1.0.x`)

## 1. Frozen Surface (`1.0.0-rc.1`)
The following interfaces are frozen for `1.0.x`:
- **HTML/CSS/JS Subset** ([docs/subset-spec.md](subset-spec.md)): all documented elements, attributes, CSS properties, units, selectors, and JS host APIs (`document`, `storage`, `net`, `dialog`, `clipboard`, `app`, `console`).
- **Determinism & Pixel Identity**: `render_html` / `render_html_scaled` outputs for the frozen subset must remain byte-identical across Linux, macOS, and Windows for the same font/scale inputs.
- **Host & Trace Replay**: `Host` trait methods and `UiEvent` trace format remain backward-compatible across `1.0.x`.

## 2. Versioning Rules
- **Patch (`1.0.z`)**: Bug fixes, performance improvements, and security hardening that preserve existing valid apps and golden pixel outputs (except where fixing an explicitly documented rendering bug).
- **Minor (`1.y.0`)**: Additive elements, CSS properties, or host APIs behind `PermissionPolicy`. Existing valid HTML/CSS/JS apps must continue to pass `banelit check` and render without breaking changes.
- **Major (`2.0.0`)**: Any breaking removal, stricter rejection of previously valid syntax, or intentional change to default rendering metrics.

## 3. Compatibility Gate
All 4 example apps (`apps/notes`, `apps/notes-cjk`, `apps/todo`, `apps/calculator`) and all golden PNG fixtures (`tests/golden/`) are permanent compatibility tests run on every commit in CI.
