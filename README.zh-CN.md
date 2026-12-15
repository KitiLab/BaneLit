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

## 基准测试（Notes 应用，macOS）

- **测试机器**：Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz，macOS 26.7.3（`x86_64`），`1280x720` `.app` 应用包。
- **版本**：BaneLit `1.0.0-rc.1`（`rustc 1.100.1`）、Tauri `2`（`WKWebView`）、Electron `35.7.5`（`Chromium`）。
- **方法**：Release 构建，交替顺序运行 10 次，从外部 `Popen` 计时至首帧笔记列表渲染完成（`NOTES_VISIBLE`），`footprint` 统计所有子进程/辅助进程总和（[bench/REPORT.md](bench/REPORT.md)）。

| 指标 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app 包体积** | **3.22 MB** | 4.01 MB | 248.74 MB |
| **首次启动（第 1 次）** | **319.38 ms** | 1038.24 ms | 844.20 ms |
| **重复启动（第 2–10 次中位数）** | **301.05 ms** `[298.82..408.57]` | 763.48 ms `[739.79..875.02]` | 801.04 ms `[788.24..824.13]` |
| **内存占用（全部进程）** | **25.0 MB** `[25.0..28.0]` | 60.8 MB `[52.4..73.3]` | 96.0 MB `[96.0..98.0]` |
| **空闲 CPU（稳定 5 秒）** | **0.00%** `[0.00..0.20]` | 0.60% `[0.40..0.80]` | 0.40% `[0.40..0.60]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

### 基准测试局限性
- 仅在一台 Intel Mac 上测量；尚未测试 ARM64 Mac、Linux 和 Windows。
- `BaneLitNotes.app` 重复冷启动（`301.05 ms`）虽快于 Electron/Tauri，但受限于 macOS `winit` `EventLoop` 与 WindowServer 启动开销，**仍高于 `< 100 ms` 目标**。
- `TauriNotes.app` 未包含 `.icns` 图标。
- BaneLit 10,000 行虚拟列表滚动测试（`banelit bench-rows 10000`）：`p99 = 2.33 ms`。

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
