mod updater;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use banelit_core::css::{InteractionState, cascade, matched_rules, parse_css};
use banelit_core::dom::NodeKind;
use banelit_core::fx::Fx;
use banelit_core::host::NativeHost;
use banelit_core::html::parse_html;
use banelit_layout::{FixedMeasurer, dump_layout, layout_document};
use banelit_raster::render_html;
use banelit_shell::{BaneLitApp, load_events, run_window};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        if let Some((html, modules, extra_fonts, sys_fb)) = read_embedded_app() {
            let storage_path = env::current_exe()
                .unwrap_or_else(|_| PathBuf::from("app"))
                .with_extension("storage.tsv");
            let perms = banelit_core::permissions::PermissionPolicy::packaged_app();
            let mut app = BaneLitApp::from_html_with_modules(
                "embedded.html",
                &html,
                storage_path,
                1280,
                720,
                Box::new(NativeHost::default()),
                perms,
                &modules,
            )
            .unwrap_or_else(|d| {
                eprintln!("{d}");
                process::exit(1);
            });
            if let Err(e) = app.add_fonts(extra_fonts, sys_fb) {
                eprintln!("{e}");
                process::exit(1);
            }
            if let Err(e) = run_window(app, "BaneLit", None) {
                eprintln!("{e}");
                process::exit(1);
            }
            return;
        }
        usage();
    }
    match args[1].as_str() {
        "layout" => cmd_layout(&args[2..]),
        "render" => cmd_render(&args[2..]),
        "run" => cmd_run(&args[2..]),
        "check" => cmd_check(&args[2..]),
        "inspect" => cmd_inspect(&args[2..]),
        "test" => cmd_test(&args[2..]),
        "shoot" => cmd_shoot(&args[2..]),
        "replay" => cmd_replay(&args[2..]),
        "update" => cmd_update(&args[2..]),
        "bench-rows" => cmd_bench_rows(&args[2..]),
        "--version" => println!("banelit {}", env!("CARGO_PKG_VERSION")),
        _ => usage(),
    }
}

fn usage() -> ! {
    eprintln!("usage:");
    eprintln!("  banelit layout <file.html> [width] [height]");
    eprintln!("  banelit render <file.html> -o <out.png> [--width W] [--height H]");
    eprintln!(
        "  banelit run <app.html> [--record <trace>] [--replay <trace>] [--headless] [-o <out.png>]"
    );
    eprintln!("  banelit check <file.html|dir>...");
    eprintln!("  banelit inspect <file.html>");
    eprintln!(
        "  banelit test <file.html> [--click-role R --click-label L] [--type-role R --type-label L --text T] [--expect-role R --expect-label L]"
    );
    eprintln!(
        "  banelit shoot <app.html> [--steps <steps.json>] [-o <dir>] [--width W] [--height H]"
    );
    eprintln!("  banelit replay <file.html> <trace.log>");
    eprintln!("  banelit update --version <v> --payload <bin> --sig <hex64> --target <bin>");
    eprintln!("  banelit bench-rows [N]");
    process::exit(2);
}

fn cmd_layout(args: &[String]) {
    if args.is_empty() {
        usage();
    }
    let path = &args[0];
    let w: i32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(800);
    let h: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(600);

    let src = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("error reading {path}: {e}");
        process::exit(1);
    });

    let doc = parse_html(path, &src).unwrap_or_else(|d| {
        eprintln!("{d}");
        process::exit(1);
    });

    let mut sheets = Vec::new();
    for sb in &doc.styles {
        sheets.push(parse_css(path, &sb.css, sb.start_line).unwrap_or_else(|d| {
            eprintln!("{d}");
            process::exit(1);
        }));
    }

    let styles = cascade(&doc, &sheets, &InteractionState::default());
    let measurer = FixedMeasurer;
    if let Some(root) = layout_document(&doc, &styles, Fx::from_int(w), Fx::from_int(h), &measurer)
    {
        print!("{}", dump_layout(&root));
    }
}

fn cmd_render(args: &[String]) {
    let mut input: Option<&str> = None;
    let mut output: Option<&str> = None;
    let mut width: u32 = 800;
    let mut height: u32 = 600;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                i += 1;
                output = args.get(i).map(String::as_str);
            }
            "--width" => {
                i += 1;
                width = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(800);
            }
            "--height" => {
                i += 1;
                height = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(600);
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s),
            _ => usage(),
        }
        i += 1;
    }

    let (Some(in_path), Some(out_path)) = (input, output) else {
        usage();
    };
    let src = fs::read_to_string(in_path).unwrap_or_else(|e| {
        eprintln!("error reading {in_path}: {e}");
        process::exit(1);
    });

    let fb = render_html(in_path, &src, width, height).unwrap_or_else(|d| {
        eprintln!("{d}");
        process::exit(1);
    });
    fb.write_png(Path::new(out_path)).unwrap_or_else(|e| {
        eprintln!("error writing {out_path}: {e}");
        process::exit(1);
    });
}

