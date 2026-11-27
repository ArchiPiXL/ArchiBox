//! 100% safe Linux Vulkan window swapchain (`winit` + `wgpu` surface).

use crate::VkError;
use crate::render::create_triangle_pipeline;
use std::sync::Arc;
use wgpu::{
    Backends, Color, CommandEncoderDescriptor, Device, DeviceDescriptor, Instance,
    InstanceDescriptor, LoadOp, Operations, PowerPreference, Queue, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, RequestAdapterOptions, StoreOp, Surface,
    SurfaceConfiguration, TextureViewDescriptor,
};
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

struct SwapchainState {
    window: Arc<Window>,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    device: Device,
    queue: Queue,
    pipeline: RenderPipeline,
}

impl SwapchainState {
    fn init(
        window: Arc<Window>,
        shaders: (&[u32], &[u32]),
    ) -> Result<Self, VkError> {
        let size = window.inner_size();
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN,
            ..Default::default()
        });
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| VkError::new(format!("create_surface failed: {e}")))?;
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| VkError::new("no Vulkan adapter supports this window surface"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default(), None))
                .map_err(|e| VkError::new(format!("request_device failed: {e}")))?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .first()
            .copied()
            .ok_or_else(|| VkError::new("surface reports no supported formats"))?;
        let config = SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: Vec::new(),
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let pipeline = create_triangle_pipeline(&device, shaders, format);
        Ok(Self {
            window,
            surface,
            config,
            device,
            queue,
            pipeline,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    fn draw_frame(&self) -> Result<(), VkError> {
        let frame = self
            .surface
            .get_current_texture()
            .map_err(|e| VkError::new(format!("swapchain acquire failed: {e}")))?;
        let view = frame.texture.create_view(&TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("cp-swapchain-pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        Ok(())
    }
}

struct App<'a> {
    cfg: WindowConfig,
    shaders: (&'a [u32], &'a [u32]),
    state: Option<SwapchainState>,
    frames: u32,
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
