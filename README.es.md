<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

# BaneLit

**La pesadilla de las apps infladas.**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

> *Nota: Este documento ha sido traducido automáticamente. Consulta la versión original en [English](README.md).*

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## ¿Por qué BaneLit?

- **Un ejecutable pequeño (~3.22 MB)**: Empaqueta tu app HTML/CSS/JS en un único binario nativo.
- **Determinista por diseño**: Diseño en punto fijo 26.6 (`Fx`), rasterizador sRGB entero en Rust y fuente abierta integrada (`JetBrainsMono-Regular.ttf`).
- **Grabación y reproducción**: Todas las entradas externas pasan por un único trait `Host`.
- **Subconjunto estricto**: El HTML/CSS no soportado se rechaza en el análisis con un diagnóstico claro.

> **Estado honesto**: BaneLit está en **etapa temprana**. Las mediciones se realizaron en **un Mac Intel** (`Core i5-10210U`, macOS 26.7.3). La **identidad de PNG dorados 1x/2x entre SO** (12 PNG) está **verificada por CI** en `macos-latest`, `ubuntu-latest` y `windows-latest`. IME y AccessKit tienen pruebas automatizadas, pero las pruebas interactivas con IME real y VoiceOver no están verificadas; RTL/bidi **falta**. Ver [docs/audit.md](docs/audit.md).

---

## Inicio Rápido

```sh
curl -fsSL https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.sh | sh
```
```powershell
irm https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.ps1 | iex
```

```sh
git clone https://github.com/KitiLab/BaneLit.git
cd BaneLit

# Verify tests and lint
cargo test
(cd tools && go test ./...)

# Run the Notes reference app
cargo run --release -p banelit-cli -- run apps/notes/index.html

# Build a standalone single-file executable
go run -C tools ./cmd/banelit build apps/notes/index.html -o notes-app
./notes-app
```

---

## Arquitectura

```mermaid
flowchart LR
  HTML["HTML/CSS/JS App"] --> Core["banelit-core (DOM, Strict Parsers, Cascade, Host)"]
  Core --> Script["banelit-script (JsEngine + QuickJS)"]
  Core --> Layout["banelit-layout (26.6 Fixed-Point: Block, Inline, Flex, Table)"]
  Layout --> Raster["banelit-raster (Display List, Integer Glyph/Shape Rasterizer, sRGB FB)"]
  Raster --> Shell["banelit-shell (winit + softbuffer, Scroll, Editor, IME, Replay)"]
  Shell --> Core
```

---

## Benchmarks (macOS, Máquina Limpia)

### App Notes

| Métrica | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **Tamaño del paquete .app** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **Primer arranque (Ejecución 1)** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **Arranque repetido (Mediana 2–10)** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **Memoria (Todos los procesos)** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **CPU en reposo (30s)** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

### Snippet Vault

| Métrica | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **Tamaño del paquete .app** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **Primer arranque (Ejecución 1)** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **Arranque repetido (Mediana 2–10)** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **Memoria (Todos los procesos)** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **CPU en reposo (30s)** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

### Método y Límites
- **Un solo Mac Intel (`i5-10210U`, `x86_64`) y una sola versión de OS (`macOS 26.7.3`)**: resultados no comparables con otras máquinas o sistemas.
- BaneLit `v0.9.0-beta.2` (`install.sh`), Tauri `2.13.1`, Electron `35.7.5`; 10 ejecuciones alternadas por app, ventana idle de 30s, CSV `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).

---

## Contribuir y Licencia

Consulta [CONTRIBUTING.md](CONTRIBUTING.md). Licencia dual [MIT](LICENSE-MIT) O [Apache-2.0](LICENSE-APACHE).
