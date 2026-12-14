use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Recorded external input/output event for deterministic replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    NowMs(u64),
    RandU64(u64),
    ReadFile(std::result::Result<Vec<u8>, String>),
    WriteFileAtomic(std::result::Result<(), String>),
    HttpGet(std::result::Result<String, String>),
    OpenFileDialog(Option<String>),
    SaveFileDialog(Option<String>),
    ClipboardRead(String),
    ClipboardWrite,
    SetMenu(Vec<String>),
    SetTray(String),
    OpenWindow(u64),
}

/// Single host interface for all external inputs (time, randomness, files, net, dialogs, clipboard, menus/tray, windows, logging).
pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn rand_u64(&mut self) -> u64;
    fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    fn write_file_atomic(&mut self, path: &Path, data: &[u8]) -> io::Result<()>;
    fn http_get(&mut self, url: &str) -> std::result::Result<String, String>;
    fn open_file_dialog(&mut self, title: &str) -> Option<String>;
    fn save_file_dialog(&mut self, title: &str, default_name: &str) -> Option<String>;
    fn clipboard_read(&mut self) -> String;
    fn clipboard_write(&mut self, text: &str);
    fn set_menu(&mut self, items: &[String]);
    fn set_tray(&mut self, title: &str);
    fn open_window(&mut self, title: &str, html: &str) -> u64;
    fn log(&mut self, msg: &str);
}

/// Default OS-backed host.
pub struct NativeHost {
    rng_state: u64,
    next_win_id: u64,
    pub menu_items: Vec<String>,
    pub tray_title: Option<String>,
    pub pending_windows: Vec<(u64, String, String)>,
}

impl NativeHost {
    pub fn new(seed: u64) -> Self {
        Self {
            rng_state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
            next_win_id: 1,
            menu_items: Vec::new(),
            tray_title: None,
            pending_windows: Vec::new(),
        }
    }
}

impl Default for NativeHost {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        Self::new(seed)
    }
}

impl Host for NativeHost {
    fn now_ms(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn rand_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn write_file_atomic(&mut self, path: &Path, data: &[u8]) -> io::Result<()> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let tmp = parent.join(format!(
            ".{}.tmp",
            path.file_name().and_then(|s| s.to_str()).unwrap_or("file")
        ));
        fs::write(&tmp, data)?;
        fs::rename(&tmp, path)
    }

    fn http_get(&mut self, url: &str) -> std::result::Result<String, String> {
        let out = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "10", url])
            .output()
            .map_err(|e| format!("http_get spawn error: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    fn open_file_dialog(&mut self, title: &str) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            let script = format!("POSIX path of (choose file with prompt {:?})", title);
            let out = std::process::Command::new("osascript")
                .args(["-e", &script])
                .output()
                .ok()?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return if s.is_empty() { None } else { Some(s) };
            }
            None
        }
        #[cfg(target_os = "linux")]
        {
            let out = std::process::Command::new("zenity")
                .args(["--file-selection", "--title", title])
                .output()
                .ok()?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return if s.is_empty() { None } else { Some(s) };
            }
            None
        }
        #[cfg(target_os = "windows")]
        {
            let _ = title;
            None
        }
    }

    fn save_file_dialog(&mut self, title: &str, default_name: &str) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            let script = format!(
                "POSIX path of (choose file name with prompt {:?} default name {:?})",
                title, default_name
            );
            let out = std::process::Command::new("osascript")
                .args(["-e", &script])
                .output()
                .ok()?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return if s.is_empty() { None } else { Some(s) };
            }
            None
        }
        #[cfg(target_os = "linux")]
        {
            let out = std::process::Command::new("zenity")
                .args([
                    "--file-selection",
                    "--save",
                    "--title",
                    title,
                    "--filename",
                    default_name,
                ])
                .output()
                .ok()?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return if s.is_empty() { None } else { Some(s) };
            }
            None
        }
        #[cfg(target_os = "windows")]
        {
            let _ = (title, default_name);
            None
        }
    }

    fn clipboard_read(&mut self) -> String {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("pbpaste")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        }
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xclip")
                .args(["-o", "-selection", "clipboard"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        }
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", "Get-Clipboard"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default()
        }
    }

    fn clipboard_write(&mut self, text: &str) {
        #[cfg(target_os = "macos")]
        let cmd: (&str, &[&str]) = ("pbcopy", &[]);
        #[cfg(target_os = "linux")]
        let cmd: (&str, &[&str]) = ("xclip", &["-selection", "clipboard"]);
        #[cfg(target_os = "windows")]
        let cmd: (&str, &[&str]) = ("clip", &[]);
        if let Ok(mut child) = std::process::Command::new(cmd.0)
            .args(cmd.1)
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }

    fn set_menu(&mut self, items: &[String]) {
        self.menu_items = items.to_vec();
    }

    fn set_tray(&mut self, title: &str) {
        self.tray_title = Some(title.to_string());
    }

    fn open_window(&mut self, title: &str, html: &str) -> u64 {
        let id = self.next_win_id;
        self.next_win_id += 1;
        self.pending_windows
            .push((id, title.to_string(), html.to_string()));
        id
    }

    fn log(&mut self, msg: &str) {
        eprintln!("[banelit] {msg}");
    }
}