fn cmd_run(args: &[String]) {
    let mut input: Option<&str> = None;
    let mut record: Option<PathBuf> = None;
    let mut replay: Option<PathBuf> = None;
    let mut headless = false;
    let mut out_png: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--record" => {
                i += 1;
                record = args.get(i).map(PathBuf::from);
            }
            "--replay" => {
                i += 1;
                replay = args.get(i).map(PathBuf::from);
            }
            "--headless" => headless = true,
            "-o" => {
                i += 1;
                out_png = args.get(i).map(PathBuf::from);
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s),
            _ => usage(),
        }
        i += 1;
    }

    let Some(in_path) = input else {
        usage();
    };
    let src = fs::read_to_string(in_path).unwrap_or_else(|e| {
        eprintln!("error reading {in_path}: {e}");
        process::exit(1);
    });
    let storage_path = Path::new(in_path).with_extension("storage.tsv");
    let mut app = BaneLitApp::from_html(
        in_path,
        &src,
        storage_path,
        1280,
        720,
        Box::new(NativeHost::default()),
    )
    .unwrap_or_else(|d| {
        eprintln!("{d}");
        process::exit(1);
    });
    let (env_fonts, env_sys_fb) = load_env_fonts();
    if let Err(e) = app.add_fonts(env_fonts, env_sys_fb) {
        eprintln!("{e}");
        process::exit(1);
    }

    if let Some(rp) = replay {
        let events = load_events(&rp).unwrap_or_else(|e| {
            eprintln!("error reading replay {rp:?}: {e}");
            process::exit(1);
        });
        for ev in events {
            app.handle_event(ev);
        }
        app.render_if_needed();
    }

    if headless {
        app.render_if_needed();
        if let Some(out) = out_png {
            app.fb.write_png(&out).unwrap_or_else(|e| {
                eprintln!("error writing {out:?}: {e}");
                process::exit(1);
            });
        }
        return;
    }

    if let Err(e) = run_window(app, "BaneLit", record) {
        eprintln!("{e}");
        process::exit(1);
    }
}

fn load_env_fonts() -> (Vec<Vec<u8>>, bool) {
    let mut out = Vec::new();
    if let Ok(paths) = env::var("BANELIT_FONT_FILES") {
        for p in env::split_paths(&paths) {
            if !p.as_os_str().is_empty() {
                match fs::read(&p) {
                    Ok(bytes) => out.push(bytes),
                    Err(e) => {
                        eprintln!("error reading font file {}: {e}", p.display());
                        process::exit(1);
                    }
                }
            }
        }
    }
    let sys_fb = env::var_os("BANELIT_SYSTEM_FALLBACK").is_some();
    (out, sys_fb)
}

#[allow(clippy::type_complexity)]
fn read_embedded_app() -> Option<(String, Vec<(String, String)>, Vec<Vec<u8>>, bool)> {
    use std::io::{Read, Seek, SeekFrom};
    let exe = env::current_exe().ok()?;
    let mut f = fs::File::open(exe).ok()?;
    let file_len = f.metadata().ok()?.len();
    if file_len < 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16)).ok()?;
    let mut footer = [0u8; 16];
    f.read_exact(&mut footer).ok()?;
    if &footer[8..] == b"BANELIT!" {
        let len = u64::from_le_bytes(footer[..8].try_into().ok()?);
        if len + 16 > file_len {
            return None;
        }
        f.seek(SeekFrom::End(-(16 + len as i64))).ok()?;
        let mut buf = vec![0u8; len as usize];
        f.read_exact(&mut buf).ok()?;
        return Some((String::from_utf8(buf).ok()?, Vec::new(), Vec::new(), false));
    }
    if &footer[8..] == b"BLPKG01!" && file_len >= 24 {
        f.seek(SeekFrom::End(-24)).ok()?;
        let mut hdr = [0u8; 24];
        f.read_exact(&mut hdr).ok()?;
        let html_len = u64::from_le_bytes(hdr[0..8].try_into().ok()?);
        let mods_len = u64::from_le_bytes(hdr[8..16].try_into().ok()?);
        let total = 24u64.checked_add(html_len)?.checked_add(mods_len)?;
        if total > file_len {
            return None;
        }
        f.seek(SeekFrom::End(-(total as i64))).ok()?;
        let mut html_buf = vec![0u8; html_len as usize];
        f.read_exact(&mut html_buf).ok()?;
        let mut mods_buf = vec![0u8; mods_len as usize];
        f.read_exact(&mut mods_buf).ok()?;
        let html = String::from_utf8(html_buf).ok()?;
        let mods = decode_modules_blob(&mods_buf)?;
        return Some((html, mods, Vec::new(), false));
    }
    if &footer[8..] == b"BLPKG02!" && file_len >= 36 {
        f.seek(SeekFrom::End(-36)).ok()?;
        let mut hdr = [0u8; 36];
        f.read_exact(&mut hdr).ok()?;
        let flags = u32::from_le_bytes(hdr[0..4].try_into().ok()?);
        let html_len = u64::from_le_bytes(hdr[4..12].try_into().ok()?);
        let mods_len = u64::from_le_bytes(hdr[12..20].try_into().ok()?);
        let fonts_len = u64::from_le_bytes(hdr[20..28].try_into().ok()?);
        let total = 36u64
            .checked_add(html_len)?
            .checked_add(mods_len)?
            .checked_add(fonts_len)?;
        if total > file_len {
            return None;
        }
        f.seek(SeekFrom::End(-(total as i64))).ok()?;
        let mut html_buf = vec![0u8; html_len as usize];
        f.read_exact(&mut html_buf).ok()?;
        let mut mods_buf = vec![0u8; mods_len as usize];
        f.read_exact(&mut mods_buf).ok()?;
        let mut fonts_buf = vec![0u8; fonts_len as usize];
        f.read_exact(&mut fonts_buf).ok()?;
        let html = String::from_utf8(html_buf).ok()?;
        let mods = if mods_buf.is_empty() {
            Vec::new()
        } else {
            decode_modules_blob(&mods_buf)?
        };
        let fonts = if fonts_buf.is_empty() {
            Vec::new()
        } else {
            decode_fonts_blob(&fonts_buf)?
        };
        return Some((html, mods, fonts, (flags & 1) != 0));
    }
    None
}

