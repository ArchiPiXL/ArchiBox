//! 100% safe Vulkan headless compute runner for `clean-port`.
//!
//! Uses `wgpu`'s Vulkan backend with native SPIR-V ingestion so the entire
//! workspace maintains `unsafe_code = "forbid"` with zero `unsafe` blocks.

pub mod graphics;
mod graphics_io;
pub mod input_bridge;
mod pipeline_cache;
mod render;
mod swapchain;
pub mod window;

pub use graphics::{GraphicsPassSpec, MrtFrame, SampledTexture2D, SceneUniform, SceneVertex};
pub use pipeline_cache::PipelineCacheStats;

use core::fmt;
use pipeline_cache::VkPipelineCache;
use std::sync::{Mutex, mpsc};
use wgpu::{
    Backends, BindGroupDescriptor, BindGroupEntry, BufferDescriptor, BufferUsages,
    CommandEncoderDescriptor, ComputePassDescriptor, DeviceDescriptor, Instance,
    InstanceDescriptor, MapMode, PowerPreference, RequestAdapterOptions,
};

/// Hardware Vulkan 1.3+ capabilities queried from the selected adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceCapabilities {
    /// Supports bindless texture arrays (`VK_EXT_descriptor_indexing`).
    pub bindless_descriptors: bool,
    /// Supports hardware ray queries (`VK_KHR_ray_query`).
    pub ray_query: bool,
    /// Supports multi-draw indirect execution.
    pub multi_draw_indirect: bool,
    /// Maximum simultaneous MRT color attachments.
    pub max_color_attachments: u32,
    /// Maximum storage buffers per shader stage.
    pub max_storage_buffers: u32,
}

/// Metadata about the selected Vulkan GPU adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Human-readable GPU adapter name.
    pub name: String,
    /// PCI vendor identifier (`0x10DE` NVIDIA, `0x1002` AMD, `0x8086` Intel).
    pub vendor_id: u32,
    /// Hardware subgroup (wave) lane count (32 on NVIDIA Ada, 64 on AMD).
    pub subgroup_size: u32,
    /// Queried Vulkan 1.3+ extension and limit capabilities.
    pub capabilities: DeviceCapabilities,
}

/// Failure returned by the Vulkan compute runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VkError {
    /// Human-readable diagnostic message.
    pub message: String,
}

impl VkError {
    pub(crate) fn new(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
        }
    }
}

impl fmt::Display for VkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for VkError {}

/// Safe headless Vulkan compute device for executing SPIR-V 1.6 shaders.
pub struct ComputeDevice {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: DeviceInfo,
    pipeline_cache: VkPipelineCache,
}

static VK_INIT_LOCK: Mutex<()> = Mutex::new(());