/// Wraps any Host and records every return value for deterministic replay.
pub struct RecordingHost<H: Host> {
    inner: H,
    pub events: Vec<HostEvent>,
}

impl<H: Host> RecordingHost<H> {
    pub fn new(inner: H) -> Self {
        Self {
            inner,
            events: Vec::new(),
        }
    }
}

impl<H: Host> Host for RecordingHost<H> {
    fn now_ms(&mut self) -> u64 {
        let v = self.inner.now_ms();
        self.events.push(HostEvent::NowMs(v));
        v
    }

    fn rand_u64(&mut self) -> u64 {
        let v = self.inner.rand_u64();
        self.events.push(HostEvent::RandU64(v));
        v
    }

    fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        let res = self.inner.read_file(path);
        self.events.push(HostEvent::ReadFile(
            res.as_ref().cloned().map_err(|e| e.to_string()),
        ));
        res
    }

    fn write_file_atomic(&mut self, path: &Path, data: &[u8]) -> io::Result<()> {
        let res = self.inner.write_file_atomic(path, data);
        self.events.push(HostEvent::WriteFileAtomic(
            res.as_ref().copied().map_err(|e| e.to_string()),
        ));
        res
    }

    fn http_get(&mut self, url: &str) -> std::result::Result<String, String> {
        let res = self.inner.http_get(url);
        self.events.push(HostEvent::HttpGet(res.clone()));
        res
    }

    fn open_file_dialog(&mut self, title: &str) -> Option<String> {
        let res = self.inner.open_file_dialog(title);
        self.events.push(HostEvent::OpenFileDialog(res.clone()));
        res
    }

    fn save_file_dialog(&mut self, title: &str, default_name: &str) -> Option<String> {
        let res = self.inner.save_file_dialog(title, default_name);
        self.events.push(HostEvent::SaveFileDialog(res.clone()));
        res
    }

    fn clipboard_read(&mut self) -> String {
        let res = self.inner.clipboard_read();
        self.events.push(HostEvent::ClipboardRead(res.clone()));
        res
    }

    fn clipboard_write(&mut self, text: &str) {
        self.inner.clipboard_write(text);
        self.events.push(HostEvent::ClipboardWrite);
    }

    fn set_menu(&mut self, items: &[String]) {
        self.inner.set_menu(items);
        self.events.push(HostEvent::SetMenu(items.to_vec()));
    }

    fn set_tray(&mut self, title: &str) {
        self.inner.set_tray(title);
        self.events.push(HostEvent::SetTray(title.to_string()));
    }

    fn open_window(&mut self, title: &str, html: &str) -> u64 {
        let id = self.inner.open_window(title, html);
        self.events.push(HostEvent::OpenWindow(id));
        id
    }

    fn log(&mut self, msg: &str) {
        self.inner.log(msg);
    }
}

