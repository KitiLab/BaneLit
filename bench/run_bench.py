#!/usr/bin/env python3
import csv
import datetime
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
BANELIT_BIN = shutil.which("banelit") or os.path.expanduser("~/.banelit/bin/banelit")


def sh(cmd, cwd=ROOT):
    return subprocess.check_output(cmd, cwd=cwd, text=True).strip()


def preflight():
    batt = sh(["pmset", "-g", "batt"])
    if "AC Power" not in batt:
        raise RuntimeError(f"Preflight failed: not on AC power:\n{batt}")

    load1 = None
    for _ in range(48):
        up = sh(["uptime"])
        m = re.search(r"load averages?:\s*([0-9.]+)", up)
        if m:
            load1 = float(m.group(1))
            if load1 < 1.0:
                break
        time.sleep(5)
    if load1 is None or load1 >= 1.0:
        raise RuntimeError(f"Preflight failed: load average {load1} >= 1.0")

    therm = sh(["pmset", "-g", "therm"])
    if "No thermal warning" not in therm or "CPU_Speed_Limit \t= 100" not in therm:
        raise RuntimeError(f"Preflight failed: abnormal thermal state:\n{therm}")

    free_gb = shutil.disk_usage(ROOT).free / (1024 ** 3)
    if free_gb < 2.0:
        raise RuntimeError(f"Preflight failed: low disk space ({free_gb:.1f} GB)")

    apps_out = sh([
        "osascript", "-e",
        'tell application "System Events" to get name of (processes where background only is false)'
    ])
    allowed = {"Finder", "ghostty", "Terminal", "iTerm2", "Warp", "Alacritty"}
    running = [a.strip() for a in apps_out.split(",") if a.strip()]
    extra = [a for a in running if a not in allowed]
    if extra:
        raise RuntimeError(f"Preflight failed: other user apps running: {extra}")

    print("=== PREFLIGHT PASSED ===")
    print("AC Power:", batt.splitlines()[0])
    print("Uptime:", sh(["uptime"]))
    print("CPU:", sh(["sysctl", "-n", "machdep.cpu.brand_string"]), f"({platform.machine()})")
    print("macOS:", sh(["sw_vers", "-productVersion"]), sh(["sw_vers", "-buildVersion"]))
    print(f"Free disk: {free_gb:.1f} GB")
    print("Running GUI apps:", ", ".join(running))
    print("BaneLit:", sh([BANELIT_BIN, "version"]))


def dir_size_bytes(path):
    if os.path.isfile(path):
        return os.path.getsize(path)
    total = 0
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


def build_banelit_bundle(app_name, html_rel, bundle_id):
    app_dir = os.path.join(BUNDLES_DIR, f"{app_name}.app")
    macos = os.path.join(app_dir, "Contents/MacOS")
    os.makedirs(macos, exist_ok=True)
    exe = os.path.join(macos, app_name)
    subprocess.check_call([BANELIT_BIN, "build", html_rel, "-o", exe], cwd=ROOT)
    with open(os.path.join(app_dir, "Contents/Info.plist"), "w") as f:
        f.write(make_info_plist(app_name, app_name, bundle_id))
    return app_dir, [exe], {"BANELIT_BENCH_STARTUP": "1"}, False


def build_tauri_bundle(app_name, bin_rel, bundle_id):
    app_dir = os.path.join(BUNDLES_DIR, f"{app_name}.app")
    macos = os.path.join(app_dir, "Contents/MacOS")
    os.makedirs(macos, exist_ok=True)
    exe = os.path.join(macos, app_name)
    shutil.copy2(os.path.join(ROOT, bin_rel), exe)
    with open(os.path.join(app_dir, "Contents/Info.plist"), "w") as f:
        f.write(make_info_plist(app_name, app_name, bundle_id))
    return app_dir, [exe], {"BENCH_STARTUP": "1"}, True


def build_electron_bundle(app_name, src_rel):
    el_src_app = os.path.join(ROOT, "bench/electron-notes/node_modules/electron/dist/Electron.app")
    app_dir = os.path.join(BUNDLES_DIR, f"{app_name}.app")
    shutil.copytree(el_src_app, app_dir, symlinks=True)
    res_app = os.path.join(app_dir, "Contents/Resources/app")
    os.makedirs(res_app, exist_ok=True)
    src_dir = os.path.join(ROOT, src_rel)
    for fn in ["index.html", "main.js", "preload.js", "package.json"]:
        shutil.copy2(os.path.join(src_dir, fn), os.path.join(res_app, fn))
    exe = os.path.join(app_dir, "Contents/MacOS/Electron")
    return app_dir, [exe], {"BENCH_STARTUP": "1"}, False


