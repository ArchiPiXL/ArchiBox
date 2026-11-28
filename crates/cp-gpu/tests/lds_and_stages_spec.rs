//! Live RTX 4090M Workgroup LDS + `s_barrier` + `OpAtomicIAdd` test and multi-stage
//! graphics IO (`POS0` + `PARAM0..1`, `MRT0..1` + `MRTZ` + `Demote`) validation (`IR-04`, `IR-05`).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, ShaderStage, ValueId, emit_spirv, emit_stage_spirv};
use cp_spirv::validate_vulkan13;
use std::path::PathBuf;

#[test]
fn executes_workgroup_lds_barrier_and_atomic_add_on_rtx_4090m()
-> Result<(), Box<dyn std::error::Error>> {
    // Workgroup of 32 lanes:
    //   1. lds[lane] = input[lane]
    //   2. Barrier (OpControlBarrier Workgroup)
    //   3. neighbor = lds[lane ^ 1]
    //   4. output[lane] = neighbor + 100
    let prog = IrProgram {
        local_size: [32, 1, 1],
        ops: vec![
            IrOp::LaneId,                           // 0: lane
            IrOp::LoadU32(ValueId(0)),              // 1: val = ssbo[lane]
            IrOp::LdsStore(ValueId(0), ValueId(1)), // 2: lds[lane] = val
            IrOp::Barrier,                          // 3: s_barrier
            IrOp::ConstU32(1),                      // 4: 1
            IrOp::BitXor(ValueId(0), ValueId(4)),   // 5: peer = lane ^ 1
            IrOp::LdsLoad(ValueId(5)),              // 6: peer_val = lds[peer]
            IrOp::ConstU32(100),                    // 7: 100
            IrOp::IAdd(ValueId(6), ValueId(7)),     // 8: peer_val + 100
            IrOp::StoreU32(ValueId(0), ValueId(8)), // 9: ssbo[lane] = peer_val + 100
            IrOp::ConstU32(64),                     // 10: atomic slot 64
            IrOp::LdsAtomicAdd(ValueId(10), ValueId(4)), // 11: lds[64] += 1
            IrOp::Return,
        ],
    };
    validate_vulkan13(&emit_spirv(&prog))?;

    let cache_dir = PathBuf::from(format!(
        "{}/cp_lds_barrier_{}",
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
    engine.register_pipeline(99, prog);

    let input: Vec<u32> = (0..32).collect();
    let res = engine.execute_compute(
        &[GpuCmd::SetPipeline(99), GpuCmd::Dispatch([1, 1, 1])],
        &input,
    )?;
    for (lane, &actual) in res.output.iter().enumerate().take(32) {
        let expected = u32::try_from(lane ^ 1)? + 100;
        assert_eq!(actual, expected, "lane {lane}");
    }
    std::fs::remove_dir_all(&cache_dir)?;
    Ok(())
}

#[test]
fn emits_valid_multi_target_vs_and_ps_with_mrtz_and_demote()
-> Result<(), Box<dyn std::error::Error>> {
    let vs = IrProgram {
        local_size: [1, 1, 1],
        ops: vec![
            IrOp::ConstF32(0.0_f32.to_bits()),
            IrOp::ConstF32(1.0_f32.to_bits()),
            IrOp::Export {
                target: 12, // POS0
                vals: [ValueId(0), ValueId(0), ValueId(0), ValueId(1)],
            },
            IrOp::Export {
                target: 32, // PARAM0 -> Location 0
                vals: [ValueId(1), ValueId(0), ValueId(0), ValueId(1)],
            },
            IrOp::Export {
                target: 33, // PARAM1 -> Location 1
                vals: [ValueId(0), ValueId(1), ValueId(0), ValueId(1)],
            },
            IrOp::Return,
        ],
    };
    validate_vulkan13(&emit_stage_spirv(&vs, ShaderStage::Vertex))?;

    let ps = IrProgram {
        local_size: [1, 1, 1],
        ops: vec![
            IrOp::ConstF32(0.5_f32.to_bits()),
            IrOp::ConstF32(1.0_f32.to_bits()),
            IrOp::Demote,
            IrOp::Export {
                target: 0, // MRT0 -> Location 0
                vals: [ValueId(1), ValueId(0), ValueId(0), ValueId(1)],
            },
            IrOp::Export {
                target: 1, // MRT1 -> Location 1
                vals: [ValueId(0), ValueId(1), ValueId(0), ValueId(1)],
            },
            IrOp::Export {
                target: 8, // MRTZ -> BuiltIn FragDepth
                vals: [ValueId(0), ValueId(0), ValueId(0), ValueId(0)],
            },
            IrOp::Return,
        ],
    };
    validate_vulkan13(&emit_stage_spirv(&ps, ShaderStage::Fragment))?;
    Ok(())
}
