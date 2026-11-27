//! Pure-Rust Vulkan compute & graphics orchestrator bridging `cp-pe`, `cp-hle`, `cp-ir`, `cp-cache`, and `cp-vk-sys`.

pub mod boot;
mod png;
pub mod prelude;
pub mod replay;
pub mod screenshot;

use cp_cache::{CacheKey, SpirvCache};
use cp_config::{RuntimeConfig, WaveStrategy};
use cp_hle::GpuCmd;
use cp_ir::{IrProgram, emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::{ComputeDevice, VkError};
use std::collections::BTreeMap;

const COMPILER_REV: &str = "cp-ir-spirv-v1";

/// Execution telemetry returned by [`GpuEngine::execute_compute`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecResult {
    /// Output storage buffer contents after GPU execution.
    pub output: Vec<u32>,
    /// True if the SPIR-V binary was served from the BLAKE3 disk cache.
    pub cache_hit: bool,
}

/// High-level GPU engine managing cached SPIR-V pipelines and Vulkan dispatches.
pub struct GpuEngine {
    device: ComputeDevice,
    cache: SpirvCache,
    config: RuntimeConfig,
    pipelines: BTreeMap<u64, IrProgram>,
}

impl GpuEngine {
    /// Creates a new GPU engine with the given hardware profile and SPIR-V cache.
    ///
    /// # Errors
    /// Returns [`VkError`] if the Vulkan compute device cannot be initialized.
    pub fn new(config: RuntimeConfig, cache: SpirvCache) -> Result<Self, VkError> {
        Ok(Self {
            device: ComputeDevice::new()?,
            cache,
            config,
            pipelines: BTreeMap::new(),
        })
    }

    /// Registers a compute pipeline under `pipeline_id`.
    pub fn register_pipeline(&mut self, pipeline_id: u64, program: IrProgram) {
        self.pipelines.insert(pipeline_id, program);
    }

    /// Executes a closed [`cp_hle::ThinCommandList`] command slice against `ssbo`.
    ///
    /// # Errors
    /// Returns [`VkError`] if no pipeline is bound or Vulkan execution fails.
    pub fn execute_compute(&self, cmds: &[GpuCmd], ssbo: &[u32]) -> Result<ExecResult, VkError> {
        let mut bound: Option<u64> = None;
        let mut current = ssbo.to_vec();
        let mut any_hit = false;

        for cmd in cmds {
            match *cmd {
                GpuCmd::SetPipeline(id) => bound = Some(id),
                GpuCmd::Dispatch([gx, _, _]) => {
                    let id = bound.ok_or_else(|| VkError {
                        message: String::from("Dispatch called with no bound pipeline"),
                    })?;
                    let (spirv, hit) = self.compile_or_load(id)?;
                    any_hit |= hit;
                    current = self.device.dispatch_u32(&spirv, &current, gx)?;
                }
                GpuCmd::DispatchMesh(_)
                | GpuCmd::DrawInstanced(_, _)
                | GpuCmd::ExecuteIndirect { .. }
                | GpuCmd::IndirectBarrier => {}
            }
        }
        Ok(ExecResult {
            output: current,
            cache_hit: any_hit,
        })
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
        let key = CacheKey::compute(&pipeline_id.to_le_bytes(), tag, COMPILER_REV);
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
