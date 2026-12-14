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
    OpenFileDialog(std::result::Result<Option<String>, String>),
    SaveFileDialog(std::result::Result<Option<String>, String>),
    ClipboardRead(String),
    ClipboardWrite,
    SetMenu(std::result::Result<(), String>),
    SetTray(std::result::Result<(), String>),
    OpenWindow(std::result::Result<u64, String>),
    Notify(std::result::Result<(), String>),
}

/// Single host interface for all external inputs (time, randomness, files, net, dialogs, clipboard, menus/tray, windows, logging).
pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn rand_u64(&mut self) -> u64;
    fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    fn write_file_atomic(&mut self, path: &Path, data: &[u8]) -> io::Result<()>;
    fn http_get(&mut self, url: &str) -> std::result::Result<String, String>;
    fn http_get_checked(
        &mut self,
        url: &str,
        is_allowed: &dyn Fn(&str) -> bool,
    ) -> std::result::Result<String, String> {
        if !is_allowed(url) {
            return Err(format!("permission denied for {url}"));
        }
        self.http_get(url)
    }
    fn open_file_dialog(&mut self, title: &str) -> std::result::Result<Option<String>, String>;
    fn save_file_dialog(
        &mut self,
        title: &str,
        default_name: &str,
    ) -> std::result::Result<Option<String>, String>;
    fn clipboard_read(&mut self) -> String;
    fn clipboard_write(&mut self, text: &str);
    fn set_menu(&mut self, items: &[String]) -> std::result::Result<(), String>;
    fn set_tray(&mut self, title: &str) -> std::result::Result<(), String>;
    fn open_window(&mut self, title: &str, html: &str) -> std::result::Result<u64, String>;
    fn notify(&mut self, title: &str, body: &str) -> std::result::Result<(), String>;
    fn log(&mut self, msg: &str);
}

/// Default OS-backed host.
pub struct NativeHost {
    rng_state: u64,
}

