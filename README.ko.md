<div align="center">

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

- **단일 소형 실행 파일 (~1.61 MB)**: HTML/CSS/JS 앱을 하나의 네이티브 바이너리에 내장합니다.
- **결정론적 렌더링**: 26.6 고정소수점 레이아웃(`Fx`), 정수 전용 Rust sRGB 래스터라이저, 내장 오픈소스 폰트(`JetBrainsMono-Regular.ttf`).
- **녹화 및 재생**: 모든 외부 입력은 단일 `Host` 트레이트를 통과합니다.
- **엄격한 서브셋**: 지원되지 않는 HTML/CSS는 파싱 시 진단 메시지와 함께 거부됩니다.

> **현재 상태**: BaneLit은 **초기 단계**입니다. 벤치마크는 **Intel Mac 1대**(`Core i5-10210U`, macOS 26.7.3)에서 측정되었습니다. **헤드리스 1x/2x 골든 PNG 크로스 OS 동일성**(12장)은 `macos-latest`, `ubuntu-latest`, `windows-latest` CI로 검증되었습니다. IME 및 AccessKit 자동 테스트가 있으나 실제 OS 입력기 및 VoiceOver 대화형 테스트는 미검증이며 RTL/양방향 텍스트는 **미구현**입니다. 자세한 내용은 [docs/audit.md](docs/audit.md)를 확인하세요.

---

## 빠른 시작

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

## 벤치마크 (Notes 앱, macOS)

| 지표 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 번들 크기** | **1.61 MB** | 4.01 MB | 248.74 MB |
| **첫 실행 (1회차)** | **523.77 ms** | 1199.88 ms | 1396.31 ms |
| **반복 실행 (2–10회차 중앙값)** | **283.53 ms** `[272.94..381.65]` | 734.26 ms `[725.29..1137.45]` | 730.00 ms `[697.02..1041.58]` |
| **메모리 사용량 (전체 프로세스)** | **25.0 MB** `[24.0..29.0]` | 59.4 MB `[53.1..66.4]` | 96.0 MB `[96.0..96.0]` |
| **유휴 CPU (5초 안정화)** | **0.00%** `[0.00..15.80]` | 0.50% `[0.20..1.60]` | 0.40% `[0.00..2.20]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

---

## 기여 및 라이선스

[CONTRIBUTING.md](CONTRIBUTING.md)를 참조하세요. [MIT](LICENSE-MIT) 또는 [Apache-2.0](LICENSE-APACHE) 듀얼 라이선스입니다.
