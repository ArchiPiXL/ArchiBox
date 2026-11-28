//! Typed hardware profiles and runtime configuration for `clean-port`.
//!
//! Replaces ad-hoc environment-variable sprawl with explicit, inspectable
//! profiles tailored to the host GPU, CPU, OS, and memory limits.

mod upscaler;

pub use upscaler::{DisplayProfile, UpscalerPreset};

/// Host GPU vendor class used to select optimal shader and Vulkan paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuVendor {
    /// NVIDIA GPUs (native Wave32, Ada/Ampere/Blackwell RT cores).
    Nvidia,
    /// AMD RDNA GPUs (native Wave32 and Wave64, RDNA float semantics).
    Amd,
    /// Intel Arc / integrated GPUs (Wave8/16/32).
    Intel,
    /// Unknown or software fallback device.
    Other,
}

/// Strategy for lowering console Wave64 compute shaders on the host GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveStrategy {
    /// Execute console Wave64 natively using host 64-lane subgroups.
    NativeWave64,
    /// Pair two console lanes per host lane on Wave32 hardware (NVIDIA Ada).
    PairedWave32,
}

/// Strategy for console ray-tracing (`image_bvh*_intersect_ray`) execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RayTracingMode {
    /// Skip RT passes and use ambient lighting stand-in.
    Disabled,
    /// Bit-exact inline SPIR-V BVH traversal (portable fallback).
    SoftwareEmulated,
    /// Hardware-accelerated `VK_KHR_ray_query` on host RT cores.
    HardwareRayQuery,
}

/// Memory budget ceilings in mebibytes to prevent host swap thrashing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryBudget {
    /// Soft cap on host private RAM for shadow/staging buffers (MiB).
    pub max_host_ram_mib: u32,
    /// Soft cap on device VRAM for resident textures and buffers (MiB).
    pub max_vram_mib: u32,
    /// Prefer `VK_EXT_external_memory_host` zero-copy mapping when available.
    pub prefer_zero_copy: bool,
}

/// Complete, immutable runtime configuration for a `clean-port` session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// Detected or overridden host GPU vendor.
    pub gpu_vendor: GpuVendor,
    /// Subgroup strategy for Wave64 console shaders.
    pub wave_strategy: WaveStrategy,
    /// Ray-tracing execution backend.
    pub ray_tracing: RayTracingMode,
    /// Active resolution/upscaler preset.
    pub upscaler: UpscalerPreset,
    /// Enable cached `clzero` trap emulation for non-AMD (Intel) CPUs.
    pub emulate_clzero: bool,
    /// Enable declarative "porting, not emulating" renderer patches.
    pub enable_port_patches: bool,
    /// Host RAM and VRAM ceilings.
    pub memory: MemoryBudget,
}

impl RuntimeConfig {
    /// Preset tuned for Linux + Intel CPU + NVIDIA Ada 16 GB VRAM + 30 GiB RAM.
    #[must_use]
    pub const fn linux_nvidia_ada_30g() -> Self {
        Self {
            gpu_vendor: GpuVendor::Nvidia,
            wave_strategy: WaveStrategy::PairedWave32,
            ray_tracing: RayTracingMode::HardwareRayQuery,
            upscaler: UpscalerPreset::Quality,
            emulate_clzero: true,
            enable_port_patches: true,
            memory: MemoryBudget {
                max_host_ram_mib: 20_480,
                max_vram_mib: 13_312,
                prefer_zero_copy: true,
            },
        }
    }

    /// Preset tuned for AMD RDNA2/3/4 GPUs with native Wave64 support.
    #[must_use]
    pub const fn amd_rdna_native(ram_mib: u32, vram_mib: u32) -> Self {
        Self {
            gpu_vendor: GpuVendor::Amd,
            wave_strategy: WaveStrategy::NativeWave64,
            ray_tracing: RayTracingMode::SoftwareEmulated,
            upscaler: UpscalerPreset::Balanced,
            emulate_clzero: false,
            enable_port_patches: true,
            memory: MemoryBudget {
                max_host_ram_mib: ram_mib,
                max_vram_mib: vram_mib,
                prefer_zero_copy: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GpuVendor, RayTracingMode, RuntimeConfig, UpscalerPreset, WaveStrategy};

    #[test]
    fn nvidia_ada_and_amd_rdna_presets_match_target_constraints() {
        let cfg = RuntimeConfig::linux_nvidia_ada_30g();
        assert_eq!(cfg.gpu_vendor, GpuVendor::Nvidia);
        assert_eq!(cfg.wave_strategy, WaveStrategy::PairedWave32);
        assert_eq!(cfg.ray_tracing, RayTracingMode::HardwareRayQuery);
        assert_eq!(cfg.upscaler, UpscalerPreset::Quality);
        assert!(cfg.emulate_clzero);
        assert!(cfg.memory.max_host_ram_mib <= 24_576);
        assert!(cfg.memory.max_vram_mib <= 16_384);

        let amd = RuntimeConfig::amd_rdna_native(16_384, 12_288);
        assert_eq!(amd.gpu_vendor, GpuVendor::Amd);
        assert_eq!(amd.wave_strategy, WaveStrategy::NativeWave64);
        assert_eq!(amd.upscaler, UpscalerPreset::Balanced);
        assert!(!amd.emulate_clzero);
    }
}
