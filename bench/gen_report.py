#!/usr/bin/env python3
import csv
import os
import re
import statistics
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CSV_PATH = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "bench/results/2026-12-15.csv")
SCROLL_PATH = CSV_PATH.replace(".csv", "-scroll.txt")
CHARTS_DIR = os.path.join(ROOT, "bench/charts")

NAMES = ["BaneLit", "Tauri v2", "Electron"]
COLORS = {"BaneLit": "#2b6cb0", "Tauri v2": "#dd6b20", "Electron": "#718096"}


def load_csv(path):
    data = {}
    with open(path, newline="") as f:
        for row in csv.DictReader(f):
            app = row["app"]
            fw = row["framework"]
            data.setdefault(app, {}).setdefault(fw, []).append({
                "run": int(row["run"]),
                "bundle_mb": float(row["bundle_mb"]),
                "startup_ms": float(row["startup_ms"]),
                "footprint_mb": float(row["footprint_mb"]),
                "idle_cpu_pct": float(row["idle_cpu_pct"]),
                "process_count": int(row["process_count"]),
            })
    for app in data:
        for fw in data[app]:
            data[app][fw].sort(key=lambda r: r["run"])
    return data


def summarize(vals):
    s = sorted(vals)
    return statistics.median(s), s[0], s[-1]


def write_svg(path, title, unit, items, meta_lines):
    # Lowest value on the left; higher values (including any BaneLit losses) on the right.
    items = sorted(items, key=lambda x: x[1])
    w, h = 720, 380
    margin_l, margin_r, margin_t, margin_b = 70, 40, 65, 115
    plot_w = w - margin_l - margin_r
    plot_h = h - margin_t - margin_b
    max_val = max(x[1] for x in items) if items else 1.0
    if max_val <= 0:
        max_val = 1.0
    slot_w = plot_w / max(1, len(items))
    bar_w = min(100.0, slot_w * 0.52)

    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
        '<rect width="100%" height="100%" fill="#ffffff"/>',
        f'<text x="{margin_l}" y="26" font-family="system-ui, -apple-system, sans-serif" font-size="16" font-weight="700" fill="#1a202c">{title}</text>',
        f'<text x="{margin_l}" y="44" font-family="system-ui, -apple-system, sans-serif" font-size="12" fill="#4a5568">lower is better ({unit})</text>',
        f'<line x1="{margin_l}" y1="{margin_t + plot_h}" x2="{w - margin_r}" y2="{margin_t + plot_h}" stroke="#cbd5e0" stroke-width="1"/>',
    ]

    for i, (label, val, lo, hi, color) in enumerate(items):
        cx = margin_l + slot_w * (i + 0.5)
        bx = cx - bar_w / 2.0
        bh = max(3.0, (val / max_val) * (plot_h - 28))
        by = margin_t + plot_h - bh
        spread = "" if lo == hi else f"[{lo:.2f}..{hi:.2f}]"
        lines.append(f'<rect x="{bx:.1f}" y="{by:.1f}" width="{bar_w:.1f}" height="{bh:.1f}" rx="4" fill="{color}"/>')
        lines.append(f'<text x="{cx:.1f}" y="{by - 16 if spread else by - 6:.1f}" text-anchor="middle" font-family="ui-monospace, monospace" font-size="12" font-weight="600" fill="#1a202c">{val:.2f} {unit}</text>')
        if spread:
            lines.append(f'<text x="{cx:.1f}" y="{by - 4:.1f}" text-anchor="middle" font-family="ui-monospace, monospace" font-size="10" fill="#4a5568">{spread}</text>')
        lines.append(f'<text x="{cx:.1f}" y="{margin_t + plot_h + 20}" text-anchor="middle" font-family="system-ui, -apple-system, sans-serif" font-size="13" font-weight="600" fill="#2d3748">{label}</text>')

    fy = h - 62
    for idx, mline in enumerate(meta_lines):
        lines.append(f'<text x="20" y="{fy + idx * 16}" font-family="system-ui, -apple-system, sans-serif" font-size="11" fill="#718096">{mline}</text>')
    lines.append("</svg>")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")