impl ComputeDevice {
    /// Initializes the Vulkan backend and opens the highest-performance GPU.
    ///
    /// # Errors
    /// Returns [`VkError`] if no Vulkan compute adapter is available.
    pub fn new() -> Result<Self, VkError> {
        let _guard = VK_INIT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| VkError::new("no Vulkan compute adapter found"))?;
        let raw_info = adapter.get_info();
        let limits = adapter.limits();
        let features = adapter.features();
        let info = DeviceInfo {
            name: raw_info.name,
            vendor_id: raw_info.vendor,
            subgroup_size: limits.min_subgroup_size.max(32),
            capabilities: DeviceCapabilities {
                bindless_descriptors: features.contains(wgpu::Features::TEXTURE_BINDING_ARRAY),
                ray_query: features.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY),
                multi_draw_indirect: features.contains(wgpu::Features::MULTI_DRAW_INDIRECT),
                max_color_attachments: limits.max_color_attachments,
                max_storage_buffers: limits.max_storage_buffers_per_shader_stage,
            },
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default(), None))
                .map_err(|err| VkError::new(format!("request_device failed: {err}")))?;
        Ok(Self {
            device,
            queue,
            info,
            pipeline_cache: VkPipelineCache::new(),
        })
    }

    /// Returns hardware metadata for the active GPU.
    #[must_use]
    pub const fn info(&self) -> &DeviceInfo {
        &self.info
    }

    /// Returns persistent Vulkan pipeline cache hit/miss statistics (`VK-02`).
    #[must_use]
    pub fn pipeline_cache_stats(&self) -> PipelineCacheStats {
        self.pipeline_cache.stats()
    }

    /// Executes a SPIR-V 1.6 compute shader against a single `u32` storage
    /// buffer (set 0, binding 0) and returns the resulting buffer contents.
    ///
    /// # Errors
    /// Returns [`VkError`] if shader compilation, dispatch, or readback fails.
    pub fn dispatch_u32(
        &self,
        spirv: &[u32],
        input: &[u32],
        groups_x: u32,
    ) -> Result<Vec<u32>, VkError> {
        self.dispatch_batch_u32(&[(spirv, groups_x)], input)
    }

    /// Encodes a batch of `(spirv, groups_x)` compute dispatches into a single Vulkan
    /// command encoder and submission, reusing cached pipelines with one readback stall (`VK-02`).
    ///
    /// # Errors
    /// Returns [`VkError`] if buffer creation or GPU readback fails.
    pub fn dispatch_batch_u32(
        &self,
        dispatches: &[(&[u32], u32)],
        input: &[u32],
    ) -> Result<Vec<u32>, VkError> {
        if dispatches.is_empty() {
            return Ok(input.to_vec());
        }
        let byte_len = u64::try_from(input.len().saturating_mul(4))
            .map_err(|_| VkError::new("buffer size overflow"))?
            .max(4);
        let storage = self.create_storage_buffer(byte_len, input);
        let staging = self.device.create_buffer(&BufferDescriptor {
            label: Some("cp-readback"),
            size: byte_len,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let buffers = ComputeBuffers {
            storage: &storage,
            staging: &staging,
        };
        self.submit_compute_batch(dispatches, buffers);
        self.read_staging(&staging, input.len())
    }

    /// Renders a 3-vertex triangle using SPIR-V `vs_spirv` and `ps_spirv` into
    /// an offscreen `Rgba8Unorm` target of `dims` (`[width, height]`) and
    /// returns the rendered pixels.
    ///
    /// # Errors
    /// Returns [`VkError`] if pipeline creation or texture readback fails.
    pub fn render_triangle_rgba8(
        &self,
        vs_spirv: &[u32],
        ps_spirv: &[u32],
        dims: [u32; 2],
    ) -> Result<Vec<[u8; 4]>, VkError> {
        render::render_triangle(&self.device, &self.queue, (vs_spirv, ps_spirv), dims)
    }

    /// Executes an indexed, depth-tested, textured 2x-MRT Vulkan graphics pass (`VK-01`).
    ///
    /// # Errors
    /// Returns [`VkError`] if parameters are invalid or GPU readback fails.
    pub fn render_indexed_scene(&self, spec: &GraphicsPassSpec<'_>) -> Result<MrtFrame, VkError> {
        graphics::render_indexed_scene(&self.device, &self.queue, spec)
    }

    fn create_storage_buffer(&self, byte_len: u64, input: &[u32]) -> wgpu::Buffer {
        let storage = self.device.create_buffer(&BufferDescriptor {
            label: Some("cp-ssbo"),
            size: byte_len,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let raw_bytes: Vec<u8> = input.iter().flat_map(|w| w.to_le_bytes()).collect();
        self.queue.write_buffer(&storage, 0, &raw_bytes);
        storage
    }

    fn submit_compute_batch(&self, dispatches: &[(&[u32], u32)], buffers: ComputeBuffers<'_>) {
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        for &(spirv, groups_x) in dispatches {
            let pipeline = self.pipeline_cache.get_or_create_compute(&self.device, spirv);
            let bind_group = self.device.create_bind_group(&BindGroupDescriptor {
                label: Some("cp-bg"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: buffers.storage.as_entire_binding(),
                }],
            });
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(groups_x, 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            buffers.storage,
            0,
            buffers.staging,
            0,
            buffers.staging.size(),
        );
        self.queue.submit(Some(encoder.finish()));
    }

    fn read_staging(&self, staging: &wgpu::Buffer, count: usize) -> Result<Vec<u32>, VkError> {
        let slice = staging.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|err| VkError::new(format!("readback channel error: {err}")))?
            .map_err(|err| VkError::new(format!("buffer map failed: {err}")))?;
        let data = slice.get_mapped_range();
        let out: Vec<u32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .take(count)
            .map(|&chunk| u32::from_le_bytes(chunk))
            .collect();
        drop(data);
        staging.unmap();
        Ok(out)
    }
}

#[derive(Clone, Copy)]
struct ComputeBuffers<'a> {
    storage: &'a wgpu::Buffer,
    staging: &'a wgpu::Buffer,
}
