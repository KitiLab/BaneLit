use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use accesskit_winit::Adapter;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use crate::a11y_bridge::build_accesskit_tree_update;
use crate::app::BaneLitApp;
use crate::events::{SpecialKey, UiEvent, save_events};

struct ShellRunner {
    app: BaneLitApp,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    a11y: Option<Adapter>,
    proxy: EventLoopProxy<accesskit_winit::Event>,
    modifiers: ModifiersState,
    cursor_pos: (i32, i32),
    record_path: Option<PathBuf>,
    title: String,
    launched_at: Instant,
    t_resumed: Option<f64>,
    printed_startup: bool,
    surface_size: (u32, u32),
    pending_scroll_y: f64,
}

impl ShellRunner {
    fn present(&mut self) {
        let dy = self.pending_scroll_y.trunc() as i32;
        if dy != 0 {
            self.pending_scroll_y -= dy as f64;
            self.app.handle_event(UiEvent::Scroll { dy });
        }
        let repainted = self.app.render_if_needed();
        if !repainted && self.printed_startup {
            return;
        }
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let w = self.app.fb.width;
        let h = self.app.fb.height;
        let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) else {
            return;
        };
        if self.surface_size != (w, h) {
            if surface.resize(nw, nh).is_err() {
                return;
            }
            self.surface_size = (w, h);
        }
        if let Ok(mut buf) = surface.buffer_mut() {
            for (dst, px) in buf.iter_mut().zip(self.app.fb.pixels.as_chunks::<4>().0) {
                *dst = ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32);
            }
            let _ = buf.present();
            if !self.printed_startup {
                self.printed_startup = true;
                if std::env::var_os("BANELIT_BENCH_STARTUP").is_some() {
                    eprintln!(
                        "NOTES_VISIBLE startup_ms={:.2} resumed_ms={:.2}",
                        self.launched_at.elapsed().as_secs_f64() * 1000.0,
                        self.t_resumed.unwrap_or(0.0)
                    );
                }
            }
        }
    }
}

