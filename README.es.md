<div align="center">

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

- **Un ejecutable pequeño (~3.12 MB)**: Empaqueta tu app HTML/CSS/JS en un único binario nativo.
- **Determinista por diseño**: Diseño en punto fijo 26.6 (`Fx`), rasterizador sRGB entero en Rust y fuente abierta integrada (`JetBrainsMono-Regular.ttf`).
- **Grabación y reproducción**: Todas las entradas externas pasan por un único trait `Host`.
- **Subconjunto estricto**: El HTML/CSS no soportado se rechaza en el análisis con un diagnóstico claro.

> **Estado honesto**: BaneLit está en **etapa temprana**. Las mediciones se realizaron en **un Mac Intel** (`Core i5-10210U`, macOS 26.7.3). La **identidad de PNG dorados 1x/2x entre SO** (12 PNG) está **verificada por CI** en `macos-latest`, `ubuntu-latest` y `windows-latest`. IME y AccessKit tienen pruebas automatizadas, pero las pruebas interactivas con IME real y VoiceOver no están verificadas; RTL/bidi **falta**. Ver [docs/audit.md](docs/audit.md).

---

## Inicio Rápido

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

## Benchmarks (App Notes, macOS)

| Métrica | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **Tamaño del paquete .app** | **3.12 MB** | 4.01 MB | 248.74 MB |
| **Primer arranque (Ejecución 1)** | **470.80 ms** | 2843.89 ms | 1529.51 ms |
| **Arranque repetido (Mediana 2–10)** | **282.60 ms** `[271.47..455.08]` | 922.36 ms `[726.59..1675.06]` | 919.39 ms `[723.74..1216.67]` |
| **Memoria (Todos los procesos)** | **26.5 MB** `[25.0..28.0]` | 58.2 MB `[53.5..68.3]` | 96.0 MB `[95.0..99.0]` |
| **CPU en reposo (5s estable)** | **0.00%** `[0.00..0.60]` | 0.40% `[0.20..7.60]` | 0.20% `[0.00..1.20]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

---

## Contribuir y Licencia

Consulta [CONTRIBUTING.md](CONTRIBUTING.md). Licencia dual [MIT](LICENSE-MIT) O [Apache-2.0](LICENSE-APACHE).
