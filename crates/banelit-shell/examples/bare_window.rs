use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct BareApp {
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    launched: Instant,
    printed: bool,
}

impl ApplicationHandler for BareApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("Bare winit+softbuffer")
                .with_inner_size(LogicalSize::new(1280u32, 720u32));
            let win = Rc::new(event_loop.create_window(attrs).unwrap());
            let ctx = softbuffer::Context::new(win.clone()).unwrap();
            let mut surface = softbuffer::Surface::new(&ctx, win.clone()).unwrap();
            let sz = win.inner_size();
            if let (Some(w), Some(h)) = (NonZeroU32::new(sz.width), NonZeroU32::new(sz.height)) {
                let _ = surface.resize(w, h);
                if let Ok(mut buf) = surface.buffer_mut() {
                    buf.fill(0x00FF_FFFF);
                    let _ = buf.present();
                }
            }
            if !self.printed {
                self.printed = true;
                eprintln!(
                    "bare_startup_ms={:.2}",
                    self.launched.elapsed().as_secs_f64() * 1000.0
                );
            }
            self.window = Some(win);
            self.surface = Some(surface);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = BareApp {
        window: None,
        surface: None,
        launched: Instant::now(),
        printed: false,
    };
    let _ = event_loop.run_app(&mut app);
}
