# BaneLit Human Checks

Items below require a human at a physical/interactive desktop session. Each remains **unverified** until reported back.

| Check | Status | Exact Steps |
|---|---|---|
| **VoiceOver (macOS)** | unverified | 1. Run `cargo run --release -p banelit-cli -- run apps/notes/index.html`.<br>2. Press `Cmd+F5` to enable VoiceOver.<br>3. Use `VO+Right/Left` to navigate buttons (`New`, `Settings`, `Save`, `Delete`), inputs (`Search notes...`, `Note title`), and note rows; verify labels and bounds match. |
| **Windows Narrator / Linux Orca** | unverified | 1. Build on Windows/Linux (`cargo run --release -p banelit-cli -- run apps/notes/index.html`).<br>2. Enable Narrator (`Win+Ctrl+Enter`) or Orca.<br>3. Tab through controls and verify announced roles (`button`, `textbox`) and names. |
| **Real OS IME (CJK / accented)** | unverified | 1. Switch macOS/Windows/Linux input source to Japanese/Chinese Pinyin IME.<br>2. Click `#note-title` in Notes app.<br>3. Type `nihon` -> verify preedit underline & OS candidate popup position at caret; press Enter/Space -> verify committed characters render and `value` updates. |
| **Live GUI Windows (Linux & Windows)** | unverified | 1. Run `cargo run --release -p banelit-cli -- run apps/notes/index.html` on Ubuntu (X11/Wayland) and Windows 11.<br>2. Verify window opens, mouse click/drag scrollbar works, and no flicker or crash occurs. |
| **Code-signing certificates** | unverified | 1. Sign `BaneLitNotes.app` with `codesign --deep --force --sign "<Developer ID>"` and notarize via `xcrun notarytool` (macOS), or `signtool` (Windows).<br>2. Verify Gatekeeper / SmartScreen launch without warnings. |
| **Outside developer feedback** | unverified | 1. Share fresh-clone Quick Start from `README.md` with an external developer.<br>2. Collect friction notes on diagnostics, docs, and subset limits. |
| **Native Windows/Linux dialogs & notifications** | unverified | 1. Run an app calling `dialog.openFile`, `dialog.saveFile`, and `app.notify` on Windows 11 and Ubuntu desktop.<br>2. Verify OS dialog opens without PowerShell/shell quoting issues and notification toast appears. |
| **Installers (.dmg / .deb)** | unverified | 1. Run `banelit package apps/notes/index.html --format dmg` on macOS and `--format deb` on Linux.<br>2. Mount `.dmg` / install `.deb` (`dpkg -i`) and verify app launches with candle icon. |
