//! End-to-end GPU engine TDD spec: `ThinCommandList` + `SpirvCache` + `RuntimeConfig` + RTX 4090M.

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_hle::{GpuCmd, ThinCommandList};
use cp_ir::{IrOp, IrProgram, ValueId};
use std::env;
use std::fs;

fn double_plus_one_wave64() -> IrProgram {
    IrProgram {
        local_size: [64, 1, 1],
        ops: vec![
            IrOp::LaneId,
            IrOp::LoadU32(ValueId(0)),
            IrOp::BitcastF32(ValueId(1)),
            IrOp::ConstF32(2.0_f32.to_bits()),
            IrOp::FMul(ValueId(2), ValueId(3)),
            IrOp::ConstF32(1.0_f32.to_bits()),
            IrOp::FAdd(ValueId(4), ValueId(5)),
            IrOp::BitcastU32(ValueId(6)),
            IrOp::StoreU32(ValueId(0), ValueId(7)),
            IrOp::Return,
        ],
    }
}

#[test]
fn executes_thin_command_list_with_disk_cache_hit_on_second_run() -> Result<(), String> {
    let dir = env::temp_dir().join(format!("cp-gpu-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);

    let mut engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(dir.clone()),
    )
    .map_err(|e| e.to_string())?;
    engine.register_pipeline(7, double_plus_one_wave64());

    let mut list = ThinCommandList::new();
    assert!(list.record(GpuCmd::SetPipeline(7)));
    assert!(list.record(GpuCmd::Dispatch([1, 1, 1])));
    let cmds = list.close();

    let input: Vec<u32> = (0u8..64).map(|i| f32::from(i).to_bits()).collect();
    let first = engine
        .execute_compute(cmds, &input)
        .map_err(|e| e.to_string())?;
    assert!(!first.cache_hit);

    let second = engine
        .execute_compute(cmds, &input)
        .map_err(|e| e.to_string())?;
    assert!(second.cache_hit);
    assert_eq!(first.output, second.output);

    for (idx, &raw) in second.output.iter().enumerate() {
        let lane = u8::try_from(idx).map_err(|e| e.to_string())?;
        let expected = f32::from(lane) * 2.0 + 1.0;
        assert_eq!(f32::from_bits(raw).to_bits(), expected.to_bits());
    }

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