fn decode_fonts_blob(buf: &[u8]) -> Option<Vec<Vec<u8>>> {
    if buf.len() < 4 {
        return None;
    }
    let count = u32::from_le_bytes(buf[0..4].try_into().ok()?) as usize;
    let mut pos = 4usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let flen = u32::from_le_bytes(buf.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        let bytes = buf.get(pos..pos + flen)?.to_vec();
        pos += flen;
        out.push(bytes);
    }
    Some(out)
}

fn decode_modules_blob(buf: &[u8]) -> Option<Vec<(String, String)>> {
    if buf.len() < 4 {
        return None;
    }
    let count = u32::from_le_bytes(buf[0..4].try_into().ok()?) as usize;
    let mut pos = 4usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let nlen = u32::from_le_bytes(buf.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        let name = String::from_utf8(buf.get(pos..pos + nlen)?.to_vec()).ok()?;
        pos += nlen;
        let clen = u32::from_le_bytes(buf.get(pos..pos + 4)?.try_into().ok()?) as usize;
        pos += 4;
        let code = String::from_utf8(buf.get(pos..pos + clen)?.to_vec()).ok()?;
        pos += clen;
        out.push((name, code));
    }
    Some(out)
}

fn cmd_inspect(args: &[String]) {
    let Some(path) = args.first() else {
        usage();
    };
    let json_mode = args.iter().any(|a| a == "--json");
    let src = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("error reading {path}: {e}");
        process::exit(1);
    });
    if json_mode {
        let storage = std::env::temp_dir().join("banelit_inspect.storage.tsv");
        let app = BaneLitApp::from_html(
            path,
            &src,
            storage,
            1280,
            720,
            Box::new(NativeHost::default()),
        )
        .unwrap_or_else(|d| {
            eprint!("{}", d.format_with_source(&src));
            process::exit(1);
        });
        println!("{}", app.inspect_json());
        return;
    }
    let doc = parse_html(path, &src).unwrap_or_else(|d| {
        eprint!("{}", d.format_with_source(&src));
        process::exit(1);
    });
    let mut sheets = Vec::new();
    for sb in &doc.styles {
        sheets.push(parse_css(path, &sb.css, sb.start_line).unwrap_or_else(|d| {
            eprint!("{}", d.format_with_source(&src));
            process::exit(1);
        }));
    }
    let state = InteractionState::default();
    let styles = cascade(&doc, &sheets, &state);
    println!("=== MATCHED RULES ===");
    for (idx, node) in doc.nodes.iter().enumerate() {
        if let NodeKind::Element(el) = &node.kind {
            let mut label = el.tag.clone();
            if let Some(id) = &el.id {
                label.push('#');
                label.push_str(id);
            }
            for c in &el.classes {
                label.push('.');
                label.push_str(c);
            }
            let rules = matched_rules(&doc, banelit_core::dom::NodeId(idx), &sheets, &state);
            let joined: Vec<String> = rules
                .into_iter()
                .map(|(sel, sp)| format!("{sel} ({},{},{})", sp.0, sp.1, sp.2))
                .collect();
            println!("  <{label}> => [{}]", joined.join(", "));
        }
    }
    println!("=== LAYOUT ===");
    if let Some(root) = layout_document(
        &doc,
        &styles,
        Fx::from_int(1280),
        Fx::from_int(720),
        &FixedMeasurer,
    ) {
        print!("{}", dump_layout(&root));
    }
    println!("=== ACCESSIBILITY ===");
    if let Some(a11y) = banelit_core::a11y::build_a11y_tree(&doc) {
        print_a11y(&a11y, 0);
    }
}