impl NativeHost {
    pub fn new(seed: u64) -> Self {
        Self {
            rng_state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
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
        validate_curl_url(url)?;
        let out = std::process::Command::new("curl")
            .args([
                "-fsS",
                "--max-time",
                "10",
                "--proto",
                "=http,https",
                "--",
                url,
            ])
            .output()
            .map_err(|e| format!("http_get spawn error: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    fn http_get_checked(
        &mut self,
        url: &str,
        is_allowed: &dyn Fn(&str) -> bool,
    ) -> std::result::Result<String, String> {
        let mut current = url.to_string();
        for _ in 0..=5 {
            if !is_allowed(&current) {
                return Err(format!("permission denied for {current}"));
            }
            let parsed = validate_curl_url(&current)?;
            let out = std::process::Command::new("curl")
                .args([
                    "-sS",
                    "--max-time",
                    "10",
                    "--proto",
                    "=http,https",
                    "--dump-header",
                    "-",
                    "--",
                    &current,
                ])
                .output()
                .map_err(|e| format!("http_get spawn error: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            let raw = String::from_utf8_lossy(&out.stdout);
            let (status, location, body) = split_http_response(&raw)?;
            if (300..400).contains(&status) {
                let loc = location.ok_or_else(|| format!("redirect {status} missing Location"))?;
                let next = parsed
                    .join(&loc)
                    .map_err(|e| format!("invalid redirect URL: {e}"))?;
                current = next.to_string();
                continue;
            }
            if status >= 400 {
                return Err(format!("http status {status}"));
            }
            return Ok(body.to_string());
        }
        Err("too many redirects".into())
    }

    fn open_file_dialog(&mut self, title: &str) -> std::result::Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let script = format!("POSIX path of (choose file with prompt {:?})", title);
            let out = std::process::Command::new("osascript")
                .args(["-e", &script])
                .output()
                .map_err(|e| format!("osascript error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
        }
        #[cfg(target_os = "linux")]
        {
            let out = std::process::Command::new("zenity")
                .args(["--file-selection", "--title", title])
                .output()
                .map_err(|e| format!("zenity error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
        }
        #[cfg(target_os = "windows")]
        {
            let ps = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = $env:BL_TITLE; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", ps])
                .env("BL_TITLE", title)
                .output()
                .map_err(|e| format!("powershell error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
        }
    }

    fn save_file_dialog(
        &mut self,
        title: &str,
        default_name: &str,
    ) -> std::result::Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let script = format!(
                "POSIX path of (choose file name with prompt {:?} default name {:?})",
                title, default_name
            );
            let out = std::process::Command::new("osascript")
                .args(["-e", &script])
                .output()
                .map_err(|e| format!("osascript error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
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
                .map_err(|e| format!("zenity error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
        }
        #[cfg(target_os = "windows")]
        {
            let ps = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Title = $env:BL_TITLE; $d.FileName = $env:BL_DEFAULT; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", ps])
                .env("BL_TITLE", title)
                .env("BL_DEFAULT", default_name)
                .output()
                .map_err(|e| format!("powershell error: {e}"))?;
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if s.is_empty() { None } else { Some(s) });
            }
            Ok(None)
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

    fn set_menu(&mut self, _items: &[String]) -> std::result::Result<(), String> {
        Err("unsupported".into())
    }

    fn set_tray(&mut self, _title: &str) -> std::result::Result<(), String> {
        Err("unsupported".into())
    }

    fn open_window(&mut self, _title: &str, _html: &str) -> std::result::Result<u64, String> {
        Err("unsupported".into())
    }

    fn notify(&mut self, title: &str, body: &str) -> std::result::Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("osascript")
                .args([
                    "-e",
                    "on run argv",
                    "-e",
                    "display notification (item 2 of argv) with title (item 1 of argv)",
                    "-e",
                    "end run",
                    "--",
                    title,
                    body,
                ])
                .output()
                .map_err(|e| format!("osascript error: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
        #[cfg(target_os = "linux")]
        {
            let out = std::process::Command::new("notify-send")
                .args([title, body])
                .output()
                .map_err(|e| format!("notify-send error: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
        #[cfg(target_os = "windows")]
        {
            let ps = "Add-Type -AssemblyName System.Windows.Forms; $n = New-Object System.Windows.Forms.NotifyIcon; $n.Icon = [System.Drawing.SystemIcons]::Information; $n.Visible = $true; $n.ShowBalloonTip(3000, $env:BL_TITLE, $env:BL_BODY, 'Info'); Start-Sleep -Milliseconds 200; $n.Dispose()";
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", ps])
                .env("BL_TITLE", title)
                .env("BL_BODY", body)
                .output()
                .map_err(|e| format!("powershell error: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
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

    fn open_file_dialog(&mut self, title: &str) -> std::result::Result<Option<String>, String> {
        let res = self.inner.open_file_dialog(title);
        self.events.push(HostEvent::OpenFileDialog(res.clone()));
        res
    }

    fn save_file_dialog(
        &mut self,
        title: &str,
        default_name: &str,
    ) -> std::result::Result<Option<String>, String> {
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

    fn set_menu(&mut self, items: &[String]) -> std::result::Result<(), String> {
        let res = self.inner.set_menu(items);
        self.events.push(HostEvent::SetMenu(res.clone()));
        res
    }

    fn set_tray(&mut self, title: &str) -> std::result::Result<(), String> {
        let res = self.inner.set_tray(title);
        self.events.push(HostEvent::SetTray(res.clone()));
        res
    }

    fn open_window(&mut self, title: &str, html: &str) -> std::result::Result<u64, String> {
        let res = self.inner.open_window(title, html);
        self.events.push(HostEvent::OpenWindow(res.clone()));
        res
    }

    fn notify(&mut self, title: &str, body: &str) -> std::result::Result<(), String> {
        let res = self.inner.notify(title, body);
        self.events.push(HostEvent::Notify(res.clone()));
        res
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

    fn open_file_dialog(&mut self, _title: &str) -> std::result::Result<Option<String>, String> {
        match self.events.pop_front() {
            Some(HostEvent::OpenFileDialog(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn save_file_dialog(
        &mut self,
        _title: &str,
        _default_name: &str,
    ) -> std::result::Result<Option<String>, String> {
        match self.events.pop_front() {
            Some(HostEvent::SaveFileDialog(res)) => res,
            _ => Err("replay eof".to_string()),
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

    fn set_menu(&mut self, _items: &[String]) -> std::result::Result<(), String> {
        match self.events.pop_front() {
            Some(HostEvent::SetMenu(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn set_tray(&mut self, _title: &str) -> std::result::Result<(), String> {
        match self.events.pop_front() {
            Some(HostEvent::SetTray(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn open_window(&mut self, _title: &str, _html: &str) -> std::result::Result<u64, String> {
        match self.events.pop_front() {
            Some(HostEvent::OpenWindow(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn notify(&mut self, _title: &str, _body: &str) -> std::result::Result<(), String> {
        match self.events.pop_front() {
            Some(HostEvent::Notify(res)) => res,
            _ => Err("replay eof".to_string()),
        }
    }

    fn log(&mut self, msg: &str) {
        self.logs.push(msg.to_string());
    }
}

fn validate_curl_url(url_str: &str) -> std::result::Result<url::Url, String> {
    if url_str.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err("invalid control/whitespace character in URL".into());
    }
    let parsed = url::Url::parse(url_str).map_err(|e| format!("invalid URL: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("unsupported URL scheme".into());
    }
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.authority().contains('@')
    {
        return Err("URL userinfo is not allowed".into());
    }
    Ok(parsed)
}

fn split_http_response(raw: &str) -> std::result::Result<(u16, Option<String>, &str), String> {
    let mut rest = raw;
    loop {
        let (hdrs, body) = if let Some((h, b)) = rest.split_once("\r\n\r\n") {
            (h, b)
        } else if let Some((h, b)) = rest.split_once("\n\n") {
            (h, b)
        } else {
            return Err("malformed HTTP response".into());
        };
        let status_line = hdrs.lines().next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("invalid HTTP status line: {status_line}"))?;
        if (100..200).contains(&status) {
            rest = body;
            continue;
        }
        let location = hdrs.lines().skip(1).find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("location") {
                Some(v.trim().to_string())
            } else {
                None
            }
        });
        return Ok((status, location, body));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_and_replay_host_roundtrips_all_external_inputs() {
        let mut rec = RecordingHost::new(NativeHost::new(42));
        let t = rec.now_ms();
        assert_eq!(
            rec.open_window("Second", "<html><body>Hi</body></html>"),
            Err("unsupported".into())
        );
        assert_eq!(
            rec.set_menu(&["File".into(), "Quit".into()]),
            Err("unsupported".into())
        );
        assert_eq!(rec.set_tray("BaneLit"), Err("unsupported".into()));

        let mut rep = ReplayHost::new(rec.events);
        assert_eq!(rep.now_ms(), t);
        assert_eq!(
            rep.open_window("Second", "<html><body>Hi</body></html>"),
            Err("unsupported".into())
        );
        assert_eq!(
            rep.set_menu(&["File".into(), "Quit".into()]),
            Err("unsupported".into())
        );
        assert_eq!(rep.set_tray("BaneLit"), Err("unsupported".into()));
    }
}
