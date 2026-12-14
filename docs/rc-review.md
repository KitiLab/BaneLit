# BaneLit `v1.0.0-rc.1` Skeptical Audit (`c1d399d`)

Independent code and live-execution audit of `v1.0.0-rc.1` (`c1d399d`) on macOS (`arm64`). No source files were modified.

---

## 1. Critical: Updater Accepts Arbitrary Public Keys, Allows Downgrades & Path Traversal, and Breaks on Real Executables

- **Where:** `crates/banelit-cli/src/main.rs:540-609` (`cmd_update`), `crates/banelit-cli/src/updater.rs:12-74` (`verify_signed_payload`, `apply_update_with_rollback`).
- **Findings:**
  1. **No pinned release public key:** `banelit update` takes `--pubkey <hex32>` from the caller (`main.rs:550-583`). Any caller-supplied keypair and matching signature passes verification.
  2. **No downgrade protection:** `build_signed_message` (`updater.rs:12-18`) signs `version || 0x00 || payload`, but neither `verify_signed_payload` nor `cmd_update` parses or compares `version` against the current version (`0.1.0`).
  3. **No path traversal protection:** `target_bin` (`--target`) is passed directly to `fs::copy`, `fs::write`, and `fs::rename` (`updater.rs:45-59`) with no canonicalization or directory confinement.
  4. **Missing executable permission (`+x`) breaks real updates:** `fs::write(&tmp, payload)` (`updater.rs:58`) writes `.update.tmp` with default non-executable mode (`0644`), then `fs::rename(&tmp, target_bin)` overwrites `target_bin`. The health check `Command::new(bin).arg("--version")` (`main.rs:593`) then fails with permission denied and rolls back.
  5. **No network/manifest/auto-update:** `banelit update` is a local file-swapper only.
- **Test-key check (PASS):** The ephemeral test keypair (`[7u8; 32]` in `updater.rs:81-86`, pubkey `ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c`) is gated by `#[cfg(test)]` and was confirmed absent from `target/release/banelit`.
- **Live attack results (`./target/release/banelit update`):**
  - **Wrong key:** `exit 1` — `UPDATE REJECTED: signature verification failed: signature error` (target untouched).
  - **Tampered payload:** `exit 1` — `UPDATE REJECTED: signature verification failed: signature error` (target untouched).
  - **Downgrade (`--version 0.0.1` signed by `pk1`):** Signature verification **passed**; rolled back only because `fs::write` stripped `+x` (`ROLLED BACK .../app_bin (health check failed)`).
  - **Path traversal (`--target .../sub/../escaped_file`):** Signature verification **passed** and staged/swapped at traversed path; rolled back only because `fs::write` stripped `+x` (`ROLLED BACK .../sub/../escaped_file (health check failed)`).

---

## 2. Critical: `PermissionPolicy::is_host_allowed` Bypassed via URL Userinfo (`host:port@attacker`) and `curl -L` Redirects

- **Where:** `crates/banelit-core/src/permissions.rs:36-56`, `crates/banelit-core/src/host.rs:109-119`.
- **Findings:**
  1. **Userinfo + port parser confusion:** `is_host_allowed` extracts `authority = rest.split('/').next()` and `host = authority.split(':').next()` (`permissions.rs:46-47`). For `http://api.example.com:80@127.0.0.1:18999/secret`, `authority` is `api.example.com:80@127.0.0.1:18999` and `host` evaluates to `api.example.com`, while `curl` connects to `127.0.0.1:18999`.
  2. **Empty allowlist permits all hosts:** When `network = true` and `allowed_hosts` is empty (`permissions.rs:51`), any `http://` or `https://` target (including loopback/metadata IPs) is allowed.
  3. **Unchecked redirects:** `NativeHost::http_get` runs `curl -fsSL --max-time 10` (`host.rs:110-111`), following HTTP redirects (`-L`) without re-validating redirect targets against `is_host_allowed`.
- **Live exploit result (with `network = true`, `allowed_hosts = ["api.example.com"]`):**
  - `is_host_allowed("http://api.example.com:80@127.0.0.1:18999/secret")` -> `true`
  - `net.fetch("http://api.example.com:80@127.0.0.1:18999/secret")` -> `{"ok":true,"text":"LIVE_HTTP_OK:/secret"}` (hit local HTTP server on `127.0.0.1:18999`).

---

## 3. High: Unchecked JS Host APIs, Default-Allowed Clipboard, and `BaneLitApp::permissions` Desync

- **Where:** `crates/banelit-script/src/lib.rs:416-437`, `crates/banelit-core/src/permissions.rs:26-34`, `crates/banelit-shell/src/app.rs:37,79,111`.
- **Findings:**
  1. **`app.setMenu`, `app.setTray`, `app.openWindow` have no permission checks:** `__bl_app_set_menu`, `__bl_app_set_tray`, and `__bl_app_open_window` (`banelit-script/src/lib.rs:416-437`) invoke `st.host.*` without calling `st.permissions.check(...)`.
  2. **Clipboard enabled by default:** `PermissionPolicy::standard_app()` sets `clipboard: true` (`permissions.rs:29`), allowing any script to silently read/overwrite the system clipboard on startup without user gesture.
  3. **`BaneLitApp::permissions` is disconnected from `ScriptState::permissions`:** `BaneLitApp` stores `pub permissions: PermissionPolicy` (`app.rs:37,111`) independently of `self.state.permissions` (`app.rs:79`). Mutating `app.permissions` does not affect JS enforcement.