def build_all_bundles():
    if os.path.exists(BUNDLES_DIR):
        shutil.rmtree(BUNDLES_DIR)
    os.makedirs(BUNDLES_DIR, exist_ok=True)
    return {
        "notes": {
            "BaneLit": build_banelit_bundle("BaneLitNotes", "apps/notes/index.html", "com.banelit.notes"),
            "Tauri v2": build_tauri_bundle("TauriNotes", "bench/tauri-notes/src-tauri/target/release/tauri-notes", "com.banelit.taurinotes"),
            "Electron": build_electron_bundle("ElectronNotes", "bench/electron-notes"),
        },
        "snippet-vault": {
            "BaneLit": build_banelit_bundle("BaneLitSnippetVault", "apps/snippet-vault/index.html", "com.banelit.snippetvault"),
            "Tauri v2": build_tauri_bundle("TauriSnippetVault", "bench/tauri-snippet-vault/src-tauri/target/release/tauri-snippet-vault", "com.banelit.taurisnippetvault"),
            "Electron": build_electron_bundle("ElectronSnippetVault", "bench/electron-snippet-vault"),
        },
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


def total_footprint_mb(root_pid, baseline_wk=None):
    pids = all_pids(root_pid, baseline_wk)
    details = []
    for p in pids:
        comm = subprocess.run(["ps", "-p", str(p), "-o", "comm="], capture_output=True, text=True).stdout.strip()
        details.append((p, os.path.basename(comm), parse_footprint_mb(p)))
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


def run_single(name, cmd, env_extra, include_webkit, idle_s=30.0, print_procs=False):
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
    if ext_ms is None:
        proc.kill()
        proc.wait()
        raise RuntimeError(f"{name} exited without emitting NOTES_VISIBLE")

    time.sleep(3.0)
    fp, proc_details = total_footprint_mb(proc.pid, baseline_wk)
    cpu0 = total_cputime_s(proc.pid, baseline_wk)
    time.sleep(idle_s)
    cpu1 = total_cputime_s(proc.pid, baseline_wk)
    idle_pct = max(0.0, (cpu1 - cpu0) / idle_s * 100.0)

    proc.terminate()
    try:
        proc.wait(timeout=3)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()

    if print_procs:
        print(f"  [{name}] processes ({len(proc_details)}):", flush=True)
        for p, comm, mb in proc_details:
            print(f"    pid={p} comm={comm} footprint={mb:.1f}MB", flush=True)

    return ext_ms, fp, idle_pct, len(proc_details)


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    idle_s = float(sys.argv[2]) if len(sys.argv) > 2 else 30.0
    pause_s = float(sys.argv[3]) if len(sys.argv) > 3 else 2.0

    preflight()
    all_apps = build_all_bundles()
    names = ["BaneLit", "Tauri v2", "Electron"]
    today = datetime.date.today().isoformat()
    out_csv = os.path.join(ROOT, f"bench/results/{today}.csv")
    os.makedirs(os.path.dirname(out_csv), exist_ok=True)

    fieldnames = ["app", "framework", "run", "bundle_mb", "startup_ms", "footprint_mb", "idle_cpu_pct", "process_count"]
    with open(out_csv, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fieldnames)
        w.writeheader()
        f.flush()
        for app_key, apps in all_apps.items():
            sizes_mb = {k: dir_size_bytes(apps[k][0]) / (1024 * 1024) for k in names}
            print(f"\n=== {app_key} bundle sizes (MB): " + str({k: round(v, 2) for k, v in sizes_mb.items()}) + " ===", flush=True)
            for r in range(runs):
                order = names[r % 3 :] + names[: r % 3]
                print(f"--- {app_key} Run {r+1}/{runs} ({' -> '.join(order)}) ---", flush=True)
                for k in order:
                    _, cmd, env_extra, inc_wk = apps[k]
                    ms, fp, cpu, nprocs = run_single(f"{app_key}/{k}", cmd, env_extra, inc_wk, idle_s=idle_s, print_procs=(r == 0))
                    print(f"  [{k}] startup={ms:.2f}ms footprint={fp:.1f}MB idle_cpu={cpu:.2f}% procs={nprocs}", flush=True)
                    w.writerow({
                        "app": app_key,
                        "framework": k,
                        "run": r + 1,
                        "bundle_mb": f"{sizes_mb[k]:.4f}",
                        "startup_ms": f"{ms:.2f}",
                        "footprint_mb": f"{fp:.2f}",
                        "idle_cpu_pct": f"{cpu:.2f}",
                        "process_count": nprocs,
                    })
                    f.flush()
                    time.sleep(pause_s)
    print(f"\nSaved raw results to {out_csv}", flush=True)

    bench_rows_out = sh([BANELIT_BIN, "bench-rows", "10000"])
    print("\n=== 10,000-row scroll (BaneLit) ===\n" + bench_rows_out, flush=True)
    with open(os.path.join(ROOT, f"bench/results/{today}-scroll.txt"), "w") as f:
        f.write(bench_rows_out + "\n")

    shutil.rmtree(BUNDLES_DIR, ignore_errors=True)


if __name__ == "__main__":
    main()
