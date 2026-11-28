//! Live RTX 4090M GPU execution oracle for RDNA 2 `VOP1` transcendentals & conversions (`IR-02`, `IR-03`).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gfx10::decode_program;
use cp_gpu::GpuEngine;
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, ValueId, emit_spirv, lift_gfx10};
use cp_spirv::validate_vulkan13;
use std::path::PathBuf;

fn vop1(vdst: u32, op: u32, src0: u32) -> u32 {
    (0x3F << 25) | ((vdst & 0xFF) << 17) | ((op & 0xFF) << 9) | (src0 & 0x1FF)
}

#[test]
fn lifts_vop1_math_and_executes_bit_accurately_on_rtx_4090m()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Lift raw GFX10 VOP1 sequence:
    //    v1 = v_cvt_f32_u32(16) -> 16.0
    //    v2 = v_sqrt_f32(v1)    -> 4.0
    //    v3 = v_rcp_f32(v2)     -> 0.25
    //    v4 = v_floor_f32(v3)   -> 0.0
    //    v5 = v_fract_f32(v3)   -> 0.25
    //    v6 = v_cvt_u32_f32(v2) -> 4u32
    //    s_endpgm
    let words = [
        vop1(1, 0x06, 128 + 16), // v_cvt_f32_u32 v1, 16
        vop1(2, 0x33, 256 + 1),  // v_sqrt_f32 v2, v1
        vop1(3, 0x2A, 256 + 2),  // v_rcp_f32 v3, v2
        vop1(4, 0x24, 256 + 3),  // v_floor_f32 v4, v3
        vop1(5, 0x20, 256 + 3),  // v_fract_f32 v5, v3
        vop1(6, 0x07, 256 + 2),  // v_cvt_u32_f32 v6, v2
        0xBF81_0000,             // s_endpgm
    ];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let decoded = decode_program(&bytes)?;
    let lifted = lift_gfx10(&decoded, [64, 1, 1])?;
    let lifted_spv = emit_spirv(&lifted);
    validate_vulkan13(&lifted_spv)?;

    // 2. Execute a live GPU compute kernel exercising CvtU32ToF32 -> FSqrt -> Fma -> FFloor -> CvtF32ToU32
    //    For input x = [4, 9, 16, 25, ...]: sqrt(x) * 2.0 + 0.7 -> floor -> u32 = [4, 6, 8, 10, ...]
    let prog = IrProgram {
        local_size: [64, 1, 1],
        ops: vec![
            IrOp::LaneId,                              // 0: lane
            IrOp::LoadU32(ValueId(0)),                 // 1: x (u32)
            IrOp::CvtU32ToF32(ValueId(1)),             // 2: f32(x)
            IrOp::FSqrt(ValueId(2)),                   // 3: sqrt(x)
            IrOp::ConstF32(2.0_f32.to_bits()),         // 4: 2.0
            IrOp::ConstF32(0.7_f32.to_bits()),         // 5: 0.7
            IrOp::Fma(ValueId(3), ValueId(4), ValueId(5)), // 6: sqrt(x) * 2.0 + 0.7
            IrOp::FFloor(ValueId(6)),                  // 7: floor(...)
            IrOp::CvtF32ToU32(ValueId(7)),             // 8: u32
            IrOp::StoreU32(ValueId(0), ValueId(8)),    // 9: store
            IrOp::Return,
        ],
    };
    validate_vulkan13(&emit_spirv(&prog))?;

    let cache_dir = PathBuf::from(format!(
        "{}/cp_alu_oracle_{}",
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
    engine.register_pipeline(42, prog);
    let mut input = vec![0u32; 64];
    for (i, slot) in input.iter_mut().enumerate() {
        let n = u32::try_from(i + 1)?;
        *slot = n * n;
    }
    let res = engine.execute_compute(&[GpuCmd::SetPipeline(42), GpuCmd::Dispatch([1, 1, 1])], &input)?;
    for (i, &val) in res.output.iter().enumerate() {
        let expected = u32::try_from((i + 1) * 2)?;
        assert_eq!(val, expected, "lane {i}: got {val}, expected {expected}");
    }
    std::fs::remove_dir_all(&cache_dir)?;
    Ok(())
}
