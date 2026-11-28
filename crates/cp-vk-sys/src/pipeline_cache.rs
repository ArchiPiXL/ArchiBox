//! Persistent in-memory Vulkan `ComputePipeline` cache keyed by BLAKE3 SPIR-V digest (`VK-02`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use wgpu::{
    ComputePipeline, ComputePipelineDescriptor, Device, PipelineCompilationOptions,
    ShaderModuleDescriptor, ShaderSource,
};

/// Hit/miss telemetry for the persistent Vulkan pipeline cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PipelineCacheStats {
    /// Number of dispatches that reused an already-compiled Vulkan pipeline.
    pub hits: u64,
    /// Number of pipelines compiled on first use.
    pub misses: u64,
    /// Total distinct pipelines currently resident in the cache.
    pub cached_pipelines: usize,
}

/// Thread-safe persistent Vulkan `ComputePipeline` cache eliminating per-draw recompilation.
#[derive(Default)]
pub struct VkPipelineCache {
    compute: Mutex<HashMap<[u8; 32], Arc<ComputePipeline>>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl VkPipelineCache {
    /// Creates an empty pipeline cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a cached `ComputePipeline` for `spirv`, compiling and caching it on first miss.
    pub fn get_or_create_compute(&self, device: &Device, spirv: &[u32]) -> Arc<ComputePipeline> {
        let key = hash_spirv(spirv);
        if let Some(existing) = self
            .compute
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            .cloned()
        {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return existing;
        }
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("cp-spirv-cached"),
            source: ShaderSource::SpirV(Cow::Borrowed(spirv)),
        });
        let pipeline = Arc::new(device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("cp-compute-cached"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: PipelineCompilationOptions::default(),
            cache: None,
        }));
        self.misses.fetch_add(1, Ordering::Relaxed);
        let mut map = self
            .compute
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(map.entry(key).or_insert(pipeline))
    }

    /// Returns current cache hit/miss counters and resident pipeline count.
    #[must_use]
    pub fn stats(&self) -> PipelineCacheStats {
        let cached_pipelines = self
            .compute
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len();
        PipelineCacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            cached_pipelines,
        }
    }
}

fn hash_spirv(words: &[u32]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    for w in words {
        hasher.update(&w.to_le_bytes());
    }
    *hasher.finalize().as_bytes()
}