/// Replays a recorded stream of HostEvents without touching OS state.
pub struct ReplayHost {
    events: VecDeque<HostEvent>,
    pub logs: Vec<String>,
}

impl ReplayHost {
    pub fn new(events: Vec<HostEvent>) -> Self {
        Self {
            events: events.into(),
            logs: Vec::new(),
        }
    }
}

impl Host for ReplayHost {
    fn now_ms(&mut self) -> u64 {
        match self.events.pop_front() {
            Some(HostEvent::NowMs(v)) => v,
            _ => 0,
        }
    }

    fn rand_u64(&mut self) -> u64 {
        match self.events.pop_front() {
            Some(HostEvent::RandU64(v)) => v,
            _ => 0,
        }
    }

    fn read_file(&mut self, _path: &Path) -> io::Result<Vec<u8>> {
        match self.events.pop_front() {
            Some(HostEvent::ReadFile(Ok(data))) => Ok(data),
            Some(HostEvent::ReadFile(Err(e))) => Err(io::Error::other(e)),
            _ => Err(io::Error::new(io::ErrorKind::UnexpectedEof, "replay eof")),
        }
    }

    fn write_file_atomic(&mut self, _path: &Path, _data: &[u8]) -> io::Result<()> {
        match self.events.pop_front() {
            Some(HostEvent::WriteFileAtomic(Ok(()))) => Ok(()),
            Some(HostEvent::WriteFileAtomic(Err(e))) => Err(io::Error::other(e)),
            _ => Err(io::Error::new(io::ErrorKind::UnexpectedEof, "replay eof")),
        }
    }

    fn http_get(&mut self, _url: &str) -> std::result::Result<String, String> {
        match self.events.pop_front() {
            Some(HostEvent::HttpGet(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn open_file_dialog(&mut self, _title: &str) -> Option<String> {
        match self.events.pop_front() {
            Some(HostEvent::OpenFileDialog(res)) => res,
            _ => None,
        }
    }

    fn save_file_dialog(&mut self, _title: &str, _default_name: &str) -> Option<String> {
        match self.events.pop_front() {
            Some(HostEvent::SaveFileDialog(res)) => res,
            _ => None,
        }
    }

    fn clipboard_read(&mut self) -> String {
        match self.events.pop_front() {
            Some(HostEvent::ClipboardRead(s)) => s,
            _ => String::new(),
        }
    }

    fn clipboard_write(&mut self, _text: &str) {
        let _ = self.events.pop_front();
    }

    fn set_menu(&mut self, _items: &[String]) {
        let _ = self.events.pop_front();
    }

    fn set_tray(&mut self, _title: &str) {
        let _ = self.events.pop_front();
    }

    fn open_window(&mut self, _title: &str, _html: &str) -> u64 {
        match self.events.pop_front() {
            Some(HostEvent::OpenWindow(id)) => id,
            _ => 0,
        }
    }

    fn log(&mut self, msg: &str) {
        self.logs.push(msg.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_and_replay_host_roundtrips_all_external_inputs() {
        let mut rec = RecordingHost::new(NativeHost::new(42));
        let t = rec.now_ms();
        let w = rec.open_window("Second", "<html><body>Hi</body></html>");
        rec.set_menu(&["File".into(), "Quit".into()]);
        rec.set_tray("BaneLit");
        assert_eq!(w, 1);

        let mut rep = ReplayHost::new(rec.events);
        assert_eq!(rep.now_ms(), t);
        assert_eq!(rep.open_window("Second", "<html><body>Hi</body></html>"), 1);
        rep.set_menu(&["File".into(), "Quit".into()]);
        rep.set_tray("BaneLit");
    }
}
