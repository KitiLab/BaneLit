# BaneLit vs Tauri v2 vs Electron Benchmark Report

- **Date**: 2026-12-15 (`bench/results/2026-12-15.csv`)
- **Preflight**: AC power (`AC attached`), `uptime` load average `< 1.0` (`0.98`), thermal state normal (`CPU_Scheduler_Limit=100`, `CPU_Speed_Limit=100`), `85.0 GB` free disk, no other user GUI apps running (`Finder`, `ghostty`).
- **Machine**: `Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz`, `x86_64`, macOS `26.7.3` (`25G342`), `1280x720` `.app` bundles.
- **Versions**: BaneLit `v0.9.0-beta.2` (installed via public `install.sh` one-liner), Tauri `2.13.1` (`WKWebView`), Electron `35.7.5` (`Chromium`).

## Notes App (10 runs, alternating order, 30s idle window)

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **Repeat Launch (Runs 2–10 median)** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **Memory Footprint (All Processes)** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **Idle CPU (30s window)** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

Charts (lowest on left, "lower is better", showing losses too):
- `bench/charts/size.svg`
- `bench/charts/cold_start.svg`
- `bench/charts/footprint.svg`
- `bench/charts/idle_cpu.svg`

## Snippet Vault (10 runs, alternating order, 30s idle window)

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **Repeat Launch (Runs 2–10 median)** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **Memory Footprint (All Processes)** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **Idle CPU (30s window)** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

Charts (lowest on left, "lower is better", showing losses too):
- `bench/charts/snippet_size.svg`
- `bench/charts/snippet_cold_start.svg`
- `bench/charts/snippet_footprint.svg`
- `bench/charts/snippet_idle_cpu.svg`

## 10,000-Row Virtualized Scroll (BaneLit)
```
bench-rows (10000 total rows): dom_nodes=65 laid_out_boxes=31 painted_rows=30
first_load: total=13.82ms (parse=0.19ms cascade=0.04ms layout=8.31ms dl=0.02ms raster=5.21ms)
scroll_p50: total=10.94ms (dom_update=0.01ms restyle=0.50ms layout=7.06ms dl=0.01ms raster=3.36ms)
scroll_p99: total=11.74ms (dom_update=0.02ms restyle=0.88ms layout=7.20ms dl=0.01ms raster=3.63ms) [target < 16.7 ms]
```
Tauri v2 and Electron have no headless CLI scroll harness in this repo; only BaneLit (`banelit bench-rows 10000`) is measured here.

## Feature Parity & Differences
- **Notes App**: 1,000 seeded notes, virtualized 21-row list, search filter, title/body editor, New/Save/Delete (`<dialog>`), Settings theme toggle, persistent storage.
- **Snippet Vault**: 500 seeded code snippets (`rust`, `typescript`, `sql`, `bash`, `python`), search + language `<select>` filter, virtualized 18-row list, title/language/tags/code editor, live `<pre>` code preview, New/Save/Copy/Delete (`<dialog>`), persistent storage.
- **Framework differences**: BaneLit embeds `JetBrainsMono-Regular.ttf` and uses atomic file `storage` (`scroll` via wheel without visual scrollbar thumb); Tauri/Electron use OS `monospace`, native scrollbars, `dialog.showModal()`, and `localStorage`. `Tauri*.app` omitted `.icns`.

## Method and Limits
- **Single Intel Mac (`i5-10210U`, `x86_64`), single OS version (`macOS 26.7.3`)**: results are **not comparable** to Apple Silicon (`arm64`), Linux, Windows, or other hardware/OS versions.
- External `Popen` to `NOTES_VISIBLE` on stderr after first painted frame; 10 runs per app in rotating order (`BaneLit -> Tauri -> Electron`, etc.), 3s settle + 30s idle CPU window + 2s pause between runs.
- `footprint` sums all spawned processes (including `com.apple.WebKit.*` for Tauri and Helper processes for Electron).
