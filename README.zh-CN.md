<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

# BaneLit

**臃肿应用的克星。**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

> *注：本文档由机器翻译，如有歧义请以 [English](README.md) 原文为准。*

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## 为什么选择 BaneLit？

现代桌面应用往往打包整个 Chromium 浏览器，或依赖跨平台行为不一致的系统 WebView。BaneLit 选择了不同的路线：

- **单一小型可执行文件（~3.22 MB）**：将 HTML/CSS/JS 应用直接嵌入单个原生二进制文件——无需额外运行时、无需 `node_modules`、没有 WebView 版本差异。
- **确定性设计**：26.6 定点数布局（`Fx`）、纯整数 Rust sRGB 光栅化器以及内置开源字体（`JetBrainsMono-Regular.ttf`），像素输出不受浮点数影响。
- **录制与回放**：所有外部输入（时间、随机数、文件、UI 事件）均通过单一 `Host` trait，实现确定性会话回放。
- **严格子集，拒绝隐式容错**：不支持的 HTML/CSS 在解析阶段直接报错并给出诊断信息（`file:line:col`、原因、修复建议）。

> **诚实说明**：BaneLit 仍处于**早期阶段**。基准测试在**一台 Intel Mac**（`Core i5-10210U`，macOS 26.7.3）上测得。**无头模式 1x/2x 黄金 PNG 跨系统一致性**（12 张 PNG）已通过 `macos-latest`、`ubuntu-latest` 和 `windows-latest` 的 CI 验证。IME 与 AccessKit 已有自动化单元测试，但真实系统输入法与 VoiceOver 交互尚未测试；RTL/双向文本**缺失**（仅预留接口）。详见 [docs/audit.md](docs/audit.md)。

---

## 快速开始

安装预编译版本：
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

## 示例应用

```html
<!DOCTYPE html>
<html>
<head>
<title>Counter</title>
<style>
.card {
  width: 360px;
  margin: 40px auto;
  padding: 20px;
  background-color: #f4f6f8;
  border: 1px solid #d0d7de;
  border-radius: 8px;
}
.btn {
  padding: 8px 14px;
  background-color: #2b6cb0;
  color: white;
  border-radius: 6px;
}
</style>
</head>
<body>
  <div class="card">
    <h2 id="count">Count: 0</h2>
    <button id="inc" class="btn">Increment</button>
  </div>
<script>
let n = 0;
document.getElementById("inc").addEventListener("click", () => {
  n++;
  document.getElementById("count").textContent = "Count: " + n;
});
</script>
</body>
</html>
```

---

## 架构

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

## 基准测试（macOS，干净环境）

### Notes 应用

| 指标 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 包体积** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **首次启动（第 1 次）** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **重复启动（第 2–10 次中位数）** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **内存占用（全部进程）** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **空闲 CPU（30 秒窗口）** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

### Snippet Vault 应用

| 指标 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 包体积** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **首次启动（第 1 次）** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **重复启动（第 2–10 次中位数）** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **内存占用（全部进程）** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **空闲 CPU（30 秒窗口）** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

### 测试方法与局限性
- **仅在一台 Intel Mac（`i5-10210U`，`x86_64`）与单一系统版本（`macOS 26.7.3`）上测量**：结果不可与其他机器或操作系统直接对比。
- BaneLit `v0.9.0-beta.2`（公开 `install.sh` 安装）、Tauri `2.13.1`、Electron `35.7.5`；每个应用交替运行 10 次，30 秒空闲 CPU 窗口，原始数据见 `bench/results/2026-12-15.csv`（[bench/REPORT.md](bench/REPORT.md)）。

---

## 对比

| 运行时 | 渲染器 | 体积 | 内存 (Notes) | 跨系统像素一致性 | 许可证 |
|---|---|---:|---:|---|---|
| **BaneLit** | 自研整数 Rust 光栅化器 | **3.22 MB** | **25.0 MB** | 架构支持（Linux/Win 待验证） | MIT OR Apache-2.0 |
| **Tauri v2** | 系统 WebView | 4.01 MB | 60.8 MB | 否 | MIT OR Apache-2.0 |
| **Electron** | 内置 Chromium + Node.js | 248.74 MB | 96.0 MB | 高 | MIT |
| **Sciter** | 自研 C++ 引擎 | ~5–10 MB | ~20–40 MB | 高 | 商业许可 |
| **Blitz** | `stylo` + `taffy` + `vello`/`anyrender` | 视后端而定 | 视后端而定 | 视后端而定 | MIT OR Apache-2.0 |

---

## 路线图与许可

- 验证 Linux 与 Windows CI 构建及跨系统黄金 PNG 一致性。
- 优化 macOS GUI 启动时间向 `< 100 ms` 靠近。
- 完善 IME 预编辑像素测试、RTL/Unicode 双向排版与系统无障碍桥接。
- 参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。采用 [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE) 双重许可。
