//! TDD specs for structured SPIR-V control flow (`OpSelectionMerge` & `OpLoopMerge`).

use cp_ir::structured::{StructuredProgram, StructuredStmt, emit_structured_spirv};
use cp_ir::{IrOp, ValueId};
use cp_spirv::validate_vulkan13;

#[test]
fn emits_valid_structured_if_else_spirv() -> Result<(), String> {
    let prog = StructuredProgram {
        local_size: [32, 1, 1],
        stmts: vec![
            StructuredStmt::Op(IrOp::ConstU32(1)), // 0: cond
            StructuredStmt::Op(IrOp::ConstF32(1.0_f32.to_bits())), // 1
            StructuredStmt::Op(IrOp::ConstF32(2.0_f32.to_bits())), // 2
            StructuredStmt::If {
                cond_nonzero: ValueId(0),
                then_body: vec![StructuredStmt::Op(IrOp::FAdd(ValueId(1), ValueId(2)))],
                else_body: vec![StructuredStmt::Op(IrOp::FMul(ValueId(1), ValueId(2)))],
            },
        ],
    };
    validate_vulkan13(&emit_structured_spirv(&prog))
}

#[test]
fn emits_valid_structured_loop_spirv() -> Result<(), String> {
    let prog = StructuredProgram {
        local_size: [32, 1, 1],
        stmts: vec![
            StructuredStmt::Op(IrOp::ConstU32(0)), // 0: cond (false -> exits cleanly)
            StructuredStmt::Op(IrOp::ConstU32(1)), // 1
            StructuredStmt::Loop {
                cond_nonzero: ValueId(0),
                body: vec![StructuredStmt::Op(IrOp::IAdd(ValueId(0), ValueId(1)))],
            },
        ],
    };
    validate_vulkan13(&emit_structured_spirv(&prog))
}