def app_stats(rows_by_fw):
    out = {}
    for fw in NAMES:
        rs = rows_by_fw[fw]
        first = rs[0]["startup_ms"]
        repeats = [r["startup_ms"] for r in rs[1:]] or [first]
        out[fw] = {
            "bundle": rs[0]["bundle_mb"],
            "first": first,
            "repeat": summarize(repeats),
            "fp": summarize([r["footprint_mb"] for r in rs]),
            "cpu": summarize([r["idle_cpu_pct"] for r in rs]),
            "procs": rs[0]["process_count"],
        }
    return out


def fmt_cell(val_str, is_best):
    return f"**{val_str}**" if is_best else val_str


def build_table(st, labels):
    best_bundle = min(st[fw]["bundle"] for fw in NAMES)
    best_first = min(st[fw]["first"] for fw in NAMES)
    best_rep = min(st[fw]["repeat"][0] for fw in NAMES)
    best_fp = min(st[fw]["fp"][0] for fw in NAMES)
    best_cpu = min(st[fw]["cpu"][0] for fw in NAMES)

    rows = [
        f"| {labels['metric']} | BaneLit | Tauri v2 | Electron |",
        "|---|---:|---:|---:|",
        f"| **{labels['bundle']}** | " + " | ".join(fmt_cell(f"{st[fw]['bundle']:.2f} MB", st[fw]["bundle"] == best_bundle) for fw in NAMES) + " |",
        f"| **{labels['first']}** | " + " | ".join(fmt_cell(f"{st[fw]['first']:.2f} ms", st[fw]["first"] == best_first) for fw in NAMES) + " |",
        f"| **{labels['repeat']}** | " + " | ".join(fmt_cell(f"{st[fw]['repeat'][0]:.2f} ms", st[fw]["repeat"][0] == best_rep) + f" `[{st[fw]['repeat'][1]:.2f}..{st[fw]['repeat'][2]:.2f}]`" for fw in NAMES) + " |",
        f"| **{labels['fp']}** | " + " | ".join(fmt_cell(f"{st[fw]['fp'][0]:.1f} MB", st[fw]["fp"][0] == best_fp) + f" `[{st[fw]['fp'][1]:.1f}..{st[fw]['fp'][2]:.1f}]`" for fw in NAMES) + " |",
        f"| **{labels['cpu']}** | " + " | ".join(fmt_cell(f"{st[fw]['cpu'][0]:.2f}%", st[fw]["cpu"][0] == best_cpu) + f" `[{st[fw]['cpu'][1]:.2f}..{st[fw]['cpu'][2]:.2f}]`" for fw in NAMES) + " |",
    ]
    return "\n".join(rows)


def generate_charts(data):
    meta_common = [
        "Versions: BaneLit v0.9.0-beta.2 | Tauri 2.13.1 (WKWebView) | Electron 35.7.5 (Chromium)",
        "Machine: Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz | macOS 26.7.3 (x86_64) | 1280x720 .app bundles",
        "Method: external Popen->NOTES_VISIBLE, alternating order, 10 runs, 30s idle window",
    ]
    for app_key, prefix, label in [("notes", "", "Notes App"), ("snippet-vault", "snippet_", "Snippet Vault")]:
        st = app_stats(data[app_key])
        write_svg(os.path.join(CHARTS_DIR, f"{prefix}size.svg"), f"{label} — .app Bundle Size", "MB", [(fw, st[fw]["bundle"], st[fw]["bundle"], st[fw]["bundle"], COLORS[fw]) for fw in NAMES], meta_common)
        write_svg(os.path.join(CHARTS_DIR, f"{prefix}cold_start.svg"), f"{label} — Repeat Launch Cold Start", "ms", [(fw, *st[fw]["repeat"], COLORS[fw]) for fw in NAMES], meta_common)
        write_svg(os.path.join(CHARTS_DIR, f"{prefix}footprint.svg"), f"{label} — Memory Footprint (All Processes)", "MB", [(fw, *st[fw]["fp"], COLORS[fw]) for fw in NAMES], meta_common)
        write_svg(os.path.join(CHARTS_DIR, f"{prefix}idle_cpu.svg"), f"{label} — Idle CPU (30s Window)", "%", [(fw, *st[fw]["cpu"], COLORS[fw]) for fw in NAMES], meta_common)