- **Live probe results (`PermissionPolicy::standard_app()`):**
  - `__bl_net_fetch("https://example.com/")` -> `"ERR:permission denied for https://example.com/"` (blocked).
  - `__bl_dialog_open("Open")` -> `null` (blocked).
  - `app.openWindow("Popup", "<html></html>")` -> `1` (allowed without permission check).
  - `clipboard.writeText("pwned-by-standard-app")` + `clipboard.readText()` -> `"pwned-by-standard-app"` (allowed by default).
  - Setting `app.permissions.clipboard = false` left `app.state.permissions.clipboard == true`.

---

## 4. High: OS & Network Integration Audit (`fetch`, `file dialogs`, `clipboard`, `menu`, `tray`, `multiple windows`, `updates`)

| Feature | Status | Implementation (`file:line`) | Live Run Evidence |
|---|---|---|---|
| **fetch** (`net.fetch`) | **Real** | `crates/banelit-core/src/host.rs:109-119` (`Command::new("curl").args(["-fsSL", "--max-time", "10", url])`) | `NativeHost::http_get("http://127.0.0.1:18999/hello")` returned `Ok("LIVE_HTTP_OK:/hello")`. |
| **file dialogs** (`dialog.openFile` / `saveFile`) | **Real** (macOS/Linux), **Missing** (Windows) | `crates/banelit-core/src/host.rs:121-195` (`osascript` on macOS, `zenity` on Linux, `None` stub on Windows) | `osascript -e 'POSIX path of (choose file ...)'` launched real macOS picker (timed out waiting for UI input at 1.5s). |
| **clipboard** (`clipboard.readText` / `writeText` & editor) | **Real** (`NativeHost` all OSes; `editor.rs` macOS-only) | `crates/banelit-core/src/host.rs:197-244` (`pbpaste`/`pbcopy`, `xclip`, `powershell`/`clip`); `crates/banelit-shell/src/editor.rs:191-216` (`pbcopy`/`pbpaste` on macOS, in-memory fallback elsewhere) | `NativeHost::clipboard_write("banelit-audit-clip-12345")` -> `clipboard_read()` returned `"banelit-audit-clip-12345"`. |
| **menu** (`app.setMenu`) | **Mock** | `crates/banelit-core/src/host.rs:246-248` (`self.menu_items = items.to_vec()`) | Stored in `Vec<String>` only; no `NSMenu`/OS menu created. |
| **tray** (`app.setTray`) | **Mock** | `crates/banelit-core/src/host.rs:250-252` (`self.tray_title = Some(...)`) | Stored in `Option<String>` only; no `NSStatusItem`/tray icon created. |
| **multiple windows** (`app.openWindow`) | **Mock** | `crates/banelit-core/src/host.rs:254-260` (`self.pending_windows.push(...)`); `crates/banelit-shell/src/window.rs:20,75-110` (single `window: Option<Rc<Window>>`) | Returned window id `1` and pushed to `pending_windows`; `ShellRunner` never reads `pending_windows` or spawns a second OS window. |
| **updates** (`banelit update`) | **Partial / Broken** | `crates/banelit-cli/src/updater.rs:35-74`, `crates/banelit-cli/src/main.rs:540-609` | Local file-swapper only (no HTTP fetch); fails `+x` health check on real binaries (see §1). |

---

## 5. Medium: `cjk` Feature Size, Memory, and Start-up

Measured on `target/release/banelit` built with `cargo build --release -p banelit-cli --features cjk`:

- **Binary size:**
  - Default (`banelit-cli`): `3,366,928` bytes (`3.21 MiB`)
  - With `--features cjk`: `5,128,216` bytes (`4.89 MiB`)
  - Delta: `+1,761,288` bytes (`+1.68 MiB`, `+52.3%`), matching embedded `assets/fonts/MPLUS1p-Regular.ttf` (`1,758,688` bytes).
- **Memory & Start-up (5 runs each via `BANELIT_BENCH_STARTUP=1 ./target/release/banelit run ...` + `footprint`):**
  - `apps/notes-cjk/index.html`: startup `[223.42, 321.44, 275.04, 267.82, 415.59]` ms (repeat median `298.24` ms); footprint median `30.0` MB (range `[27.0, 31.0]` MB; single-run peak `phys_footprint_peak: 34 MB`).
  - `apps/notes/index.html` (CJK binary): startup `[298.42, 264.28, 353.75, 636.36, 465.4]` ms (repeat median `409.58` ms); footprint median `30.0` MB (range `[25.0, 31.0]` MB).

---

## 6. Info: 10-Run Benchmark Re-run on `c1d399d`

Executed `python3 bench/run_bench.py 10` on `v1.0.0-rc.1` (`c1d399d`):

| Runtime | `.app` Bundle | First Start | Repeat Start Median `[min..max]` | Footprint Median `[min..max]` | Idle CPU Median `[min..max]` |
|---|---:|---:|---:|---:|---:|
| **BaneLit** | `3.22 MB` | `1115.90 ms` | `857.54 ms [382.76..1131.82]` | `27.5 MB [25.0..29.0]` | `0.00% [0.00..7.60]` |
| **Tauri v2** | `4.01 MB` | `1636.18 ms` | `2737.70 ms [1688.03..299252.40]` | `61.5 MB [56.1..643.0]` | `0.60% [0.00..22.80]` |
| **Electron** | `248.74 MB` | `1752.61 ms` | `2049.31 ms [1415.11..3083.57]` | `96.0 MB [95.0..98.0]` | `0.10% [0.00..0.40]` |

*Note: Tauri v2 experienced severe WebKit outliers on Run 6 (`67,139.70 ms`) and Run 7 (`299,252.40 ms`, `643.0 MB` footprint).*