fn print_a11y(n: &banelit_core::a11y::A11yNode, depth: usize) {
    let indent = "  ".repeat(depth);
    println!(
        "{indent}role={} label={:?} disabled={}",
        n.role, n.label, n.disabled
    );
    for c in &n.children {
        print_a11y(c, depth + 1);
    }
}

fn count_boxes(b: &banelit_layout::LayoutBox) -> usize {
    1 + b.children.iter().map(count_boxes).sum::<usize>()
}

fn collect_html_files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        out.push(path.to_path_buf());
    } else if path.is_dir()
        && let Ok(entries) = fs::read_dir(path)
    {
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                collect_html_files(&p, out);
            } else if p.extension().and_then(|s| s.to_str()) == Some("html") {
                out.push(p);
            }
        }
    }
}

fn cmd_check(args: &[String]) {
    if args.is_empty() {
        usage();
    }
    let mut files = Vec::new();
    for arg in args {
        collect_html_files(Path::new(arg), &mut files);
    }
    if files.is_empty() {
        eprintln!("no HTML files found");
        process::exit(1);
    }
    let mut passed = 0usize;
    let mut failed = 0usize;
    for path in &files {
        let pstr = path.to_string_lossy();
        let Ok(src) = fs::read_to_string(path) else {
            eprintln!("FAIL {pstr}: cannot read file");
            failed += 1;
            continue;
        };
        let doc = match parse_html(&pstr, &src) {
            Ok(d) => d,
            Err(diag) => {
                eprint!("FAIL {pstr}\n{}", diag.format_with_source(&src));
                failed += 1;
                continue;
            }
        };
        let mut rule_count = 0usize;
        let mut css_err = false;
        for sb in &doc.styles {
            match parse_css(&pstr, &sb.css, sb.start_line) {
                Ok(sh) => rule_count += sh.rules.len(),
                Err(diag) => {
                    eprint!("FAIL {pstr}\n{}", diag.format_with_source(&src));
                    css_err = true;
                    break;
                }
            }
        }
        if css_err {
            failed += 1;
            continue;
        }
        println!(
            "PASS {pstr} (nodes={}, style_rules={}, scripts={})",
            doc.nodes.len(),
            rule_count,
            doc.scripts.len()
        );
        passed += 1;
    }
    println!("check summary: {passed} passed, {failed} failed");
    if failed > 0 {
        process::exit(1);
    }
}

fn cmd_test(args: &[String]) {
    let Some(path) = args.first() else {
        usage();
    };
    let src = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("error reading {path}: {e}");
        process::exit(1);
    });
    let storage = env::temp_dir().join("banelit_test_storage.tsv");
    let _ = fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        path,
        &src,
        storage,
        1280,
        720,
        Box::new(NativeHost::default()),
    )
    .unwrap_or_else(|d| {
        eprint!("{}", d.format_with_source(&src));
        process::exit(1);
    });
    app.render_if_needed();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--click-role" => {
                let role = args.get(i + 1).map(String::as_str).unwrap_or("");
                let label = if args.get(i + 2).map(String::as_str) == Some("--click-label") {
                    i += 3;
                    args.get(i).map(String::as_str).unwrap_or("")
                } else {
                    i += 1;
                    ""
                };
                if !app.click_by_role_and_label(role, label) {
                    eprintln!("FAIL: could not click role={role:?} label={label:?}");
                    process::exit(1);
                }
            }
            "--type-role" => {
                let role = args.get(i + 1).map(String::as_str).unwrap_or("");
                i += 2;
                let mut label = "";
                if args.get(i).map(String::as_str) == Some("--type-label") {
                    label = args.get(i + 1).map(String::as_str).unwrap_or("");
                    i += 2;
                }
                let text = if args.get(i).map(String::as_str) == Some("--text") {
                    let t = args.get(i + 1).map(String::as_str).unwrap_or("");
                    i += 1;
                    t
                } else {
                    ""
                };
                if !app.type_by_role_and_label(role, label, text) {
                    eprintln!("FAIL: could not type into role={role:?} label={label:?}");
                    process::exit(1);
                }
            }
            "--expect-role" => {
                let role = args.get(i + 1).map(String::as_str).unwrap_or("");
                let label = if args.get(i + 2).map(String::as_str) == Some("--expect-label") {
                    i += 3;
                    args.get(i).map(String::as_str).unwrap_or("")
                } else {
                    i += 1;
                    ""
                };
                if app.find_by_role_and_label(role, label).is_none() {
                    eprintln!("FAIL: expected role={role:?} label={label:?} not found");
                    process::exit(1);
                }
            }
            _ => usage(),
        }
        i += 1;
    }
    println!("PASS {path}");
}

