# BaneLit Progress

## Current Milestone
v0.4.0 Real apps (complete)

## Done
- **v0.1.0 (M0–M5 + Refinement)**: Core HTML/CSS/JS runtime, virtualized notes app, DPI scaling, AccessKit + IME, 1x/2x golden PNGs across Linux/macOS/Windows CI.
- **v0.2.0 (Text and images)**: `Inter.ttf` + `rustybuzz` shaping, `--features cjk`, CJK line breaking, PNG/JPEG `<img>`, `<svg>` subset, CJK notes byte-identical across CI (`3.12 MB`, `282.60 ms`, `26.5 MB`, `0.00%` idle CPU).
- **v0.3.0 (Developer experience)**: `format_with_source`, `banelit check`, `inspect` matched rules, `test` by role/label, redacted crash replay, 4 apps, `docs/getting-started.md` (`3.14 MB`, `300.71 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v0.4.0 (Real apps)**:
  - CSS Grid: `display: grid`, `grid-template-columns` (`px`, `fr`, `repeat(...)`), `gap` + `08_grid` 1x/2x golden PNGs.
  - Permissioned & replayable `Host` APIs (`NativeHost`, `RecordingHost`, `ReplayHost`) + JS bindings: `net.fetch` (host allowlist), `dialog.openFile`/`saveFile`, `clipboard.readText`/`writeText`, `app.setMenu`/`setTray`/`openWindow`.
  - Per-OS packaging (`tools/cmd/banelit package` -> `.app`, `.tar.gz`, `.zip`).
  - Ed25519 signed updates with atomic swap and health-check rollback (`crates/banelit-cli/src/updater.rs`).
  - 10-run `.app` benchmark vs v0.1.0: `3.22 MB` bundle (under 5 MB), `25.0 MB` `[25.0..29.0]` footprint (parity), `343.12 ms` `[281.08..447.43]` repeat cold start (runs 8–9 `289.98 ms` / `281.08 ms`; early runs had post-build thermal/background load), `0.00%` `[0.00..1.60]` idle CPU.

## Human Checks Pending
- See [docs/human-checks.md](docs/human-checks.md) for VoiceOver, Narrator/Orca, OS IME, live Linux/Windows GUI checks, code signing, and outside developer feedback.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `cargo test -p banelit-raster --features cjk`
- `(cd tools && go test ./...)`
- `cargo run -p banelit-cli -- check apps/`
