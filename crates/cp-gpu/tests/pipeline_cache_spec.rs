//! Live RTX 4090M test verifying persistent Vulkan pipeline caching and single-submit
//! batched compute execution (`VK-02`).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, ValueId};
use std::path::PathBuf;

fn add_one_program() -> IrProgram {
    IrProgram {
        local_size: [64, 1, 1],
        ops: vec![
            IrOp::LaneId,
            IrOp::LoadU32(ValueId(0)),
            IrOp::ConstU32(1),
            IrOp::IAdd(ValueId(1), ValueId(2)),
            IrOp::StoreU32(ValueId(0), ValueId(3)),
            IrOp::Return,
        ],
    }
}

#[test]
fn batches_multiple_dispatches_and_reuses_persistent_vk_pipeline()
-> Result<(), Box<dyn std::error::Error>> {
    let cache_dir = PathBuf::from(format!(
        "{}/cp_vk_pipe_cache_{}",
        std::env::temp_dir().display(),
        std::process::id()
    ));
    if cache_dir.exists() {
        std::fs::remove_dir_all(&cache_dir)?;
    }
    let mut engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(cache_dir.clone()),
    )?;
    engine.register_pipeline(1, add_one_program());

    let cmds = [
        GpuCmd::SetPipeline(1),
        GpuCmd::Dispatch([1, 1, 1]),
        GpuCmd::Dispatch([1, 1, 1]),
        GpuCmd::Dispatch([1, 1, 1]),
    ];
    let input = vec![10u32; 64];

    // Frame 1: 3 dispatches in one submission -> 1 pipeline miss, 2 hits, each element +3
    let frame1 = engine.execute_compute(&cmds, &input)?;
    assert!(frame1.output.iter().all(|&v| v == 13));
    let stats1 = engine.pipeline_cache_stats();
    assert_eq!(stats1.misses, 1);
    assert_eq!(stats1.hits, 2);
    assert_eq!(stats1.cached_pipelines, 1);

    // Frame 2: 3 more dispatches -> 0 new misses, 5 total hits, each element +3 again
    let frame2 = engine.execute_compute(&cmds, &frame1.output)?;
    assert!(frame2.output.iter().all(|&v| v == 16));
    let stats2 = engine.pipeline_cache_stats();
    assert_eq!(stats2.misses, 1);
    assert_eq!(stats2.hits, 5);
    assert!(frame2.cache_hit);

    let profile = engine.display_profile(60);
    assert_eq!(profile.render_dims, [2560, 1440]);
    assert_eq!(profile.output_dims, [3840, 2160]);
    let win_cfg = engine.window_config(60);
    assert_eq!(win_cfg.width, 3840);
    assert_eq!(win_cfg.height, 2160);

    std::fs::remove_dir_all(&cache_dir)?;
    Ok(())
}
