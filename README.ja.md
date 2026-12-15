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

## ベンチマーク（Notes アプリ、macOS）

- **環境**：Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz、macOS 26.7.3（`x86_64`）、`1280x720` `.app` バンドル。
- **方法**：Release ビルド、交互順序で 10 回実行、外部 `Popen` から `NOTES_VISIBLE` までを計測、`footprint` は全子プロセスを含む（[bench/REPORT.md](bench/REPORT.md)）。

| 指標 | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app バンドルサイズ** | **3.22 MB** | 4.01 MB | 248.74 MB |
| **初回起動（1回目）** | **319.38 ms** | 1038.24 ms | 844.20 ms |
| **反復起動（2–10回目 中央値）** | **301.05 ms** `[298.82..408.57]` | 763.48 ms `[739.79..875.02]` | 801.04 ms `[788.24..824.13]` |
| **メモリ（全プロセス）** | **25.0 MB** `[25.0..28.0]` | 60.8 MB `[52.4..73.3]` | 96.0 MB `[96.0..98.0]` |
| **アイドル CPU（5秒安定）** | **0.00%** `[0.00..0.20]` | 0.60% `[0.40..0.80]` | 0.40% `[0.40..0.60]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

---

## 貢献・ライセンス

[CONTRIBUTING.md](CONTRIBUTING.md) をご覧ください。[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) のデュアルライセンスです。
