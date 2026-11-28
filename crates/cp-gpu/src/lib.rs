//! End-to-end zero-`unsafe` GPU engine wiring `cp-hle`, `cp-ir`, `cp-cache`, and `cp-vk-sys`.

pub mod boot;
pub mod bvh;
pub mod png;
pub mod prelude;
pub mod replay;
pub mod screenshot;

use cp_cache::{BadCache, CacheKey, SpirvCache};
use cp_config::{DisplayProfile, RuntimeConfig, WaveStrategy};
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::window::{WindowConfig, run_triangle_window};
use cp_vk_sys::{ComputeDevice, GraphicsPassSpec, MrtFrame, PipelineCacheStats, VkError};
use prelude::UploadPrelude;
use std::collections::BTreeMap;

const COMPILER_REV: &str = "cp-ir-0.2";

/// Result of executing a command stream through [`GpuEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecResult {
    /// Final storage buffer contents read back from the GPU.
    pub output: Vec<u32>,
    /// `true` if at least one dispatch hit the on-disk [`SpirvCache`].
    pub cache_hit: bool,
}

/// High-level GPU runtime translating HLE command lists into Vulkan dispatches.
pub struct GpuEngine {
    config: RuntimeConfig,
    cache: SpirvCache,
    bad_cache: Option<BadCache>,
    prelude: UploadPrelude,
    device: ComputeDevice,
    pipelines: BTreeMap<u64, IrProgram>,
}

impl GpuEngine {
    /// Initializes a live Vulkan [`GpuEngine`] for `config` backed by `cache`.
    ///
    /// # Errors
    /// Returns [`VkError`] if no compatible Vulkan adapter is available.
    pub fn new(config: RuntimeConfig, cache: SpirvCache) -> Result<Self, VkError> {
        let device = ComputeDevice::new()?;
        Ok(Self {
            config,
            cache,
            bad_cache: None,
            prelude: UploadPrelude::new(),
            device,
            pipelines: BTreeMap::new(),
        })
    }

    /// Attaches a fingerprinted negative shader cache ([`BadCache`]) to skip known-failing pipelines.
    pub fn attach_bad_cache(&mut self, bad_cache: BadCache) {
        self.bad_cache = Some(bad_cache);
    }

    /// Returns mutable access to the submission-prelude texture upload tracker.
    pub const fn prelude_mut(&mut self) -> &mut UploadPrelude {
        &mut self.prelude
    }

    /// Registers a pure [`IrProgram`] under `pipeline_id`.
    pub fn register_pipeline(&mut self, pipeline_id: u64, program: IrProgram) {
        self.pipelines.insert(pipeline_id, program);
    }

    /// Returns persistent Vulkan pipeline cache hit/miss telemetry (`VK-02`).
    #[must_use]
    pub fn pipeline_cache_stats(&self) -> PipelineCacheStats {
        self.device.pipeline_cache_stats()
    }

    /// Executes a sequence of HLE [`GpuCmd`]s against an initial `u32` storage buffer,
    /// batching all dispatches into a single Vulkan submission (`VK-02`).
    ///
    /// # Errors
    /// Returns [`VkError`] if no pipeline is bound, a shader is blacklisted, or Vulkan fails.
    pub fn execute_compute(&self, cmds: &[GpuCmd], ssbo: &[u32]) -> Result<ExecResult, VkError> {
        let mut bound: Option<u64> = None;
        let mut any_hit = false;
        let mut batch: Vec<(Vec<u32>, u32)> = Vec::new();

        for cmd in cmds {
            match *cmd {
                GpuCmd::SetPipeline(id) => bound = Some(id),
                GpuCmd::Dispatch([gx, _, _]) => {
                    let id = bound.ok_or_else(|| VkError {
                        message: String::from("Dispatch called with no bound pipeline"),
                    })?;
                    let (spirv, hit) = self.compile_or_load(id)?;
                    any_hit |= hit;
                    batch.push((spirv, gx));
                }
                GpuCmd::DispatchMesh(_)
                | GpuCmd::DrawInstanced(_, _)
                | GpuCmd::ExecuteIndirect { .. }
                | GpuCmd::IndirectBarrier => {}
            }
        }
        let refs: Vec<(&[u32], u32)> = batch.iter().map(|(s, gx)| (s.as_slice(), *gx)).collect();
        let output = self.device.dispatch_batch_u32(&refs, ssbo)?;
        Ok(ExecResult {
            output,
            cache_hit: any_hit,
        })
    }

