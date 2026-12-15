<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.png">
  <img alt="BaneLit" src="assets/banner.png" width="480">
</picture>

# BaneLit

**भारी-भरकम ऐप्स का अंत।**

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/go-1.27%2B-00ADD8.svg)](https://go.dev/)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Status](https://img.shields.io/badge/status-early%20stage-yellow.svg)](docs/audit.md)

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)

> *नोट: यह दस्तावेज़ मशीन द्वारा अनुवादित है। सटीक जानकारी के लिए [English](README.md) देखें।*

<br>

![BaneLit Notes App](docs/assets/notes_screenshot.png)

</div>

---

## BaneLit क्यों?

- **एक छोटा निष्पादन योग्य (~3.22 MB)**: आपके HTML/CSS/JS ऐप को एकल नेटिव बाइनरी में एम्बेड करता है।
- **नियतात्मक रेंडरिंग**: 26.6 फिक्स्ड-पॉइंट लेआउट (`Fx`), पूर्णांक-आधारित Rust sRGB रास्टराइज़र, और एम्बेडेड ओपन-सोर्स फ़ॉन्ट (`JetBrainsMono-Regular.ttf`)।
- **रिकॉर्ड और रीप्ले**: सभी बाहरी इनपुट एकल `Host` ट्रेट से होकर गुजरते हैं।
- **सख्त सबसेट**: असमर्थित HTML/CSS को डायग्नोस्टिक संदेश के साथ अस्वीकार किया जाता है।

> **ईमानदार स्थिति**: BaneLit **प्रारंभिक चरण** में है। बेंचमार्क **एक Intel Mac** (`Core i5-10210U`, macOS 26.7.3) पर मापे गए हैं। **हेडलेस 1x/2x गोल्डन PNG क्रॉस-OS समानता** (12 PNG) `macos-latest`, `ubuntu-latest` और `windows-latest` पर CI द्वारा सत्यापित है। IME और AccessKit के स्वचालित परीक्षण हैं, लेकिन वास्तविक OS इनपुट विधि और VoiceOver परीक्षण असत्यापित हैं; RTL/bidi **अनुपस्थित** है। [docs/audit.md](docs/audit.md) देखें।

---

## त्वरित शुरुआत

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

## आर्किटेक्चर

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

## बेंचमार्क (Notes ऐप, macOS)

| मीट्रिक | BaneLit | Tauri v2 | Electron |
|---|---:|---:|---:|
| **.app बंडल आकार** | **3.22 MB** | 4.01 MB | 248.74 MB |
| **पहला लॉन्च (रन 1)** | **319.38 ms** | 1038.24 ms | 844.20 ms |
| **दोहराया लॉन्च (रन 2–10 माध्यिका)** | **301.05 ms** `[298.82..408.57]` | 763.48 ms `[739.79..875.02]` | 801.04 ms `[788.24..824.13]` |
| **मेमोरी फुटप्रिंट (सभी प्रक्रियाएँ)** | **25.0 MB** `[25.0..28.0]` | 60.8 MB `[52.4..73.3]` | 96.0 MB `[96.0..98.0]` |
| **निष्क्रिय CPU (5s स्थिर)** | **0.00%** `[0.00..0.20]` | 0.60% `[0.40..0.80]` | 0.40% `[0.40..0.60]` |

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)

---

## योगदान और लाइसेंस

[CONTRIBUTING.md](CONTRIBUTING.md) देखें। [MIT](LICENSE-MIT) या [Apache-2.0](LICENSE-APACHE) के तहत दोहरा लाइसेंस।
