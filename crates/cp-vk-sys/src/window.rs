//! 100% safe Linux Vulkan window event loop (`winit` + `wgpu` surface)
//! with live `GameInput` (`InputMapper`) and `FrameTimeStats` (`p99`) telemetry.

use crate::VkError;
use crate::input_bridge::{format_hud_title, map_mouse_button, map_winit_key};
use crate::swapchain::SwapchainState;
use cp_config::RuntimeConfig;
use cp_hle::{GamepadState, HostKey, InputMapper};
use cp_mem::FrameTimeStats;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::PhysicalKey;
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

impl WindowConfig {
    /// Builds a [`WindowConfig`] directly from a [`RuntimeConfig`]'s `upscaler` preset (`VK-03`).
    #[must_use]
    pub fn from_runtime_config(cfg: &RuntimeConfig, target_fps: u32) -> Self {
        let profile = cfg.upscaler.to_display_profile(target_fps);
        let [rw, rh] = profile.render_dims;
        let [ow, oh] = profile.output_dims;
        Self {
            title: format!(
                "ArchiBox — Vulkan 1.3 [{:?} {rw}x{rh}->{ow}x{oh}]",
                cfg.upscaler
            ),
            width: ow,
            height: oh,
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
    last_frame: Instant,
    frame_times: FrameTimeStats,
    input: InputMapper,
    last_pad: GamepadState,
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
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                self.handle_key(event_loop, &key_ev);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(key) = map_mouse_button(button) {
                    self.input.set_key(key, state == ElementState::Pressed);
                }
            }
            WindowEvent::RedrawRequested => self.handle_redraw(event_loop),
            _ => {}
        }
    }
}

impl App<'_> {
    fn handle_key(&mut self, event_loop: &ActiveEventLoop, key_ev: &KeyEvent) {
        let PhysicalKey::Code(code) = key_ev.physical_key else {
            return;
        };
        let Some(host_key) = map_winit_key(code) else {
            return;
        };
        let pressed = key_ev.state == ElementState::Pressed;
        self.input.set_key(host_key, pressed);
        if pressed && host_key == HostKey::Escape {
            event_loop.exit();
        }
    }

    fn handle_redraw(&mut self, event_loop: &ActiveEventLoop) {
        let draw_res = self.state.as_ref().map(SwapchainState::draw_frame);
        let Some(res) = draw_res else {
            return;
        };
        if let Err(err) = res {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        let next_title = self.record_frame_telemetry();
        if let Some(st) = &self.state {
            if let Some(title) = next_title {
                st.window.set_title(&title);
            }
            if self.cfg.max_frames.is_some_and(|max| self.frames >= max) {
                event_loop.exit();
            } else {
                st.window.request_redraw();
            }
        }
    }

    fn record_frame_telemetry(&mut self) -> Option<String> {
        let dt_ms = self.last_frame.elapsed().as_secs_f32() * 1000.0;
        self.last_frame = Instant::now();
        self.frame_times.record(dt_ms);
        self.last_pad = self.input.poll_gamepad();
        self.frames += 1;
        self.fps_frames += 1;

        let elapsed = self.fps_start.elapsed().as_secs_f64();
        if elapsed < 0.25 {
            return None;
        }
        let fps = f64::from(self.fps_frames) / elapsed;
        let p99 = self.frame_times.percentiles().map_or(0.0, |(_, _, p)| p);
        self.fps_frames = 0;
        self.fps_start = Instant::now();
        Some(format_hud_title(&self.cfg.title, fps, p99, self.last_pad))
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
    let now = Instant::now();
    let mut app = App {
        cfg,
        shaders: (vs_spirv, ps_spirv),
        state: None,
        frames: 0,
        fps_frames: 0,
        fps_start: now,
        last_frame: now,
        frame_times: FrameTimeStats::new(240),
        input: InputMapper::new(),
        last_pad: GamepadState::default(),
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
