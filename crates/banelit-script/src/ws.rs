//! Minimal RFC-6455 `ws://` WebSocket client over `std::net::TcpStream`.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, Sender};

pub enum WsEvent {
    Open,
    Message(String),
    Close,
    Error(String),
}

pub enum WsCmd {
    SendText(String),
    Close,
}

pub struct WsHandle {
    pub tx: Sender<WsCmd>,
    pub rx: Receiver<WsEvent>,
}

/// Validates a `ws://` URL (no userinfo) and returns `(host, port, path, http_equiv_url)`.
pub fn parse_ws_url(raw: &str) -> Result<(String, u16, String, String), String> {
    let rest = raw.strip_prefix("ws://").ok_or_else(|| {
        format!("unsupported WebSocket scheme in `{raw}` (only `ws://` supported)")
    })?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err(format!("invalid WebSocket authority in `{raw}`"));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let port = p
                .parse::<u16>()
                .map_err(|_| format!("invalid WebSocket port in `{raw}`"))?;
            (h.to_string(), port)
        }
        _ => (authority.to_string(), 80),
    };
    let http_equiv = format!("http://{authority}{path}");
    Ok((host, port, path.to_string(), http_equiv))
}

pub fn connect_ws(raw_url: &str) -> Result<WsHandle, String> {
    let (host, port, path, _) = parse_ws_url(raw_url)?;
    let addr = format!("{host}:{port}");
    let mut stream =
        TcpStream::connect(&addr).map_err(|e| format!("WebSocket connect `{addr}`: {e}"))?;

    let req = format!(
        "GET {path} HTTP/1.1\r\n\
         Host: {host}:{port}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("WebSocket handshake write: {e}"))?;

    let mut hdr_buf = Vec::new();
    let mut byte = [0u8; 1];
    while hdr_buf.len() < 8192 {
        stream
            .read_exact(&mut byte)
            .map_err(|e| format!("WebSocket handshake read: {e}"))?;
        hdr_buf.push(byte[0]);
        if hdr_buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let hdr_str = String::from_utf8_lossy(&hdr_buf);
    if !hdr_str.starts_with("HTTP/1.1 101") && !hdr_str.starts_with("HTTP/1.0 101") {
        return Err(format!(
            "WebSocket upgrade rejected: {}",
            hdr_str.lines().next().unwrap_or("")
        ));
    }

    let mut writer = stream
        .try_clone()
        .map_err(|e| format!("WebSocket clone stream: {e}"))?;
    let (tx_ev, rx_ev) = mpsc::channel::<WsEvent>();
    let (tx_cmd, rx_cmd) = mpsc::channel::<WsCmd>();

    let _ = tx_ev.send(WsEvent::Open);

    // Writer thread
    std::thread::spawn(move || {
        while let Ok(cmd) = rx_cmd.recv() {
            match cmd {
                WsCmd::SendText(text) => {
                    if write_frame(&mut writer, 0x81, text.as_bytes()).is_err() {
                        break;
                    }
                }
                WsCmd::Close => {
                    let _ = write_frame(&mut writer, 0x88, &[]);
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        }
    });

    // Reader thread
    std::thread::spawn(move || {
        loop {
            match read_frame(&mut stream) {
                Ok((opcode, payload)) => match opcode {
                    0x1 => {
                        let s = String::from_utf8_lossy(&payload).to_string();
                        if tx_ev.send(WsEvent::Message(s)).is_err() {
                            break;
                        }
                    }
                    0x8 => {
                        let _ = tx_ev.send(WsEvent::Close);
                        break;
                    }
                    _ => {}
                },
                Err(e) => {
                    let _ = tx_ev.send(WsEvent::Error(e));
                    let _ = tx_ev.send(WsEvent::Close);
                    break;
                }
            }
        }
    });

    Ok(WsHandle {
        tx: tx_cmd,
        rx: rx_ev,
    })
}

fn write_frame(w: &mut TcpStream, first_byte: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut header = Vec::with_capacity(14);
    header.push(first_byte);
    let len = payload.len();
    if len < 126 {
        header.push(0x80 | (len as u8));
    } else if len <= 0xFFFF {
        header.push(0x80 | 126);
        header.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        header.push(0x80 | 127);
        header.extend_from_slice(&(len as u64).to_be_bytes());
    }
    let mask = [0x12u8, 0x34, 0x56, 0x78];
    header.extend_from_slice(&mask);
    w.write_all(&header)?;
    let mut masked = Vec::with_capacity(len);
    for (i, b) in payload.iter().enumerate() {
        masked.push(b ^ mask[i & 3]);
    }
    w.write_all(&masked)?;
    w.flush()
}

fn read_frame(r: &mut TcpStream) -> Result<(u8, Vec<u8>), String> {
    let mut head = [0u8; 2];
    r.read_exact(&mut head)
        .map_err(|e| format!("WebSocket read: {e}"))?;
    let opcode = head[0] & 0x0f;
    let masked = (head[1] & 0x80) != 0;
    let mut len = (head[1] & 0x7f) as usize;
    if len == 126 {
        let mut ext = [0u8; 2];
        r.read_exact(&mut ext)
            .map_err(|e| format!("WebSocket len16: {e}"))?;
        len = u16::from_be_bytes(ext) as usize;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        r.read_exact(&mut ext)
            .map_err(|e| format!("WebSocket len64: {e}"))?;
        len = (u64::from_be_bytes(ext) as usize).min(1024 * 1024);
    }
    let mask = if masked {
        let mut m = [0u8; 4];
        r.read_exact(&mut m)
            .map_err(|e| format!("WebSocket mask: {e}"))?;
        Some(m)
    } else {
        None
    };
    let mut payload = vec![0u8; len.min(1024 * 1024)];
    r.read_exact(&mut payload)
        .map_err(|e| format!("WebSocket payload: {e}"))?;
    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i & 3];
        }
    }
    Ok((opcode, payload))
}
