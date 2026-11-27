//! TDD spec for RDNA 2 extended ISA ops (`FRoundEven`, `PackHalf2x16`, `SadU8`, `PermLane16`).

use cp_ir::{IrOp, IrProgram, ValueId, emit_spirv, pair_wave64_for_wave32};
use cp_spirv::validate_vulkan13;

#[test]
fn emits_valid_spirv_for_rdna2_ext_ops_and_wave32_pairing() -> Result<(), String> {
    let program = IrProgram {
        ops: vec![
            IrOp::ConstF32(1.5_f32.to_bits()),          // 0
            IrOp::ConstF32(2.5_f32.to_bits()),          // 1
            IrOp::FRoundEven(ValueId(0)),               // 2
            IrOp::PackHalf2x16(ValueId(2), ValueId(1)), // 3
            IrOp::ConstU32(0x1020_3040),                // 4
            IrOp::ConstU32(0x0102_0304),                // 5
            IrOp::SadU8(ValueId(4), ValueId(5), ValueId(3)), // 6
            IrOp::PermLane16(ValueId(6), ValueId(5)),   // 7
            IrOp::Return,
        ],
        local_size: [64, 1, 1],
    };
    validate_vulkan13(&emit_spirv(&program))?;
    let paired = pair_wave64_for_wave32(&program);
    validate_vulkan13(&emit_spirv(&paired))
}
