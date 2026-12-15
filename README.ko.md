<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

# BaneLit

**비대한 앱의 천적.**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

> *참고: 이 문서는 기계 번역되었습니다. 정확한 내용은 [English](README.md) 원문을 참고하세요.*

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## 왜 BaneLit인가?

- **단일 소형 실행 파일 (~3.22 MB)**: HTML/CSS/JS 앱을 하나의 네이티브 바이너리에 내장합니다.
- **결정론적 렌더링**: 26.6 고정소수점 레이아웃(`Fx`), 정수 전용 Rust sRGB 래스터라이저, 내장 오픈소스 폰트(`JetBrainsMono-Regular.ttf`).
- **녹화 및 재생**: 모든 외부 입력은 단일 `Host` 트레이트를 통과합니다.
- **엄격한 서브셋**: 지원되지 않는 HTML/CSS는 파싱 시 진단 메시지와 함께 거부됩니다.

> **현재 상태**: BaneLit은 **초기 단계**입니다. 벤치마크는 **Intel Mac 1대**(`Core i5-10210U`, macOS 26.7.3)에서 측정되었습니다. **헤드리스 1x/2x 골든 PNG 크로스 OS 동일성**(12장)은 `macos-latest`, `ubuntu-latest`, `windows-latest` CI로 검증되었습니다. IME 및 AccessKit 자동 테스트가 있으나 실제 OS 입력기 및 VoiceOver 대화형 테스트는 미검증이며 RTL/양방향 텍스트는 **미구현**입니다. 자세한 내용은 [docs/audit.md](docs/audit.md)를 확인하세요.

---

## 빠른 시작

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

## 아키텍처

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

## 벤치마크 (macOS, 클린 머신)

### Notes 앱

| 지표 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 번들 크기** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **첫 실행 (1회차)** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **반복 실행 (2–10회차 중앙값)** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **메모리 사용량 (전체 프로세스)** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **유휴 CPU (30초)** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

### Snippet Vault 앱

| 지표 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 번들 크기** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **첫 실행 (1회차)** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **반복 실행 (2–10회차 중앙값)** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **메모리 사용량 (전체 프로세스)** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **유휴 CPU (30초)** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

### 측정 방법 및 한계
- **단일 Intel Mac(`i5-10210U`, `x86_64`) 및 단일 OS 버전(`macOS 26.7.3`)**에서만 측정했으며 다른 머신과 직접 비교할 수 없습니다.
- BaneLit `v0.9.0-beta.2`(`install.sh`), Tauri `2.13.1`, Electron `35.7.5`. 앱당 교차 순서 10회, 30초 유휴 CPU 측정, 원본 데이터 `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).

---

## 기여 및 라이선스

[CONTRIBUTING.md](CONTRIBUTING.md)를 참조하세요. [MIT](LICENSE-MIT) 또는 [Apache-2.0](LICENSE-APACHE) 듀얼 라이선스입니다.
