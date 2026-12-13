#!/usr/bin/env python3
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUNDLES_DIR = "/tmp/banelit_bench_bundles"


def sh(cmd, cwd=ROOT):
    return subprocess.check_output(cmd, cwd=cwd, text=True).strip()


def dir_size_bytes(path):
    total = 0
    if os.path.isfile(path):
        return os.path.getsize(path)
    for dp, _, fns in os.walk(path):
        for fn in fns:
            fp = os.path.join(dp, fn)
            if not os.path.islink(fp):
                total += os.path.getsize(fp)
    return total


def make_info_plist(name, exe, bundle_id):
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>{exe}</string>
  <key>CFBundleIdentifier</key><string>{bundle_id}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
</dict></plist>
"""


def build_app_bundles():
    if os.path.exists(BUNDLES_DIR):
        shutil.rmtree(BUNDLES_DIR)
    os.makedirs(BUNDLES_DIR, exist_ok=True)

    # 1. BaneLitNotes.app
    bl_app = os.path.join(BUNDLES_DIR, "BaneLitNotes.app")
    bl_macos = os.path.join(bl_app, "Contents/MacOS")
    os.makedirs(bl_macos, exist_ok=True)
    bl_exe = os.path.join(bl_macos, "BaneLitNotes")
    subprocess.check_call(
        ["go", "run", "-C", "tools", "./cmd/banelit", "build", "apps/notes/index.html", "-o", bl_exe],
        cwd=ROOT,
    )
    with open(os.path.join(bl_app, "Contents/Info.plist"), "w") as f:
        f.write(make_info_plist("BaneLitNotes", "BaneLitNotes", "com.banelit.notes"))

    # 2. TauriNotes.app
    ta_app = os.path.join(BUNDLES_DIR, "TauriNotes.app")
    ta_macos = os.path.join(ta_app, "Contents/MacOS")
    os.makedirs(ta_macos, exist_ok=True)
    ta_src = os.path.join(ROOT, "bench/tauri-notes/src-tauri/target/release/tauri-notes")
    ta_exe = os.path.join(ta_macos, "TauriNotes")
    shutil.copy2(ta_src, ta_exe)
    with open(os.path.join(ta_app, "Contents/Info.plist"), "w") as f:
        f.write(make_info_plist("TauriNotes", "TauriNotes", "com.banelit.taurinotes"))

    # 3. ElectronNotes.app
    el_src_app = os.path.join(ROOT, "bench/electron-notes/node_modules/electron/dist/Electron.app")
    el_app = os.path.join(BUNDLES_DIR, "ElectronNotes.app")
    shutil.copytree(el_src_app, el_app, symlinks=True)
    el_res_app = os.path.join(el_app, "Contents/Resources/app")
    os.makedirs(el_res_app, exist_ok=True)
    el_dir = os.path.join(ROOT, "bench/electron-notes")
    for fn in ["index.html", "main.js", "preload.js", "package.json"]:
        shutil.copy2(os.path.join(el_dir, fn), os.path.join(el_res_app, fn))
    el_exe = os.path.join(el_app, "Contents/MacOS/Electron")

    return {
        "BaneLit": (bl_app, [bl_exe], {"BANELIT_BENCH_STARTUP": "1"}, False),
        "Tauri v2": (ta_app, [ta_exe], {"BENCH_STARTUP": "1"}, True),
        "Electron": (el_app, [el_exe], {"BENCH_STARTUP": "1"}, False),
    }


def webkit_pids():
    wk = subprocess.run(["pgrep", "-f", "com.apple.WebKit"], capture_output=True, text=True).stdout
    return {int(l.strip()) for l in wk.splitlines() if l.strip().isdigit()}


def all_pids(root_pid, baseline_wk=None):
    out = subprocess.run(["pgrep", "-P", str(root_pid)], capture_output=True, text=True).stdout
    pids = [root_pid]
    for line in out.splitlines():
        line = line.strip()
        if line.isdigit():
            pids.extend(all_pids(int(line), None))
    if baseline_wk is not None:
        pids.extend(sorted(webkit_pids() - baseline_wk))
    return sorted(set(pids))


def parse_footprint_mb(pid):
    out = subprocess.run(["footprint", str(pid)], capture_output=True, text=True).stdout
    m = re.search(r"Footprint:\s*([0-9.]+)\s*(MB|KB|GB|B)", out)
    if not m:
        return 0.0
    val = float(m.group(1))
    unit = m.group(2)
    if unit == "GB":
        return val * 1024.0
    if unit == "MB":
        return val
    if unit == "KB":
        return val / 1024.0
    return val / (1024.0 * 1024.0)


def proc_comm(pid):
    return subprocess.run(["ps", "-p", str(pid), "-o", "comm="], capture_output=True, text=True).stdout.strip()


def total_footprint_mb(root_pid, baseline_wk=None):
    details = []
    for p in all_pids(root_pid, baseline_wk):
        details.append((p, os.path.basename(proc_comm(p)), parse_footprint_mb(p)))
    return sum(d[2] for d in details), details


def parse_cputime_s(s):
    parts = s.strip().split(":")
    if len(parts) == 2:
        return int(parts[0]) * 60 + float(parts[1])
    if len(parts) == 3:
        return int(parts[0]) * 3600 + int(parts[1]) * 60 + float(parts[2])
    return 0.0


def total_cputime_s(root_pid, baseline_wk=None):
    pids = all_pids(root_pid, baseline_wk)
    if not pids:
        return 0.0
    out = subprocess.run(
        ["ps", "-p", ",".join(str(p) for p in pids), "-o", "cputime="],
        capture_output=True,
        text=True,
    ).stdout
    return sum(parse_cputime_s(line) for line in out.splitlines() if line.strip())


def run_single(name, cmd, env_extra, include_webkit, print_procs=False):
    baseline_wk = webkit_pids() if include_webkit else None
    env = os.environ.copy()
    env.update(env_extra)

    t0_ns = time.perf_counter_ns()
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env=env, text=True)
    ext_ms = None
    while True:
        line = proc.stderr.readline()
        if not line:
            break
        if "NOTES_VISIBLE" in line:
            ext_ms = (time.perf_counter_ns() - t0_ns) / 1e6
            break

    time.sleep(3.0)
    fp, proc_details = total_footprint_mb(proc.pid, baseline_wk)
    cpu0 = total_cputime_s(proc.pid, baseline_wk)
    time.sleep(5.0)
    cpu1 = total_cputime_s(proc.pid, baseline_wk)
    idle_pct = max(0.0, (cpu1 - cpu0) / 5.0 * 100.0)

    proc.terminate()
    try:
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()

    if print_procs:
        print(f"  [{name}] processes included in footprint ({len(proc_details)}):", flush=True)
        for p, comm, mb in proc_details:
            print(f"    pid={p} comm={comm} footprint={mb:.1f}MB", flush=True)

    return ext_ms, fp, idle_pct


def summarize(vals):
    s = sorted(vals)
    return statistics.median(s), s[0], s[-1]


def write_svg(path, title, unit, items, meta_lines):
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
        lines.append(
            f'<rect x="{bx:.1f}" y="{by:.1f}" width="{bar_w:.1f}" height="{bh:.1f}" rx="4" fill="{color}"/>'
        )
        lines.append(
            f'<text x="{cx:.1f}" y="{by - 16 if spread else by - 6:.1f}" text-anchor="middle" font-family="ui-monospace, monospace" font-size="12" font-weight="600" fill="#1a202c">{val:.2f} {unit}</text>'
        )
        if spread:
            lines.append(
                f'<text x="{cx:.1f}" y="{by - 4:.1f}" text-anchor="middle" font-family="ui-monospace, monospace" font-size="10" fill="#4a5568">{spread}</text>'
            )
        lines.append(
            f'<text x="{cx:.1f}" y="{margin_t + plot_h + 20}" text-anchor="middle" font-family="system-ui, -apple-system, sans-serif" font-size="13" font-weight="600" fill="#2d3748">{label}</text>'
        )

    fy = h - 62
    for idx, mline in enumerate(meta_lines):
        lines.append(
            f'<text x="20" y="{fy + idx * 16}" font-family="system-ui, -apple-system, sans-serif" font-size="11" fill="#718096">{mline}</text>'
        )
    lines.append("</svg>")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    apps = build_app_bundles()
    names = ["BaneLit", "Tauri v2", "Electron"]

    sizes_mb = {name: dir_size_bytes(apps[name][0]) / (1024 * 1024) for name in names}
    print("App Bundle Sizes (MB):", {k: round(v, 2) for k, v in sizes_mb.items()}, flush=True)

    results = {name: {"start": [], "fp": [], "cpu": []} for name in names}
    for r in range(runs):
        order = names[r % 3 :] + names[: r % 3]
        print(f"\n--- Run {r+1}/{runs} (order: {' -> '.join(order)}) ---", flush=True)
        for name in order:
            _, cmd, env_extra, inc_wk = apps[name]
            ms, fp, cpu = run_single(name, cmd, env_extra, inc_wk, print_procs=(r == 0))
            results[name]["start"].append(ms)
            results[name]["fp"].append(fp)
            results[name]["cpu"].append(cpu)
            print(f"  [{name}] startup={ms:.2f}ms footprint={fp:.1f}MB idle_cpu={cpu:.2f}%", flush=True)

    cpu_brand = sh(["sysctl", "-n", "machdep.cpu.brand_string"])
    os_ver = sh(["sw_vers", "-productVersion"])
    meta = [
        "Versions: BaneLit 0.1.0 (Rust 1.100.1) | Tauri 2 (WKWebView) | Electron 35.7.5 (Chromium)",
        f"Machine: {cpu_brand} | macOS {os_ver} ({platform.machine()}) | 1280x720 .app bundles",
        f"Method: external Popen->NOTES_VISIBLE, alternating order, {runs} runs (repeats 2..{runs} median [min..max])",
    ]
    colors = {"BaneLit": "#2b6cb0", "Tauri v2": "#dd6b20", "Electron": "#718096"}
    charts_dir = os.path.join(ROOT, "bench/charts")

    write_svg(
        os.path.join(charts_dir, "size.svg"),
        ".app Bundle Size",
        "MB",
        [(k, sizes_mb[k], sizes_mb[k], sizes_mb[k], colors[k]) for k in names],
        meta,
    )
    write_svg(
        os.path.join(charts_dir, "footprint.svg"),
        "Memory Footprint (All Processes)",
        "MB",
        [(k, *summarize(results[k]["fp"]), colors[k]) for k in names],
        meta,
    )
    write_svg(
        os.path.join(charts_dir, "cold_start.svg"),
        "Window Cold Start (Repeat Launches, External Start to Notes Visible)",
        "ms",
        [(k, *summarize(results[k]["start"][1:] if runs > 1 else results[k]["start"]), colors[k]) for k in names],
        meta,
    )
    write_svg(
        os.path.join(charts_dir, "idle_cpu.svg"),
        "Idle CPU (5s Settled Window)",
        "%",
        [(k, *summarize(results[k]["cpu"]), colors[k]) for k in names],
        meta,
    )

    print("\n=== SUMMARY ===")
    for k in names:
        s1 = results[k]["start"][0]
        rm, rlo, rhi = summarize(results[k]["start"][1:] if runs > 1 else results[k]["start"])
        fm, flo, fhi = summarize(results[k]["fp"])
        cm, clo, chi = summarize(results[k]["cpu"])
        print(
            f"{k:10s} | bundle={sizes_mb[k]:.2f}MB | first={s1:.2f}ms | repeat={rm:.2f}ms [{rlo:.2f}..{rhi:.2f}] | footprint={fm:.1f}MB [{flo:.1f}..{fhi:.1f}] | idle_cpu={cm:.2f}% [{clo:.2f}..{chi:.2f}]"
        )

    shutil.rmtree(BUNDLES_DIR, ignore_errors=True)


if __name__ == "__main__":
    main()