fn cmd_replay(args: &[String]) {
    if args.len() < 2 {
        usage();
    }
    let path = &args[0];
    let trace_path = Path::new(&args[1]);
    let src = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("error reading {path}: {e}");
        process::exit(1);
    });
    let storage = env::temp_dir().join("banelit_replay_storage.tsv");
    let _ = fs::remove_file(&storage);
    let mut app = BaneLitApp::from_html(
        path,
        &src,
        storage,
        1280,
        720,
        Box::new(NativeHost::default()),
    )
    .unwrap_or_else(|d| {
        eprint!("{}", d.format_with_source(&src));
        process::exit(1);
    });
    let events = load_events(trace_path).unwrap_or_else(|e| {
        eprintln!("error loading trace {}: {e}", trace_path.display());
        process::exit(1);
    });
    let count = events.len();
    for ev in events {
        app.handle_event(ev);
    }
    app.render_if_needed();
    println!("REPLAY PASS {path} ({count} events)");
}

fn decode_hex_fixed<const N: usize>(hex: &str) -> Result<[u8; N], String> {
    let s = hex.trim();
    if s.len() != N * 2 {
        return Err(format!("expected {} hex chars, got {}", N * 2, s.len()));
    }
    let mut out = [0u8; N];
    for i in 0..N {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
            .map_err(|_| format!("invalid hex at byte {i}"))?;
    }
    Ok(out)
}

fn cmd_update(args: &[String]) {
    let Some(pk) = updater::pinned_pubkey() else {
        eprintln!("UPDATE DISABLED: no release public key pinned at build time");
        process::exit(1);
    };

    let mut version: Option<&str> = None;
    let mut payload_path: Option<&str> = None;
    let mut sig_hex: Option<&str> = None;
    let mut target_path: Option<&str> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" => {
                i += 1;
                version = args.get(i).map(String::as_str);
            }
            "--payload" => {
                i += 1;
                payload_path = args.get(i).map(String::as_str);
            }
            "--sig" => {
                i += 1;
                sig_hex = args.get(i).map(String::as_str);
            }
            "--target" => {
                i += 1;
                target_path = args.get(i).map(String::as_str);
            }
            _ => usage(),
        }
        i += 1;
    }

    let (Some(ver), Some(pay_p), Some(sig_h), Some(tgt_p)) =
        (version, payload_path, sig_hex, target_path)
    else {
        usage();
    };
    let sig = decode_hex_fixed::<64>(sig_h).unwrap_or_else(|e| {
        eprintln!("invalid sig: {e}");
        process::exit(1);
    });
    let payload = fs::read(pay_p).unwrap_or_else(|e| {
        eprintln!("error reading payload {pay_p}: {e}");
        process::exit(1);
    });
    let allowed_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    match updater::apply_update_with_rollback(
        &pk,
        env!("CARGO_PKG_VERSION"),
        ver,
        &payload,
        &sig,
        Path::new(tgt_p),
        allowed_dir.as_deref(),
        |bin| {
            process::Command::new(bin)
                .arg("--version")
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        },
    ) {
        Ok(updater::UpdateOutcome::Updated) => println!("UPDATED {tgt_p} to {ver}"),
        Ok(updater::UpdateOutcome::RolledBack) => {
            eprintln!("ROLLED BACK {tgt_p} (health check failed)");
            process::exit(1);
        }
        Err(e) => {
            eprintln!("UPDATE REJECTED: {e}");
            process::exit(1);
        }
    }
}