    /// Returns the resolved [`DisplayProfile`] for this engine's `RuntimeConfig::upscaler` (`VK-03`).
    #[must_use]
    pub const fn display_profile(&self, target_fps: u32) -> DisplayProfile {
        self.config.upscaler.to_display_profile(target_fps)
    }

    /// Builds a [`WindowConfig`] wired to this engine's `RuntimeConfig::upscaler` (`VK-03`).
    #[must_use]
    pub fn window_config(&self, target_fps: u32) -> WindowConfig {
        WindowConfig::from_runtime_config(&self.config, target_fps)
    }

    /// Executes an indexed, depth-tested, textured 2x-MRT Vulkan graphics pass (`VK-01`).
    ///
    /// # Errors
    /// Returns [`VkError`] if parameters are invalid or GPU readback fails.
    pub fn render_indexed_scene(&self, spec: &GraphicsPassSpec<'_>) -> Result<MrtFrame, VkError> {
        self.device.render_indexed_scene(spec)
    }

    /// Launches the native `winit` Vulkan swapchain window using this engine's upscaler preset (`VK-03`).
    ///
    /// # Errors
    /// Returns [`VkError`] if window creation or surface presentation fails.
    pub fn run_swapchain_window(
        &self,
        vs_spirv: &[u32],
        ps_spirv: &[u32],
        target_fps: u32,
    ) -> Result<u32, VkError> {
        run_triangle_window(self.window_config(target_fps), vs_spirv, ps_spirv)
    }

    /// Renders a 3-vertex fullscreen/triangle pass via SPIR-V `VS` + `PS`
    /// into an offscreen `Rgba8Unorm` target and returns the rendered pixels.
    ///
    /// # Errors
    /// Returns [`VkError`] if graphics pipeline creation or readback fails.
    pub fn render_triangle(
        &self,
        vs_spirv: &[u32],
        ps_spirv: &[u32],
        dims: [u32; 2],
    ) -> Result<Vec<[u8; 4]>, VkError> {
        self.device.render_triangle_rgba8(vs_spirv, ps_spirv, dims)
    }

    fn compile_or_load(&self, pipeline_id: u64) -> Result<(Vec<u32>, bool), VkError> {
        let program = self.pipelines.get(&pipeline_id).ok_or_else(|| VkError {
            message: format!("unknown pipeline id {pipeline_id}"),
        })?;
        let tag = match self.config.wave_strategy {
            WaveStrategy::PairedWave32 => "wave32-paired",
            WaveStrategy::NativeWave64 => "wave64-native",
        };
        let ir_bytes = serialize_ir_key(program);
        let key = CacheKey::compute(&ir_bytes, tag, COMPILER_REV);
        if self.bad_cache.as_ref().is_some_and(|b| b.is_bad(key)) {
            return Err(VkError {
                message: format!("pipeline {pipeline_id} is blacklisted in BadCache"),
            });
        }
        if let Some(cached) = self.cache.get(key) {
            return Ok((cached, true));
        }
        let lowered = match self.config.wave_strategy {
            WaveStrategy::PairedWave32 => pair_wave64_for_wave32(program),
            WaveStrategy::NativeWave64 => program.clone(),
        };
        let spirv = emit_spirv(&lowered);
        let _ = self.cache.put(key, &spirv);
        Ok((spirv, false))
    }
}

fn serialize_ir_key(program: &IrProgram) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 + program.ops.len() * 16);
    for dim in program.local_size {
        bytes.extend_from_slice(&dim.to_le_bytes());
    }
    for op in &program.ops {
        encode_op_key(&mut bytes, *op);
    }
    bytes
}

fn encode_op_key(out: &mut Vec<u8>, op: IrOp) {
    let text = format!("{op:?}");
    out.extend_from_slice(&u32::try_from(text.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}