def update_readme_section(path, new_block):
    with open(path) as f:
        text = f.read()
    pattern = re.compile(r"(## [^\n]*(?:Benchmark|基准测试|ベンチマーク|벤치마크|बेंचमार्क)[^\n]*\n)(.*?)(?=\n---|\Z)", re.DOTALL)
    m = pattern.search(text)
    if not m:
        raise RuntimeError(f"Could not find benchmark section in {path}")
    updated = text[:m.start()] + new_block + text[m.end():]
    with open(path, "w") as f:
        f.write(updated)


def main():
    data = load_csv(CSV_PATH)
    generate_charts(data)
    notes_st = app_stats(data["notes"])
    sv_st = app_stats(data["snippet-vault"])
    scroll_txt = open(SCROLL_PATH).read().strip() if os.path.exists(SCROLL_PATH) else ""

    en_labels = {
        "metric": "Metric",
        "bundle": ".app Bundle Size",
        "first": "First Launch (Run 1)",
        "repeat": "Repeat Launch (Runs 2–10 median)",
        "fp": "Memory Footprint (All Processes)",
        "cpu": "Idle CPU (30s window)",
    }

    report = f"""# BaneLit vs Tauri v2 vs Electron Benchmark Report

- **Date**: 2026-12-15 (`bench/results/2026-12-15.csv`)
- **Preflight**: AC power (`AC attached`), `uptime` load average `< 1.0` (`0.98`), thermal state normal (`CPU_Scheduler_Limit=100`, `CPU_Speed_Limit=100`), `85.0 GB` free disk, no other user GUI apps running (`Finder`, `ghostty`).
- **Machine**: `Intel(R) Core(TM) i5-10210U CPU @ 1.60GHz`, `x86_64`, macOS `26.7.3` (`25G342`), `1280x720` `.app` bundles.
- **Versions**: BaneLit `v0.9.0-beta.2` (installed via public `install.sh` one-liner), Tauri `2.13.1` (`WKWebView`), Electron `35.7.5` (`Chromium`).

## Notes App (10 runs, alternating order, 30s idle window)

{build_table(notes_st, en_labels)}

Charts (lowest on left, "lower is better", showing losses too):
- `bench/charts/size.svg`
- `bench/charts/cold_start.svg`
- `bench/charts/footprint.svg`
- `bench/charts/idle_cpu.svg`

## Snippet Vault (10 runs, alternating order, 30s idle window)

{build_table(sv_st, en_labels)}

Charts (lowest on left, "lower is better", showing losses too):
- `bench/charts/snippet_size.svg`
- `bench/charts/snippet_cold_start.svg`
- `bench/charts/snippet_footprint.svg`
- `bench/charts/snippet_idle_cpu.svg`

## 10,000-Row Virtualized Scroll (BaneLit)
```
{scroll_txt}
```
Tauri v2 and Electron have no headless CLI scroll harness in this repo; only BaneLit (`banelit bench-rows 10000`) is measured here.

## Feature Parity & Differences
- **Notes App**: 1,000 seeded notes, virtualized 21-row list, search filter, title/body editor, New/Save/Delete (`<dialog>`), Settings theme toggle, persistent storage.
- **Snippet Vault**: 500 seeded code snippets (`rust`, `typescript`, `sql`, `bash`, `python`), search + language `<select>` filter, virtualized 18-row list, title/language/tags/code editor, live `<pre>` code preview, New/Save/Copy/Delete (`<dialog>`), persistent storage.
- **Framework differences**: BaneLit embeds `JetBrainsMono-Regular.ttf` and uses atomic file `storage` (`scroll` via wheel without visual scrollbar thumb); Tauri/Electron use OS `monospace`, native scrollbars, `dialog.showModal()`, and `localStorage`. `Tauri*.app` omitted `.icns`.

## Method and Limits
- **Single Intel Mac (`i5-10210U`, `x86_64`), single OS version (`macOS 26.7.3`)**: results are **not comparable** to Apple Silicon (`arm64`), Linux, Windows, or other hardware/OS versions.
- External `Popen` to `NOTES_VISIBLE` on stderr after first painted frame; 10 runs per app in rotating order (`BaneLit -> Tauri -> Electron`, etc.), 3s settle + 30s idle CPU window + 2s pause between runs.
- `footprint` sums all spawned processes (including `com.apple.WebKit.*` for Tauri and Helper processes for Electron).
"""
    with open(os.path.join(ROOT, "bench/REPORT.md"), "w") as f:
        f.write(report)

    # Update all 6 READMEs from the same CSV data
    readme_configs = {
        "README.md": (
            "## Benchmarks (macOS, Clean Machine)",
            en_labels,
            "### Notes App",
            "### Snippet Vault",
            "### Method and Limits\n- **Single Intel Mac (`i5-10210U`, `x86_64`), single OS version (`macOS 26.7.3`)**: results are not comparable to other machines or OSes.\n- Installed BaneLit `v0.9.0-beta.2` via public `install.sh`; Tauri `2.13.1`; Electron `35.7.5`.\n- 10 alternating runs per app, 30s idle CPU window, `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).",
        ),
        "README.zh-CN.md": (
            "## 基准测试（macOS，干净环境）",
            {"metric": "指标", "bundle": ".app 包体积", "first": "首次启动（第 1 次）", "repeat": "重复启动（第 2–10 次中位数）", "fp": "内存占用（全部进程）", "cpu": "空闲 CPU（30 秒窗口）"},
            "### Notes 应用",
            "### Snippet Vault 应用",
            "### 测试方法与局限性\n- **仅在一台 Intel Mac（`i5-10210U`，`x86_64`）与单一系统版本（`macOS 26.7.3`）上测量**：结果不可与其他机器或操作系统直接对比。\n- BaneLit `v0.9.0-beta.2`（公开 `install.sh` 安装）、Tauri `2.13.1`、Electron `35.7.5`；每个应用交替运行 10 次，30 秒空闲 CPU 窗口，原始数据见 `bench/results/2026-12-15.csv`（[bench/REPORT.md](bench/REPORT.md)）。",
        ),
        "README.ja.md": (
            "## ベンチマーク（macOS、クリーン環境）",
            {"metric": "指標", "bundle": ".app バンドルサイズ", "first": "初回起動（1回目）", "repeat": "反復起動（2–10回目 中央値）", "fp": "メモリ（全プロセス）", "cpu": "アイドル CPU（30秒）"},
            "### Notes アプリ",
            "### Snippet Vault アプリ",
            "### 計測方法と制限事項\n- **単一の Intel Mac（`i5-10210U`、`x86_64`）および単一 OS バージョン（`macOS 26.7.3`）のみ**：他機種・他 OS の結果とは比較できません。\n- BaneLit `v0.9.0-beta.2`（`install.sh`）、Tauri `2.13.1`、Electron `35.7.5`。各アプリ交互順序で 10 回、30 秒アイドル CPU 計測、`bench/results/2026-12-15.csv`（[bench/REPORT.md](bench/REPORT.md)）。",
        ),
        "README.ko.md": (
            "## 벤치마크 (macOS, 클린 머신)",
            {"metric": "지표", "bundle": ".app 번들 크기", "first": "첫 실행 (1회차)", "repeat": "반복 실행 (2–10회차 중앙값)", "fp": "메모리 사용량 (전체 프로세스)", "cpu": "유휴 CPU (30초)"},
            "### Notes 앱",
            "### Snippet Vault 앱",
            "### 측정 방법 및 한계\n- **단일 Intel Mac(`i5-10210U`, `x86_64`) 및 단일 OS 버전(`macOS 26.7.3`)**에서만 측정했으며 다른 머신과 직접 비교할 수 없습니다.\n- BaneLit `v0.9.0-beta.2`(`install.sh`), Tauri `2.13.1`, Electron `35.7.5`. 앱당 교차 순서 10회, 30초 유휴 CPU 측정, 원본 데이터 `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).",
        ),
        "README.es.md": (
            "## Benchmarks (macOS, Máquina Limpia)",
            {"metric": "Métrica", "bundle": "Tamaño del paquete .app", "first": "Primer arranque (Ejecución 1)", "repeat": "Arranque repetido (Mediana 2–10)", "fp": "Memoria (Todos los procesos)", "cpu": "CPU en reposo (30s)"},
            "### App Notes",
            "### Snippet Vault",
            "### Método y Límites\n- **Un solo Mac Intel (`i5-10210U`, `x86_64`) y una sola versión de OS (`macOS 26.7.3`)**: resultados no comparables con otras máquinas o sistemas.\n- BaneLit `v0.9.0-beta.2` (`install.sh`), Tauri `2.13.1`, Electron `35.7.5`; 10 ejecuciones alternadas por app, ventana idle de 30s, CSV `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).",
        ),
        "README.hi.md": (
            "## बेंचमार्क (macOS, क्लीन मशीन)",
            {"metric": "मीट्रिक", "bundle": ".app बंडल आकार", "first": "पहला लॉन्च (रन 1)", "repeat": "दोहराया लॉन्च (रन 2–10 माध्यिका)", "fp": "मेमोरी फुटप्रिंट (सभी प्रक्रियाएँ)", "cpu": "निष्क्रिय CPU (30s)"},
            "### Notes ऐप",
            "### Snippet Vault ऐप",
            "### विधि और सीमाएँ\n- **एक Intel Mac (`i5-10210U`, `x86_64`) और एक OS संस्करण (`macOS 26.7.3`)**: परिणाम अन्य मशीनों से तुलनीय नहीं हैं।\n- BaneLit `v0.9.0-beta.2` (`install.sh`), Tauri `2.13.1`, Electron `35.7.5`; प्रति ऐप 10 बारी-बारी रन, 30s निष्क्रिय CPU, CSV `bench/results/2026-12-15.csv` ([bench/REPORT.md](bench/REPORT.md)).",
        ),
    }

    for fname, (heading, lbls, h_notes, h_sv, limits) in readme_configs.items():
        block = f"""{heading}

{h_notes}

{build_table(notes_st, lbls)}

{h_sv}

{build_table(sv_st, lbls)}

![Bundle Size](bench/charts/size.svg)
![Cold Start](bench/charts/cold_start.svg)
![Memory Footprint](bench/charts/footprint.svg)
![Idle CPU](bench/charts/idle_cpu.svg)
![Snippet Vault Bundle Size](bench/charts/snippet_size.svg)
![Snippet Vault Cold Start](bench/charts/snippet_cold_start.svg)
![Snippet Vault Memory Footprint](bench/charts/snippet_footprint.svg)
![Snippet Vault Idle CPU](bench/charts/snippet_idle_cpu.svg)

{limits}
"""
        update_readme_section(os.path.join(ROOT, fname), block)
    print("Generated all charts, bench/REPORT.md, and all 6 README files from", CSV_PATH)


if __name__ == "__main__":
    main()
