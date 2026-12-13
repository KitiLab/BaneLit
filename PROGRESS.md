# BaneLit Progress

## Current Milestone
v0.2.0 Text and images (complete)

## Done
- **v0.1.0 (M0–M5 + Refinement)**: Core HTML/CSS/JS runtime, virtualized notes app, DPI scaling, AccessKit + IME, 1x/2x golden PNGs across Linux/macOS/Windows CI.
- **v0.2.0 (Text and images)**:
  - Embedded proportional font (`Inter.ttf`) with `JetBrainsMono-Regular.ttf` fallback and optional `--features cjk` (`MPLUS1p-Regular.ttf`).
  - `rustybuzz` shaping + CJK/Unicode character-level line breaking (`banelit-layout`).
  - PNG (`png`) and JPEG (`zune-jpeg`) `<img>` decoding/blitting and integer-only SVG subset (`<svg>`, `<rect>`, `<circle>`, `<line>`, `<path>`).
  - CJK notes app (`apps/notes-cjk/index.html`) golden PNGs verified byte-identically across `ubuntu-latest`, `windows-latest`, and `macos-latest`.
- **v0.2.0 vs v0.1.0 (10-run `.app` benchmark)**:
  - Bundle size: `3.12 MB` (vs `1.72 MB` in v0.1.0; +1.40 MB from embedded `Inter.ttf` 856 KB, `rustybuzz`, and `zune-jpeg`, still well under 5 MB).
  - Repeat cold start: `282.60 ms` `[271.47..455.08]` (vs `285.16 ms` in v0.1.0).
  - Memory footprint: `26.5 MB` `[25.0..28.0]` (vs `25.0 MB` in v0.1.0; +6.0%, under 30 MB).
  - Idle CPU: `0.00%` `[0.00..0.60]`.

## Human Checks Pending
- See [docs/human-checks.md](docs/human-checks.md) for VoiceOver, Narrator/Orca, OS IME, live Linux/Windows GUI checks, and code signing.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `cargo test -p banelit-raster --features cjk`
- `(cd tools && go test ./...)`
- `cargo run -p banelit-cli -- run apps/notes/index.html`
