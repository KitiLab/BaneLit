# Contributing to BaneLit

Thank you for your interest in BaneLit!

## Architecture Rules
- **Fixed-point layout**: All layout geometry uses `Fx` (26.6 fixed-point). Never use `f32`/`f64` where it affects pixel output.
- **Integer-only Rust rasterizer**: No C rasterizer, no GPU path.
- **Strict subset**: Unsupported HTML/CSS must fail with a structured `Diagnostic` (`file`, `line`, `col`, `reason`, `suggested_fix`), never panic.
- **One Host trait**: All external inputs (time, randomness, files, events) go through `Host` so sessions can be recorded and replayed.
- **Spec first**: Document new HTML/CSS/JS surface in `docs/subset-spec.md` before implementing.

## Development Workflow

```sh
cargo fmt --check
cargo clippy -- -D warnings
cargo test
(cd tools && go test ./...)
```

## Pull Requests
- Add tests for new layout rules, rasterizer behavior, or shell interactions.
- Do not weaken or skip existing tests.
- Keep commits focused and descriptive.
- Unless you explicitly state otherwise, contributions are dual-licensed under **MIT OR Apache-2.0**.
