//! TDD specs for SSBO load/store, `LaneId`, and Paired-Wave64-on-Wave32 lowering.

use cp_ir::{IrOp, IrProgram, ValueId, emit_spirv, pair_wave64_for_wave32};
use cp_spirv::validate_vulkan13;

fn sample_ssbo_program(lanes: u32) -> IrProgram {
    // lane = GlobalInvocationId.x
    // raw  = ssbo[lane]
    // x    = bitcast<f32>(raw)
    // y    = x * 2.0 + 1.0
    // ssbo[lane] = bitcast<u32>(y)
    IrProgram {
        local_size: [lanes, 1, 1],
        ops: vec![
            IrOp::LaneId,                               // 0
            IrOp::LoadU32(ValueId(0)),                  // 1
            IrOp::BitcastF32(ValueId(1)),               // 2
            IrOp::ConstF32(2.0_f32.to_bits()),          // 3
            IrOp::FMul(ValueId(2), ValueId(3)),         // 4
            IrOp::ConstF32(1.0_f32.to_bits()),          // 5
            IrOp::FAdd(ValueId(4), ValueId(5)),         // 6
            IrOp::BitcastU32(ValueId(6)),               // 7
            IrOp::StoreU32(ValueId(0), ValueId(7)),     // 8
            IrOp::Return,                               // 9
        ],
    }
}

#[test]
fn emits_valid_ssbo_compute_shader_with_lane_id() -> Result<(), String> {
    let ir = sample_ssbo_program(32);
    let spirv = emit_spirv(&ir);
    validate_vulkan13(&spirv)
}

#[test]
fn pairs_wave64_program_to_wave32_for_nvidia_ada() -> Result<(), String> {
    let wave64 = sample_ssbo_program(64);
    let paired = pair_wave64_for_wave32(&wave64);
    assert_eq!(paired.local_size, [32, 1, 1]);
    let store_count = paired
        .ops
        .iter()
        .filter(|op| matches!(op, IrOp::StoreU32(_, _)))
        .count();
    assert_eq!(store_count, 2);
    let spirv = emit_spirv(&paired);
    validate_vulkan13(&spirv)
}