impl ApplicationHandler<accesskit_winit::Event> for ShellRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            self.t_resumed = Some(self.launched_at.elapsed().as_secs_f64() * 1000.0);
            let t_win = Instant::now();
            let attrs = Window::default_attributes()
                .with_title(&self.title)
                .with_visible(false)
                .with_inner_size(LogicalSize::new(self.app.fb.width, self.app.fb.height));
            let win = Rc::new(event_loop.create_window(attrs).expect("create window"));
            let adapter = Adapter::with_event_loop_proxy(&win, self.proxy.clone());
            win.set_visible(true);
            let win_ms = t_win.elapsed().as_secs_f64() * 1000.0;
            let t_sb = Instant::now();
            let ctx = softbuffer::Context::new(win.clone()).expect("softbuffer context");
            let surface = softbuffer::Surface::new(&ctx, win.clone()).expect("softbuffer surface");
            let sb_ms = t_sb.elapsed().as_secs_f64() * 1000.0;
            let sf = (win.scale_factor() * 64.0).round() as i32;
            if sf >= 64 && sf != self.app.scale_factor.raw() {
                self.app
                    .handle_event(UiEvent::SetScaleFactor { raw_fx: sf });
            }
            self.window = Some(win);
            self.surface = Some(surface);
            self.a11y = Some(adapter);
            let t_pres = Instant::now();
            self.present();
            let pres_ms = t_pres.elapsed().as_secs_f64() * 1000.0;
            if let Some(w) = &self.window {
                w.set_ime_allowed(true);
                if let Some((cx, cy, cw, ch)) = self.app.ime_cursor_rect {
                    w.set_ime_cursor_area(PhysicalPosition::new(cx, cy), PhysicalSize::new(cw, ch));
                }
            }
            if std::env::var_os("BANELIT_BENCH_STARTUP").is_some() {
                eprintln!("stages win_ms={win_ms:.2} sb_ms={sb_ms:.2} present_ms={pres_ms:.2}");
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: accesskit_winit::Event) {
        match event.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => {
                if let Some(adapter) = &mut self.a11y {
                    let doc = &self.app.state.doc;
                    let layout = self.app.layout.as_ref();
                    let focus = self.app.interaction.focused;
                    adapter.update_if_active(|| build_accesskit_tree_update(doc, layout, focus));
                }
            }
            accesskit_winit::WindowEvent::ActionRequested(req) => {
                let nid = banelit_core::dom::NodeId(req.target.0 as usize);
                if req.action == accesskit::Action::Focus {
                    self.app.interaction.focused = Some(nid);
                    if let Some(w) = &self.window {
                        w.set_ime_allowed(true);
                    }
                } else if req.action == accesskit::Action::Click {
                    let _ = self
                        .app
                        .js
                        .dispatch_event(nid, "click", &mut self.app.state);
                    self.app.relayout_if_needed();
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                } else if req.action == accesskit::Action::SetValue
                    && let Some(accesskit::ActionData::Value(val)) = req.data
                {
                    let val_str = val.to_string();
                    self.app.state.doc.set_attribute(nid, "value", &val_str);
                    if let Some(ed) = self.app.editors.get_mut(&nid) {
                        *ed = crate::editor::TextEditor::new(&val_str);
                    }
                    let _ = self
                        .app
                        .js
                        .dispatch_event(nid, "input", &mut self.app.state);
                    self.app.relayout_if_needed();
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(w), Some(adapter)) = (&self.window, &mut self.a11y) {
            adapter.process_event(w, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                if let Some(path) = &self.record_path {
                    let _ = save_events(path, &self.app.recorded_events);
                }
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                self.present();
            }
            WindowEvent::DroppedFile(path) => {
                self.app.handle_event(UiEvent::DropFile {
                    path: path.to_string_lossy().into_owned(),
                });
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let sf = (scale_factor * 64.0).round() as i32;
                if sf >= 64 {
                    self.app
                        .handle_event(UiEvent::SetScaleFactor { raw_fx: sf });
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                if size.width != self.app.fb.width || size.height != self.app.fb.height {
                    self.app.handle_event(UiEvent::Resize {
                        w: size.width,
                        h: size.height,
                    });
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_pos = (position.x as i32, position.y as i32);
                self.app.handle_event(UiEvent::MouseMove {
                    x: self.cursor_pos.0,
                    y: self.cursor_pos.1,
                });
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.app.handle_event(UiEvent::Click {
                    x: self.cursor_pos.0,
                    y: self.cursor_pos.1,
                });
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.app.handle_event(UiEvent::MouseUp {
                    x: self.cursor_pos.0,
                    y: self.cursor_pos.1,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (-y as f64) * 32.0,
                    MouseScrollDelta::PixelDelta(pos) => -pos.y,
                };
                self.pending_scroll_y += dy;
                if self.pending_scroll_y.abs() >= 1.0
                    && let Some(w) = &self.window
                {
                    w.request_redraw();
                }
            }
            WindowEvent::Ime(ime) => {
                match ime {
                    Ime::Preedit(text, _) => {
                        self.app.handle_event(UiEvent::ImePreedit { text });
                    }
                    Ime::Commit(text) => {
                        self.app.handle_event(UiEvent::ImeCommit { text });
                    }
                    _ => {}
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let cmd = self.modifiers.super_key() || self.modifiers.control_key();
                let shift = self.modifiers.shift_key();
                let ui_ev = match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Backspace,
                        shift,
                    }),
                    Key::Named(NamedKey::Delete) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Delete,
                        shift,
                    }),
                    Key::Named(NamedKey::Enter) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Enter,
                        shift,
                    }),
                    Key::Named(NamedKey::Escape) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Escape,
                        shift,
                    }),
                    Key::Named(NamedKey::ArrowUp) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Up,
                        shift,
                    }),
                    Key::Named(NamedKey::ArrowDown) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Down,
                        shift,
                    }),
                    Key::Named(NamedKey::ArrowLeft) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Left,
                        shift,
                    }),
                    Key::Named(NamedKey::ArrowRight) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Right,
                        shift,
                    }),
                    Key::Named(NamedKey::Home) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Home,
                        shift,
                    }),
                    Key::Named(NamedKey::End) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::End,
                        shift,
                    }),
                    Key::Named(NamedKey::Tab) => Some(UiEvent::KeySpecial {
                        key: SpecialKey::Tab,
                        shift,
                    }),
                    Key::Character(s) if cmd => match s.as_str() {
                        "c" | "C" => Some(UiEvent::KeySpecial {
                            key: SpecialKey::Copy,
                            shift,
                        }),
                        "x" | "X" => Some(UiEvent::KeySpecial {
                            key: SpecialKey::Cut,
                            shift,
                        }),
                        "v" | "V" => Some(UiEvent::KeySpecial {
                            key: SpecialKey::Paste,
                            shift,
                        }),
                        "z" | "Z" if shift => Some(UiEvent::KeySpecial {
                            key: SpecialKey::Redo,
                            shift,
                        }),
                        "z" | "Z" => Some(UiEvent::KeySpecial {
                            key: SpecialKey::Undo,
                            shift,
                        }),
                        "a" | "A" => Some(UiEvent::KeySpecial {
                            key: SpecialKey::SelectAll,
                            shift,
                        }),
                        other => Some(UiEvent::Shortcut {
                            combo: format!("mod+{}", other.to_ascii_lowercase()),
                        }),
                    },
                    Key::Character(s) => s.chars().next().map(|ch| UiEvent::KeyChar { ch }),
                    Key::Named(NamedKey::Space) => Some(UiEvent::KeyChar { ch: ' ' }),
                    _ => None,
                };
                if let Some(ev) = ui_ev {
                    self.app.handle_event(ev);
                    if let Some(w) = &self.window {
                        if let Some((cx, cy, cw, ch)) = self.app.ime_cursor_rect {
                            w.set_ime_cursor_area(
                                PhysicalPosition::new(cx, cy),
                                PhysicalSize::new(cw, ch),
                            );
                        }
                        w.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.pump_async()
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
        if let Some(delay) = self.app.next_timer_delay_ms() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + std::time::Duration::from_millis(delay.max(1)),
            ));
        } else if !self.app.state.pending_fetches.is_empty() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + std::time::Duration::from_millis(16),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

pub fn run_window(
    app: BaneLitApp,
    title: &str,
    record_path: Option<PathBuf>,
) -> Result<(), String> {
    crate::events::install_crash_trace_hook_from_env();
    let event_loop = EventLoop::<accesskit_winit::Event>::with_user_event()
        .build()
        .map_err(|e| format!("event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let resolved_title = app.document_title().unwrap_or_else(|| title.to_string());
    let mut runner = ShellRunner {
        app,
        window: None,
        surface: None,
        a11y: None,
        proxy,
        modifiers: ModifiersState::default(),
        cursor_pos: (0, 0),
        record_path,
        title: resolved_title,
        launched_at: Instant::now(),
        t_resumed: None,
        printed_startup: false,
        surface_size: (0, 0),
        pending_scroll_y: 0.0,
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|e| format!("run_app: {e}"))
}