fn cmd_bench_rows(args: &[String]) {
    let total: usize = args.first().and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let row_h = Fx::from_int(24);
    let vp_h = Fx::from_int(720);
    let mut font = banelit_raster::EmbeddedFont::new();
    let mut fb = banelit_raster::Framebuffer::new(1280, 720);

    #[derive(Default, Clone, Copy)]
    struct StageTimes {
        parse_us: u128,
        cascade_us: u128,
        layout_us: u128,
        dl_us: u128,
        raster_us: u128,
        total_us: u128,
        dom_nodes: usize,
        boxes: usize,
        painted_rows: usize,
    }

    let t_first = std::time::Instant::now();
    let range0 = banelit_layout::visible_range(Fx::ZERO, vp_h, row_h, total);
    let mut html = String::from(
        "<!DOCTYPE html><html><head><style>.row { height: 24px; padding: 2px; border: 1px solid #eee; }</style></head><body>",
    );
    for idx in range0.clone() {
        html.push_str(&format!(
            "<div id=\"r-{idx}\" class=\"row\">Row {idx}</div>"
        ));
    }
    html.push_str("</body></html>");

    let t0 = std::time::Instant::now();
    let mut doc = parse_html("bench.html", &html).unwrap();
    let sheet = parse_css("bench.html", &doc.styles[0].css, doc.styles[0].start_line).unwrap();
    let first_parse_us = t0.elapsed().as_micros();

    let row_ids: Vec<_> = range0
        .clone()
        .map(|idx| doc.get_element_by_id(&format!("r-{idx}")).unwrap())
        .collect();
    let mut last_indices: Vec<usize> = range0.clone().collect();

    let t1 = std::time::Instant::now();
    let mut styles = cascade(
        &doc,
        std::slice::from_ref(&sheet),
        &InteractionState::default(),
    );
    doc.clear_all_dirty();
    let first_cascade_us = t1.elapsed().as_micros();

    let t2 = std::time::Instant::now();
    let root0 = layout_document(&doc, &styles, Fx::from_int(1280), vp_h, &font).unwrap();
    let first_layout_us = t2.elapsed().as_micros();

    let t3 = std::time::Instant::now();
    let dl0 = banelit_raster::build_display_list(&styles, &root0);
    let first_dl_us = t3.elapsed().as_micros();

    let t4 = std::time::Instant::now();
    fb.clear(banelit_core::fx::Color::WHITE);
    banelit_raster::rasterize(&dl0, &mut fb, &mut font);
    let first_raster_us = t4.elapsed().as_micros();

    let first = StageTimes {
        parse_us: first_parse_us,
        cascade_us: first_cascade_us,
        layout_us: first_layout_us,
        dl_us: first_dl_us,
        raster_us: first_raster_us,
        total_us: t_first.elapsed().as_micros(),
        dom_nodes: doc.nodes.len(),
        boxes: count_boxes(&root0),
        painted_rows: row_ids.len(),
    };

    let mut samples = Vec::with_capacity(99);
    for frame in 1..=99 {
        let t_total = std::time::Instant::now();
        let scroll_y = Fx::from_int((frame * 120) % ((total as i32 * 24) - 720).max(1));
        let range = banelit_layout::visible_range(scroll_y, vp_h, row_h, total);

        let t0 = std::time::Instant::now();
        for (slot, idx) in range.clone().enumerate() {
            if slot < row_ids.len() && last_indices[slot] != idx {
                doc.set_text_content(row_ids[slot], &format!("Row {idx}"));
                last_indices[slot] = idx;
            }
        }
        let dom_update_us = t0.elapsed().as_micros();

        let t1 = std::time::Instant::now();
        banelit_core::css::restyle_dirty(
            &doc,
            std::slice::from_ref(&sheet),
            &InteractionState::default(),
            &mut styles,
        );
        doc.clear_all_dirty();
        let cascade_us = t1.elapsed().as_micros();

        let t2 = std::time::Instant::now();
        let root = layout_document(&doc, &styles, Fx::from_int(1280), vp_h, &font).unwrap();
        let layout_us = t2.elapsed().as_micros();

        let t3 = std::time::Instant::now();
        let dl = banelit_raster::build_display_list(&styles, &root);
        let dl_us = t3.elapsed().as_micros();

        let t4 = std::time::Instant::now();
        fb.clear(banelit_core::fx::Color::WHITE);
        banelit_raster::rasterize(&dl, &mut fb, &mut font);
        let raster_us = t4.elapsed().as_micros();

        samples.push(StageTimes {
            parse_us: dom_update_us,
            cascade_us,
            layout_us,
            dl_us,
            raster_us,
            total_us: t_total.elapsed().as_micros(),
            dom_nodes: doc.nodes.len(),
            boxes: count_boxes(&root),
            painted_rows: range.len(),
        });
    }
    println!(
        "bench-rows ({total} total rows): dom_nodes={} laid_out_boxes={} painted_rows={}",
        first.dom_nodes, first.boxes, first.painted_rows
    );
    println!(
        "first_load: total={:.2}ms (parse={:.2}ms cascade={:.2}ms layout={:.2}ms dl={:.2}ms raster={:.2}ms)",
        first.total_us as f64 / 1000.0,
        first.parse_us as f64 / 1000.0,
        first.cascade_us as f64 / 1000.0,
        first.layout_us as f64 / 1000.0,
        first.dl_us as f64 / 1000.0,
        first.raster_us as f64 / 1000.0,
    );

    samples.sort_by_key(|s| s.total_us);
    let p50 = samples[samples.len() / 2];
    let p99 = samples[(samples.len() * 99) / 100 - 1];
    println!(
        "scroll_p50: total={:.2}ms (dom_update={:.2}ms restyle={:.2}ms layout={:.2}ms dl={:.2}ms raster={:.2}ms)",
        p50.total_us as f64 / 1000.0,
        p50.parse_us as f64 / 1000.0,
        p50.cascade_us as f64 / 1000.0,
        p50.layout_us as f64 / 1000.0,
        p50.dl_us as f64 / 1000.0,
        p50.raster_us as f64 / 1000.0,
    );
    println!(
        "scroll_p99: total={:.2}ms (dom_update={:.2}ms restyle={:.2}ms layout={:.2}ms dl={:.2}ms raster={:.2}ms) [target < 16.7 ms]",
        p99.total_us as f64 / 1000.0,
        p99.parse_us as f64 / 1000.0,
        p99.cascade_us as f64 / 1000.0,
        p99.layout_us as f64 / 1000.0,
        p99.dl_us as f64 / 1000.0,
        p99.raster_us as f64 / 1000.0,
    );
}

