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
}

/// Single host interface for all external inputs (time, randomness, files, logging).
pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn rand_u64(&mut self) -> u64;
    fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    fn write_file_atomic(&mut self, path: &Path, data: &[u8]) -> io::Result<()>;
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

    fn log(&mut self, msg: &str) {
        self.logs.push(msg.to_string());
    }
}
