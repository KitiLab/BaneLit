# BaneLit Progress

## Current Milestone
v0.5.0 Global and accessible (complete)

## Done
- **v0.1.0 (M0–M5 + Refinement)**: Core HTML/CSS/JS runtime, virtualized notes app, DPI scaling, AccessKit + IME, 1x/2x golden PNGs across Linux/macOS/Windows CI.
- **v0.2.0 (Text and images)**: `Inter.ttf` + `rustybuzz` shaping, `--features cjk`, CJK line breaking, PNG/JPEG `<img>`, `<svg>` subset, CJK notes byte-identical across CI (`3.12 MB`, `282.60 ms`, `26.5 MB`, `0.00%` idle CPU).
- **v0.3.0 (Developer experience)**: `format_with_source`, `banelit check`, `inspect` matched rules, `test` by role/label, redacted crash replay, 4 apps, `docs/getting-started.md` (`3.14 MB`, `300.71 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v0.4.0 (Real apps)**: CSS Grid, permissioned/replayable Host APIs, per-OS packaging, Ed25519 signed updates with rollback (`3.22 MB`, `343.12 ms`, `25.0 MB`, `0.00%` idle CPU).
- **v0.5.0 (Global and accessible)**:
  - RTL & bidi: `dir` attribute, CSS `direction` (`ltr` | `rtl`), right-alignment, bidi run splitting/reordering + `rustybuzz` RTL shaping + `09_rtl_bidi` 1x/2x golden PNGs.
  - Complete IME: preedit underline rendering, atomic `ImeCommit` with selection replacement & DOM `"input"` event.
  - AccessKit: full semantic roles (`Image`, `List`, `ListItem`, `Navigation`, `Main`, `Region`, `Status`, `Paragraph`, etc.), `value` exposure, and `Focus`/`Click`/`SetValue` action handling.
  - 10-run `.app` benchmark vs v0.1.0: `3.22 MB` bundle, `301.05 ms` `[298.82..408.57]` repeat cold start (+5.6%), `25.0 MB` `[25.0..28.0]` footprint (parity), `0.00%` `[0.00..0.20]` idle CPU.

## Human Checks Pending
- See [docs/human-checks.md](docs/human-checks.md) for VoiceOver, Narrator/Orca, OS IME, live Linux/Windows GUI checks, code signing, and outside developer feedback.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `cargo test -p banelit-raster --features cjk`
- `(cd tools && go test ./...)`
- `cargo run -p banelit-cli -- check apps/`
