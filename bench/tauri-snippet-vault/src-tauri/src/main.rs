use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

#[tauri::command]
fn first_frame() {
    if std::env::var_os("BENCH_STARTUP").is_some()
        && let Some(t0) = START.get()
    {
        eprintln!("NOTES_VISIBLE startup_ms={:.2}", t0.elapsed().as_secs_f64() * 1000.0);
    }
}

fn main() {
    let _ = START.set(Instant::now());
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![first_frame])
        .run(tauri::generate_context!())
        .expect("error running tauri snippet vault");
}
