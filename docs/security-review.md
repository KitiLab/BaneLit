# Security Review (`1.0.0-rc.2`)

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
- QuickJS runs with no ambient OS/filesystem/network access; every external capability is routed through `Box<dyn Host>` and gated by `ScriptState::permissions` (`PermissionPolicy::standard_app()` denies all permissions by default):
  - `Permission::Storage`: gates `storage.getItem/setItem/removeItem` (default `false`).
  - `Permission::Clipboard`: gates `clipboard.readText/writeText` (default `false`).
  - `Permission::Filesystem`: gates `dialog.openFile/saveFile` (default `false`; macOS/Linux only, returns `"unsupported"` on Windows).
  - `Permission::Network` + `allowed_hosts`: `PermissionPolicy::is_host_allowed` parses URLs via `url::Url`, rejects userinfo/control chars/non-HTTP(S) schemes, denies when `allowed_hosts` is empty, and checks every HTTP redirect hop (default `false`).
  - `Permission::Menu`, `Permission::Tray`, `Permission::Windows`: gate `app.setMenu/setTray/openWindow` (default `false`; `NativeHost` returns `"unsupported"`).
- **Residual limit**: `NativeHost::http_get_checked` shells out to `curl` with `--max-time 10 --proto =http,https --`; future versions may replace with an in-process Rust TLS client.

## 3. Crash Trace Redaction (`banelit-shell`)
- `BANELIT_CRASH_TRACE` records `UiEvent`s through `redact_event` / `save_events_redacted`, replacing `KeyChar`, `ImePreedit`, and `ImeCommit` payloads with `*` before writing to disk on panic.

## 4. Signed Updater (`banelit-cli/src/updater.rs`)
- Release public key is pinned at build time via `BANELIT_UPDATE_PUBKEY` (updater is disabled if unset; no `--pubkey` CLI override).
- Verifies Ed25519 signature (`ed25519-dalek`) over `(version || 0x00 || target_name || 0x00 || payload)` **before** touching the target binary on disk.
- Rejects downgrades/same-version updates (`SemVer`) and path traversal (`..`, symlinks, targets outside the executable directory).
- Stages payload to a sibling temp file, preserves `+x` executable permissions on Unix, backs up existing binary to `.bak`, atomically renames, runs `--version` health check, and automatically rolls back to `.bak` on failure.
- No production signing keys are committed; tests use ephemeral in-memory keys (`#[cfg(test)]`).

## 5. Batches 5–16 Host & Runtime Surface
- `Worker(url)`: resolves scripts strictly within `base_dir` (`canonicalize` + `starts_with`) or registered in-memory modules; blocks `../` traversal.
- `WebSocket(url)`: rejects non-`ws://` schemes and userinfo (`user:pass@`), enforces `Permission::Network` + `allowed_hosts`.
- `app.notify` (`Permission::Notifications`), `app.openExternal` (`PermissionPolicy::is_host_allowed`), `app.setAutoStart` (`Permission::Filesystem`), `window` `"filedrop"` (`Permission::Filesystem`), and `BaneLitPlugin` (`PluginRegistry` enforces `required_permissions()` before `invoke`) all deny by default.
- `<link rel="stylesheet">` (shell & Go bundler) and ES module bundling confine paths to `appDir` and reject symlinks escaping the app directory.
