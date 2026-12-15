<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

# BaneLit

**肥大化したアプリの天敵。**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

> *注：このドキュメントは機械翻訳されています。正確な内容は [English](README.md) を参照してください。*

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## BaneLit の特徴

- **1つの小さな実行ファイル（~3.22 MB）**：HTML/CSS/JS アプリを単一のネイティブバイナリに埋め込みます。
- **決定論的レンダリング**：26.6 固定小数点レイアウト（`Fx`）、整数のみの Rust sRGB ラスタライザ、組み込みオープンフォント（`JetBrainsMono-Regular.ttf`）。
- **記録と再生**：すべての外部入力は単一の `Host` トレイトを通過します。
- **厳格なサブセット**：非対応の HTML/CSS は診断情報付きで拒否されます。

> **現在の状況（正直な報告）**：BaneLit は**初期段階**です。ベンチマークは **1台の Intel Mac**（`Core i5-10210U`、macOS 26.7.3）で計測しました。**ヘッドレス 1x/2x ゴールデン PNG のクロス OS 同一性**（12枚）は `macos-latest`、`ubuntu-latest`、`windows-latest` の CI で検証済みです。IME と AccessKit は自動テスト済みですが、実機 IME・VoiceOver の対話テストは未検証、RTL/双方向テキストは**未実装**です。詳細は [docs/audit.md](docs/audit.md) を参照してください。

---

## クイックスタート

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

## サンプルアプリ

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

## アーキテクチャ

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

## ベンチマーク（macOS、クリーン環境）

### Notes アプリ

| 指標 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app バンドルサイズ** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **初回起動（1回目）** | **380.63 ms** | 2115.39 ms | 819.80 ms |
| **反復起動（2–10回目 中央値）** | **292.82 ms** `[287.55..298.36]` | 686.04 ms `[666.80..700.48]` | 672.10 ms `[660.50..692.60]` |
| **メモリ（全プロセス）** | **25.0 MB** `[25.0..25.0]` | 65.4 MB `[52.2..66.3]` | 96.0 MB `[95.0..96.0]` |
| **アイドル CPU（30秒）** | **0.03%** `[0.03..12.67]` | 0.17% `[0.13..1.30]` | 0.09% `[0.07..1.03]` |

### Snippet Vault アプリ

| 指標 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app バンドルサイズ** | **3.59 MB** | 4.01 MB | 248.74 MB |
| **初回起動（1回目）** | **320.13 ms** | 857.33 ms | 661.95 ms |
| **反復起動（2–10回目 中央値）** | **318.39 ms** `[315.26..322.16]` | 696.35 ms `[688.12..701.65]` | 690.70 ms `[664.52..696.54]` |
| **メモリ（全プロセス）** | **25.0 MB** `[25.0..25.0]` | 64.4 MB `[58.4..67.5]` | 101.0 MB `[100.0..101.0]` |
| **アイドル CPU（30秒）** | **0.03%** `[0.00..1.03]` | 0.17% `[0.10..0.17]` | 0.10% `[0.07..0.17]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

### 計測方法と制限事項
- **単一の Intel Mac（`i5-10210U`、`x86_64`）および単一 OS バージョン（`macOS 26.7.3`）のみ**：他機種・他 OS の結果とは比較できません。
- BaneLit `v0.9.0-beta.2`（`install.sh`）、Tauri `2.13.1`、Electron `35.7.5`。各アプリ交互順序で 10 回、30 秒アイドル CPU 計測、`bench/results/2026-12-15.csv`（[bench/REPORT.md](bench/REPORT.md)）。

---

## 貢献・ライセンス

[CONTRIBUTING.md](CONTRIBUTING.md) をご覧ください。[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) のデュアルライセンスです。
