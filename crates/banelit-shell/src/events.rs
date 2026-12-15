use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialKey {
    Backspace,
    Delete,
    Enter,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Tab,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    SelectAll,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    Click { x: i32, y: i32 },
    MouseUp { x: i32, y: i32 },
    MouseMove { x: i32, y: i32 },
    Scroll { dy: i32 },
    KeyChar { ch: char },
    KeySpecial { key: SpecialKey, shift: bool },
    ImePreedit { text: String },
    ImeCommit { text: String },
    Resize { w: u32, h: u32 },
    SetScaleFactor { raw_fx: i32 },
    DropFile { path: String },
    Shortcut { combo: String },
}

pub fn save_events(path: &Path, events: &[UiEvent]) -> io::Result<()> {
    let mut out = String::new();
    for ev in events {
        match ev {
            UiEvent::Click { x, y } => out.push_str(&format!("click {x} {y}\n")),
            UiEvent::MouseUp { x, y } => out.push_str(&format!("up {x} {y}\n")),
            UiEvent::MouseMove { x, y } => out.push_str(&format!("move {x} {y}\n")),
            UiEvent::Scroll { dy } => out.push_str(&format!("scroll {dy}\n")),
            UiEvent::KeyChar { ch } => out.push_str(&format!("char {}\n", *ch as u32)),
            UiEvent::KeySpecial { key, shift } => out.push_str(&format!("key {key:?} {shift}\n")),
            UiEvent::ImePreedit { text } => out.push_str(&format!("ime_preedit {text}\n")),
            UiEvent::ImeCommit { text } => out.push_str(&format!("ime_commit {text}\n")),
            UiEvent::Resize { w, h } => out.push_str(&format!("resize {w} {h}\n")),
            UiEvent::SetScaleFactor { raw_fx } => out.push_str(&format!("scale {raw_fx}\n")),
            UiEvent::DropFile { path } => out.push_str(&format!("drop {path}\n")),
            UiEvent::Shortcut { combo } => out.push_str(&format!("shortcut {combo}\n")),
        }
    }
    fs::write(path, out)
}

pub fn load_events(path: &Path) -> io::Result<Vec<UiEvent>> {
    let text = fs::read_to_string(path)?;
    let mut out = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        match p.as_slice() {
            ["click", x, y] => {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    out.push(UiEvent::Click { x, y });
                }
            }
            ["up", x, y] => {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    out.push(UiEvent::MouseUp { x, y });
                }
            }
            ["move", x, y] => {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    out.push(UiEvent::MouseMove { x, y });
                }
            }
            ["scroll", dy] => {
                if let Ok(dy) = dy.parse() {
                    out.push(UiEvent::Scroll { dy });
                }
            }
            ["char", code] => {
                if let Ok(c) = code.parse::<u32>()
                    && let Some(ch) = char::from_u32(c)
                {
                    out.push(UiEvent::KeyChar { ch });
                }
            }
            ["key", k, sh] => {
                let shift = *sh == "true";
                let key = match *k {
                    "Backspace" => Some(SpecialKey::Backspace),
                    "Delete" => Some(SpecialKey::Delete),
                    "Enter" => Some(SpecialKey::Enter),
                    "Left" => Some(SpecialKey::Left),
                    "Right" => Some(SpecialKey::Right),
                    "Home" => Some(SpecialKey::Home),
                    "End" => Some(SpecialKey::End),
                    "Tab" => Some(SpecialKey::Tab),
                    "Copy" => Some(SpecialKey::Copy),
                    "Cut" => Some(SpecialKey::Cut),
                    "Paste" => Some(SpecialKey::Paste),
                    "Undo" => Some(SpecialKey::Undo),
                    "Redo" => Some(SpecialKey::Redo),
                    "SelectAll" => Some(SpecialKey::SelectAll),
                    _ => None,
                };
                if let Some(key) = key {
                    out.push(UiEvent::KeySpecial { key, shift });
                }
            }
            ["resize", w, h] => {
                if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                    out.push(UiEvent::Resize { w, h });
                }
            }
            ["drop", path] => {
                out.push(UiEvent::DropFile {
                    path: (*path).to_string(),
                });
            }
            ["shortcut", combo] => {
                out.push(UiEvent::Shortcut {
                    combo: (*combo).to_string(),
                });
            }
            ["scale", raw_fx] => {
                if let Ok(raw_fx) = raw_fx.parse() {
                    out.push(UiEvent::SetScaleFactor { raw_fx });
                }
            }
            _ if line.starts_with("ime_preedit ") => {
                out.push(UiEvent::ImePreedit {
                    text: line["ime_preedit ".len()..].to_string(),
                });
            }
            _ if line.starts_with("ime_commit ") => {
                out.push(UiEvent::ImeCommit {
                    text: line["ime_commit ".len()..].to_string(),
                });
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Redact typed/IME text for crash-replay logs while preserving event shape and lengths.
pub fn redact_event(ev: &UiEvent) -> UiEvent {
    match ev {
        UiEvent::KeyChar { .. } => UiEvent::KeyChar { ch: '*' },
        UiEvent::ImePreedit { text } => UiEvent::ImePreedit {
            text: "*".repeat(text.chars().count()),
        },
        UiEvent::ImeCommit { text } => UiEvent::ImeCommit {
            text: "*".repeat(text.chars().count()),
        },
        other => other.clone(),
    }
}

/// Save UI events with all typed and IME text replaced by `*`.
pub fn save_events_redacted(path: &Path, events: &[UiEvent]) -> io::Result<()> {
    let redacted: Vec<UiEvent> = events.iter().map(redact_event).collect();
    save_events(path, &redacted)
}

static CRASH_TRACE: Mutex<Option<(PathBuf, Vec<UiEvent>)>> = Mutex::new(None);
static CRASH_HOOK_INIT: Once = Once::new();

/// Enable redacted crash-trace recording if `BANELIT_CRASH_TRACE` is set.
pub fn install_crash_trace_hook_from_env() {
    let Ok(path) = std::env::var("BANELIT_CRASH_TRACE") else {
        return;
    };
    if path.is_empty() {
        return;
    }
    if let Ok(mut guard) = CRASH_TRACE.lock() {
        *guard = Some((PathBuf::from(path), Vec::new()));
    }
    CRASH_HOOK_INIT.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Ok(guard) = CRASH_TRACE.lock()
                && let Some((ref p, ref events)) = *guard
            {
                let _ = save_events_redacted(p, events);
            }
            prev(info);
        }));
    });
}

pub fn record_crash_trace_event(ev: &UiEvent) {
    if let Ok(mut guard) = CRASH_TRACE.lock()
        && let Some((_, ref mut events)) = *guard
    {
        events.push(redact_event(ev));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacted_trace_masks_text_and_roundtrips() {
        let dir = std::env::temp_dir();
        let path = dir.join("banelit_redacted_trace_test.log");
        let events = vec![
            UiEvent::Click { x: 10, y: 20 },
            UiEvent::KeyChar { ch: 'S' },
            UiEvent::ImeCommit {
                text: "secret".into(),
            },
        ];
        save_events_redacted(&path, &events).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains("secret"));
        assert!(!content.contains(&format!("char {}", 'S' as u32)));
        let loaded = load_events(&path).unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[1], UiEvent::KeyChar { ch: '*' });
        assert_eq!(
            loaded[2],
            UiEvent::ImeCommit {
                text: "******".into()
            }
        );
        let _ = fs::remove_file(&path);
    }
}