fn cmd_shoot(args: &[String]) {
    use banelit_shell::{SpecialKey, UiEvent};
    let mut input: Option<&str> = None;
    let mut steps_path: Option<&str> = None;
    let mut out_dir = PathBuf::from("shots");
    let mut width: u32 = 1280;
    let mut height: u32 = 720;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--steps" => {
                i += 1;
                steps_path = args.get(i).map(String::as_str);
            }
            "-o" => {
                i += 1;
                if let Some(d) = args.get(i) {
                    out_dir = PathBuf::from(d);
                }
            }
            "--width" => {
                i += 1;
                width = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(1280);
            }
            "--height" => {
                i += 1;
                height = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(720);
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s),
            _ => usage(),
        }
        i += 1;
    }

    let Some(in_path) = input else {
        usage();
    };
    let src = fs::read_to_string(in_path).unwrap_or_else(|e| {
        eprintln!("error reading {in_path}: {e}");
        process::exit(1);
    });
    fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("error creating {}: {e}", out_dir.display());
        process::exit(1);
    });

    let storage_path = Path::new(in_path).with_extension("shoot.storage.tsv");
    let mut app = BaneLitApp::from_html(
        in_path,
        &src,
        storage_path,
        width,
        height,
        Box::new(NativeHost::default()),
    )
    .unwrap_or_else(|d| {
        eprintln!("{d}");
        process::exit(1);
    });
    let (env_fonts, env_sys_fb) = load_env_fonts();
    if let Err(e) = app.add_fonts(env_fonts, env_sys_fb) {
        eprintln!("{e}");
        process::exit(1);
    }

    let save_shot = |app: &mut BaneLitApp, idx: usize, label: &str| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.pump_async();
        app.render_if_needed();
        let clean: String = label
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let path = out_dir.join(format!("{idx:02}_{clean}.png"));
        let png = app.fb.encode_png().unwrap_or_else(|e| {
            eprintln!("error encoding png: {e}");
            process::exit(1);
        });
        fs::write(&path, png).unwrap_or_else(|e| {
            eprintln!("error writing {}: {e}", path.display());
            process::exit(1);
        });
        println!("{}", path.display());
    };

    save_shot(&mut app, 0, "initial");

    if let Some(sp) = steps_path {
        let raw = fs::read_to_string(sp).unwrap_or_else(|e| {
            eprintln!("error reading {sp}: {e}");
            process::exit(1);
        });
        let steps = parse_shoot_steps(&raw).unwrap_or_else(|e| {
            eprintln!("invalid steps JSON {sp}: {e}");
            process::exit(1);
        });
        for (idx, step) in steps.iter().enumerate() {
            let action = step.get("action").map(String::as_str).unwrap_or("");
            match action {
                "click" => {
                    if let Some(id) = step.get("id") {
                        let nid = app.state.doc.get_element_by_id(id).unwrap_or_else(|| {
                            eprintln!("step {}: element #{id} not found", idx + 1);
                            process::exit(1);
                        });
                        if !app.click_node(nid)
                            && app.js.dispatch_event(nid, "click", &mut app.state).is_err()
                        {
                            eprintln!("step {}: failed to click #{id}", idx + 1);
                            process::exit(1);
                        }
                    } else if let (Some(role), Some(label)) = (step.get("role"), step.get("label"))
                    {
                        if !app.click_by_role_and_label(role, label) {
                            eprintln!("step {}: failed to click {role}:{label}", idx + 1);
                            process::exit(1);
                        }
                    } else if let (Some(x), Some(y)) = (
                        step.get("x").and_then(|v| v.parse::<i32>().ok()),
                        step.get("y").and_then(|v| v.parse::<i32>().ok()),
                    ) {
                        app.handle_event(UiEvent::Click { x, y });
                        app.handle_event(UiEvent::MouseUp { x, y });
                    } else {
                        eprintln!("step {}: click requires id, role+label, or x+y", idx + 1);
                        process::exit(1);
                    }
                }
                "type" => {
                    if let Some(id) = step.get("id") {
                        let nid = app.state.doc.get_element_by_id(id).unwrap_or_else(|| {
                            eprintln!("step {}: element #{id} not found", idx + 1);
                            process::exit(1);
                        });
                        app.click_node(nid);
                    }
                    let text = step.get("text").cloned().unwrap_or_default();
                    app.handle_event(UiEvent::ImeCommit { text });
                }
                "key" => {
                    if let Some(combo) = step.get("combo") {
                        app.handle_event(UiEvent::Shortcut {
                            combo: combo.clone(),
                        });
                    } else if let Some(k) = step.get("key") {
                        let sp_key = match k.to_ascii_lowercase().as_str() {
                            "enter" => SpecialKey::Enter,
                            "tab" => SpecialKey::Tab,
                            "escape" | "esc" => SpecialKey::Escape,
                            "backspace" => SpecialKey::Backspace,
                            "delete" => SpecialKey::Delete,
                            "up" | "arrowup" => SpecialKey::Up,
                            "down" | "arrowdown" => SpecialKey::Down,
                            "left" | "arrowleft" => SpecialKey::Left,
                            "right" | "arrowright" => SpecialKey::Right,
                            "home" => SpecialKey::Home,
                            "end" => SpecialKey::End,
                            other => {
                                eprintln!("step {}: unknown key `{other}`", idx + 1);
                                process::exit(1);
                            }
                        };
                        app.handle_event(UiEvent::KeySpecial {
                            key: sp_key,
                            shift: step.get("shift").is_some_and(|v| v == "true"),
                        });
                    } else {
                        eprintln!("step {}: key requires `key` or `combo`", idx + 1);
                        process::exit(1);
                    }
                }
                "wait" => {
                    let ms = step
                        .get("ms")
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(50)
                        .min(5000);
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                }
                other => {
                    eprintln!("step {}: unknown action `{other}`", idx + 1);
                    process::exit(1);
                }
            }
            save_shot(&mut app, idx + 1, action);
        }
    }
}

