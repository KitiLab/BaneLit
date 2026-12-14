# Security Review (`1.0.0-rc.1`)

## 1. Parsers (`banelit-core`)
- **HTML parser (`html.rs`)**:
  - Strict allowlist (`ALLOWED_TAGS`, `ALLOWED_ATTRS`, `data-*`); inline `style="..."` is rejected.
  - Added `MAX_HTML_DEPTH = 128` guard (`rejects_excessive_nesting_depth` test) to prevent stack overflow on deeply nested inputs during cascade, layout, and paint.
  - Fuzzed via `fuzz_html` (`cargo-fuzz` in CI + 90M+ local iterations).
- **CSS parser (`css.rs`)**:
  - Strict property and value allowlist; unsupported properties fail closed with `Diagnostic`.
  - Fuzzed via `fuzz_css` (`cargo-fuzz` in CI + 104M+ local iterations).
- **Image & SVG (`banelit-raster`)**:
  - PNG (`png`) and JPEG (`zune-jpeg`) decoded in pure Rust; SVG subset supports only static geometry (`rect`, `circle`, `line`, `path`) with no external `<image>`/`<use>`/`<script>` references.

## 2. Script Bridge & Permissions (`banelit-script`, `banelit-core`)
- QuickJS runs with no ambient OS/filesystem/network access; every external capability is routed through `Box<dyn Host>` and gated by `PermissionPolicy`:
  - `Permission::Storage`: gates `storage.getItem/setItem/removeItem`.
  - `Permission::Clipboard`: gates `clipboard.readText/writeText`.
  - `Permission::Filesystem`: gates `dialog.openFile/saveFile` (default `false` in `standard_app()`).
  - `Permission::Network` + `allowed_hosts`: `PermissionPolicy::is_host_allowed` rejects non-`http://`/`https://` schemes (`file://`, `javascript:`) and enforces exact host allowlisting (default `false` in `standard_app()`).
- **Residual limit**: `NativeHost::http_get` shells out to `curl` with `--max-time 10`; future versions may replace with an in-process Rust TLS client.

## 3. Crash Trace Redaction (`banelit-shell`)
- `BANELIT_CRASH_TRACE` records `UiEvent`s through `redact_event` / `save_events_redacted`, replacing `KeyChar`, `ImePreedit`, and `ImeCommit` payloads with `*` before writing to disk on panic.

## 4. Signed Updater (`banelit-cli/src/updater.rs`)
- Verifies Ed25519 signature (`ed25519-dalek`) over `(version || 0x00 || payload)` **before** touching the target binary on disk.
- Stages payload to a sibling temp file, backs up existing binary to `.bak`, atomically renames, runs `--version` health check, and automatically rolls back to `.bak` on failure.
- No production signing keys are committed; tests use ephemeral in-memory keys.
