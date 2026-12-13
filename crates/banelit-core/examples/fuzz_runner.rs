use std::env;
use std::panic;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = env::args().collect();
    let target = args.get(1).map(String::as_str).unwrap_or("html");
    let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(240);

    let seeds: Vec<Vec<u8>> = match target {
        "html" => vec![
            b"<!DOCTYPE html><html><head><style>div { width: 10px; }</style></head><body><div id=\"a\" class=\"b\">hi &amp; bye</div></body></html>".to_vec(),
            b"<p><span>text</span><br><input type=\"text\" value=\"x\"></p>".to_vec(),
            b"<dialog open><button>ok</button></dialog>".to_vec(),
            b"<table><tr><td>1</td><th>2</th></tr></table>".to_vec(),
            b"<script>let x = 1;</script>".to_vec(),
            b"<!-- comment -->".to_vec(),
        ],
        "css" => vec![
            b"div { width: 100px; height: 50%; margin: 10px auto; padding: 4px 8px; }".to_vec(),
            b"#id > .cls:hover { color: #ff00aa; background-color: rgba(1, 2, 3, 0.5); }".to_vec(),
            b".flex { display: flex; flex-direction: row; justify-content: space-between; gap: 8px; }".to_vec(),
            b"/* comment */ * { box-sizing: border-box; border: 1px solid black; }".to_vec(),
        ],
        _ => panic!("unknown target: {target}"),
    };

    let start = Instant::now();
    let limit = Duration::from_secs(secs);
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut iters: u64 = 0;

    let mut next_u64 = || -> u64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    while start.elapsed() < limit {
        let seed = &seeds[(next_u64() as usize) % seeds.len()];
        let mut buf = seed.clone();
        let mutations = 1 + (next_u64() % 6);
        for _ in 0..mutations {
            let op = next_u64() % 4;
            if buf.is_empty() || op == 0 {
                let pos = if buf.is_empty() {
                    0
                } else {
                    (next_u64() as usize) % buf.len()
                };
                let ch = match next_u64() % 12 {
                    0 => b'<',
                    1 => b'>',
                    2 => b'/',
                    3 => b'"',
                    4 => b'&',
                    5 => b';',
                    6 => b'{',
                    7 => b'}',
                    8 => b':',
                    9 => b'#',
                    10 => b'*',
                    _ => (next_u64() & 0x7f) as u8,
                };
                buf.insert(pos, ch);
            } else if op == 1 && !buf.is_empty() {
                let pos = (next_u64() as usize) % buf.len();
                buf.remove(pos);
            } else if op == 2 && !buf.is_empty() {
                let pos = (next_u64() as usize) % buf.len();
                buf[pos] = (next_u64() & 0xff) as u8;
            } else if buf.len() < 512 {
                let pos = (next_u64() as usize) % buf.len();
                let b = buf[pos];
                buf.insert(pos, b);
            }
        }

        if let Ok(s) = std::str::from_utf8(&buf) {
            let owned = s.to_string();
            let res = panic::catch_unwind(|| match target {
                "html" => {
                    let _ = banelit_core::parse_html("fuzz.html", &owned);
                }
                "css" => {
                    let _ = banelit_core::parse_css("fuzz.css", &owned, 1);
                }
                _ => {}
            });
            if res.is_err() {
                eprintln!("CRASH on {target} input: {owned:?}");
                std::process::exit(1);
            }
        }
        iters += 1;
    }

    println!(
        "fuzz_{target}: {iters} iterations in {:.1}s, 0 crashes",
        start.elapsed().as_secs_f64()
    );
}