fn parse_shoot_steps(raw: &str) -> Result<Vec<std::collections::BTreeMap<String, String>>, String> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let skip_ws = |pos: &mut usize| {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
    };
    let parse_str = |pos: &mut usize| -> Result<String, String> {
        if bytes.get(*pos) != Some(&b'"') {
            return Err("expected string".into());
        }
        *pos += 1;
        let mut out = String::new();
        while *pos < bytes.len() {
            let b = bytes[*pos];
            if b == b'"' {
                *pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                *pos += 1;
                let esc = *bytes.get(*pos).ok_or("unterminated escape")?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    _ => out.push(esc as char),
                }
                *pos += 1;
            } else {
                let ch = raw[*pos..].chars().next().ok_or("invalid utf8")?;
                out.push(ch);
                *pos += ch.len_utf8();
            }
        }
        Err("unterminated string".into())
    };

    skip_ws(&mut i);
    if bytes.get(i) != Some(&b'[') {
        return Err("expected JSON array".into());
    }
    i += 1;
    let mut steps = Vec::new();
    loop {
        skip_ws(&mut i);
        if bytes.get(i) == Some(&b']') {
            return Ok(steps);
        }
        if bytes.get(i) != Some(&b'{') {
            return Err("expected step object".into());
        }
        i += 1;
        let mut obj = std::collections::BTreeMap::new();
        loop {
            skip_ws(&mut i);
            if bytes.get(i) == Some(&b'}') {
                i += 1;
                break;
            }
            let key = parse_str(&mut i)?;
            skip_ws(&mut i);
            if bytes.get(i) != Some(&b':') {
                return Err("expected ':'".into());
            }
            i += 1;
            skip_ws(&mut i);
            let val = if bytes.get(i) == Some(&b'"') {
                parse_str(&mut i)?
            } else {
                let start = i;
                while i < bytes.len()
                    && !matches!(bytes[i], b',' | b'}' | b' ' | b'\n' | b'\r' | b'\t')
                {
                    i += 1;
                }
                raw[start..i].to_string()
            };
            obj.insert(key, val);
            skip_ws(&mut i);
            if bytes.get(i) == Some(&b',') {
                i += 1;
            }
        }
        steps.push(obj);
        skip_ws(&mut i);
        if bytes.get(i) == Some(&b',') {
            i += 1;
        }
    }
}
