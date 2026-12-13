# BaneLit vs Tauri v2 vs Electron Benchmark Report

- **Machine**: Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz, macOS 26.7.3 (`x86_64`)
- **Versions**: BaneLit `0.1.0` (`rustc 1.100.1`), Tauri `2` (`WKWebView`), Electron `35.7.5` (`Chromium`)
- **Method**: All three packaged as `.app` bundles (`1280x720`), launched via `subprocess.Popen` in alternating order (`BaneLit -> Tauri -> Electron`, `Tauri -> Electron -> BaneLit`, `Electron -> BaneLit -> Tauri`) for 10 runs (`bench/run_bench.py`). Cold start measured externally from `Popen` to `NOTES_VISIBLE` on stderr (after first frame with the notes list painted).

## Results

| Metric | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app Bundle Size** | **1.61 MB** | 4.01 MB | 248.74 MB |
| **First Launch (Run 1)** | **523.77 ms** | 1199.88 ms | 1396.31 ms |
| **Repeat Launch (Runs 2–10 median [min..max])** | **283.53 ms** [272.94..381.65] | 734.26 ms [725.29..1137.45] | 730.00 ms [697.02..1041.58] |
| **Footprint (All Processes, median [min..max])** | **25.0 MB** [24.0..29.0] | 59.4 MB [53.1..66.4] | 96.0 MB [96.0..96.0] |
| **Idle CPU (5s settled, median [min..max])** | **0.00%** [0.00..15.80] | 0.50% [0.20..1.60] | 0.40% [0.00..2.20] |

Charts (vertical bars, lowest on left, "lower is better"):
- `bench/charts/size.svg`
- `bench/charts/cold_start.svg`
- `bench/charts/footprint.svg`
- `bench/charts/idle_cpu.svg`

## Processes Included in Footprint (Run 1)
- **BaneLit (1 process, 29.0 MB)**: `BaneLitNotes` (`29.0 MB`).
- **Tauri v2 (4 processes, 59.4 MB)**: `TauriNotes` (`24.0 MB`), `com.apple.WebKit.GPU` (`22.0 MB`), `com.apple.WebKit.Networking` (`3.7 MB`), `com.apple.WebKit.WebContent` (`9.7 MB`).
- **Electron (4 processes, 96.0 MB)**: `Electron` (`32.0 MB`), `Electron Helper (GPU)` (`35.0 MB`), `Electron Helper` (`10.0 MB`), `Electron Helper (Renderer)` (`19.0 MB`).

## Feature Parity & Differences
All three apps implement: 1,000 seeded notes, 21-row virtualized list, live search filter, title `<input>`, body `<textarea>`, New/Save/Delete with `<dialog>` confirmation, Settings view with persisted light/dark theme, and persistent local storage.

Differences:
- **Font & text**: BaneLit embeds `JetBrainsMono-Regular.ttf` (identical pixels across OSes); Electron/Tauri use OS `monospace` font.
- **Scrolling UI**: Electron/Tauri render native OS scrollbars; BaneLit scrolls via wheel on `#note-list-scroll` without a visual scrollbar thumb.
- **Dialog**: Electron/Tauri use `dialog.showModal()` (top-layer modal backdrop + Esc); BaneLit toggles `<dialog open>` inline inside `#editor-view`.
- **Storage**: BaneLit uses atomic TSV file write-and-rename; Electron/Tauri use Chromium/`WKWebView` `localStorage`.
- **Bundle**: `TauriNotes.app` omitted `.icns` (`4.01 MB` binary + `Info.plist`); `ElectronNotes.app` is full `Electron.app` + app files (`248.74 MB`).

## AppKit Probe vs `winit` Explanation
`bench/appkit_probe.m` (`215.06 ms` median) appeared slower than `bare_window.rs` (`159.57 ms`) because `bare_window.rs` timed up to `winit`'s `resumed()` (`applicationDidFinishLaunching:`), which fires before WindowServer activation and first `drawRect:`, whereas `appkit_probe.m` timed until `drawRect:` inside `[NSApp run]` with `NSApplicationActivationPolicyRegular`. When measured externally from `Popen` to `NOTES_VISIBLE`, `BaneLitNotes.app` is `284.95 ms` median (`309.38 ms` first launch). This does not prove `< 100 ms` is impossible on macOS; it only shows our current `winit`+`softbuffer` launch path takes ~285 ms.
