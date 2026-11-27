//! 100% safe Linux Vulkan window event loop (`winit` + `wgpu` surface).

use crate::VkError;
use crate::swapchain::SwapchainState;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Configuration for the native Vulkan swapchain window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    /// Window title bar text.
    pub title: String,
    /// Initial width in logical pixels.
    pub width: u32,
    /// Initial height in logical pixels.
    pub height: u32,
    /// Optional frame limit before closing automatically (`None` = run until closed).
    pub max_frames: Option<u32>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: String::from("ArchiBox — Native Vulkan 1.3"),
            width: 1280,
            height: 720,
            max_frames: None,
        }
    }
}

struct App<'a> {
    cfg: WindowConfig,
    shaders: (&'a [u32], &'a [u32]),
    state: Option<SwapchainState>,
    frames: u32,
    fps_frames: u32,
    fps_start: Instant,
    error: Option<VkError>,
}

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.cfg.title.clone())
            .with_inner_size(LogicalSize::new(self.cfg.width, self.cfg.height));
        match event_loop.create_window(attrs) {
            Ok(win) => match SwapchainState::init(Arc::new(win), self.shaders) {
                Ok(st) => {
                    st.window.request_redraw();
                    self.state = Some(st);
                }
                Err(err) => {
                    self.error = Some(err);
                    event_loop.exit();
                }
            },
            Err(err) => {
                self.error = Some(VkError::new(format!("create_window failed: {err}")));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(sz) => {
                if let Some(st) = &mut self.state {
                    st.resize(sz.width, sz.height);
                }
            }
            WindowEvent::RedrawRequested => self.handle_redraw(event_loop),
            _ => {}
        }
    }
}

impl App<'_> {
    fn handle_redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(st) = &self.state else {
            return;
        };
        if let Err(err) = st.draw_frame() {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        self.frames += 1;
        self.fps_frames += 1;
        let elapsed = self.fps_start.elapsed().as_secs_f64();
        if elapsed >= 0.5 {
            let fps = f64::from(self.fps_frames) / elapsed;
            st.window
                .set_title(&format!("{} | {fps:.0} FPS", self.cfg.title));
            self.fps_frames = 0;
            self.fps_start = Instant::now();
        }
        if self.cfg.max_frames.is_some_and(|max| self.frames >= max) {
            event_loop.exit();
        } else {
            st.window.request_redraw();
        }
    }
}

/// Opens a native Wayland/X11 Vulkan window and presents raw SPIR-V `VS`+`PS` frames.
///
/// # Errors
/// Returns [`VkError`] if the event loop, window, or Vulkan swapchain fails.
pub fn run_triangle_window(
    cfg: WindowConfig,
    vs_spirv: &[u32],
    ps_spirv: &[u32],
) -> Result<u32, VkError> {
    let event_loop = EventLoop::new()
        .map_err(|e| VkError::new(format!("event_loop creation failed: {e}")))?;
    let mut app = App {
        cfg,
        shaders: (vs_spirv, ps_spirv),
        state: None,
        frames: 0,
        fps_frames: 0,
        fps_start: Instant::now(),
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| VkError::new(format!("event_loop run failed: {e}")))?;
    if let Some(err) = app.error {
        return Err(err);
    }
    Ok(app.frames)
}
