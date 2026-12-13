# BaneLit Progress

## Current Milestone
Audit & Hardening complete

## Done
- **M0–M5**: Implemented and audited in [docs/audit.md](docs/audit.md).
- **Fixes committed**:
  - `94c8d3b`: Notes app 1,000-note virtualized list, search/filter, `removeAttribute` + `<dialog>` reopen, persisted theme.
  - `3206eeb`: Multiline `<textarea>` paint/clipping, `winit` IME wiring, `PermissionPolicy` storage enforcement, `BANELIT_BENCH_STARTUP` timer.
  - `b963308`: Skipped redundant `softbuffer` `present()` when idle (`0.00s` CPU delta over 5s).
  - `bdb11d0`: `<menu>`/`<menuitem>` layout test, `banelit dev` file-watch loop.

## Known Problems / Targets Not Met on macOS GUI
- Live GUI cold start (`172–230 ms`) and idle RSS (`57.8 MB`) exceed `< 100 ms` / `< 30 MB` targets on macOS due to AppKit/`winit`/`softbuffer` backing stores.
- `cargo-fuzz` is not installed locally (install with `cargo install cargo-fuzz` to run `fuzz/` with libFuzzer); 4-minute Rust mutation fuzzers (`fuzz_runner`) ran `90,810,214` HTML and `104,068,707` CSS iterations with 0 crashes.
- Cross-OS pixel identity (Linux/Windows) is unverified until `.github/workflows/ci.yml` runs.

## How to Run
- `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- `(cd tools && go test ./...)`
- `go run -C tools ./cmd/banelit bench`
- `cargo run -p banelit-cli -- run apps/notes/index.html`
