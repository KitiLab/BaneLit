# BaneLit Rendering Contract

## Determinism & Cross-OS Identity
- All layout math uses 26.6 fixed-point (`i32`, 1/64 px) or `i64` intermediates. No `f32`/`f64` anywhere that affects geometry, glyph advance, or pixel output. No fast-math.
- All rasterization is integer-only Rust on an sRGB `u8` RGBA8888 buffer (`[R, G, B, A]` premultiplied or straight sRGB, documented per pass; output PNG is straight sRGB RGBA8).
- Embedded fonts only (openly licensed, license file in `assets/fonts/`). No system font fallback.

## Color & Blending
- Colors are 8-bit per channel sRGB (`u8`).
- Alpha blending uses integer `u16` arithmetic: `out = (src * a + dst * (255 - a) + 127) / 255`.
- Antialiasing: 8-bit grayscale coverage (`0..255`) for rounded corners and glyph rasterization.

## Text & Glyphs
- Own integer glyph rasterizer: converts font outline quadratic/cubic curves (via `ttf-parser`) using integer/fixed-point scanline or supersampled coverage (e.g. 4x4 or 8x8 subpixel grid) to 8-bit grayscale coverage.
- Integer pixel snapping for glyph origins; subpixel positioning only if explicitly integer-deterministic.
- Reserved interfaces for Unicode bidi/RTL, IME composition underline, and DPI scaling (`scale_factor` in fixed-point).

## Host Interface & Replay
- Every external input (wall clock, monotonic time, PRNG seed, filesystem, network, window events) passes through a single `Host` trait.
- Recording captures every `Host` return value / event in order; replay feeds the recorded stream deterministically.
