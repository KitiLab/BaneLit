# BaneLit Progress

## Current Milestone
v0.3.0 Developer experience (complete, pending CI & benchmark)

## Done
- **v0.1.0 (M0–M5 + Refinement)**: Core HTML/CSS/JS runtime, virtualized notes app, DPI scaling, AccessKit + IME, 1x/2x golden PNGs across Linux/macOS/Windows CI.
- **v0.2.0 (Text and images)**: `Inter.ttf` + `rustybuzz` shaping, `--features cjk`, CJK line breaking, PNG/JPEG `<img>`, `<svg>` subset, CJK notes byte-identical across CI (`3.12 MB`, `282.60 ms`, `26.5 MB`, `0.00%` idle CPU).
- **v0.3.0 (Developer experience)**:
  - `Diagnostic::format_with_source` with line/col caret & fix hint.
  - `banelit check <file|dir>` + open-source app report in [docs/check-report.md](docs/check-report.md).
  - `banelit inspect <file.html>` showing matched CSS rules & specificity, layout boxes, and accessibility tree.
  - `banelit test <file.html>` headless UI testing by role and label (`click_by_role_and_label`, `type_by_role_and_label`, `find_by_role_and_label`).
  - Redacted crash trace recording (`BANELIT_CRASH_TRACE`, `save_events_redacted`) and `banelit replay <file.html> <trace>`.
  - 4 example apps (`notes`, `notes-cjk`, `todo`, `calculator`) + [docs/getting-started.md](docs/getting-started.md).

## Human Checks Pending
- See [docs/human-checks.md](docs/human-checks.md) for VoiceOver, Narrator/Orca, OS IME, live Linux/Windows GUI checks, code signing, and outside developer feedback.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `cargo test -p banelit-raster --features cjk`
- `(cd tools && go test ./...)`
- `cargo run -p banelit-cli -- check apps/`
