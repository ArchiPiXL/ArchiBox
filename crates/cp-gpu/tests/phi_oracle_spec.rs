//! Live RTX 4090M GPU execution oracle for structured SSA `OpPhi` diamond control flow (`IR-06`).

use cp_ir::structured::{StructuredProgram, StructuredStmt, emit_structured_spirv};
use cp_ir::{IrOp, ValueId};
use cp_spirv::validate_vulkan13;
use cp_vk_sys::ComputeDevice;

#[test]
fn executes_ssa_op_phi_diamond_branch_bit_exact_on_rtx_4090m()
-> Result<(), Box<dyn std::error::Error>> {
    // For 32 lanes:
    //   0: lane = LaneId
    //   1: mask = ConstU32(1)
    //   2: is_odd = BitAnd(lane, mask)
    //   IfPhi(is_odd != 0):
    //     then: 3: c200 = 200; 4: lane + 200  (yields ValueId(4))
    //     else: 5: c10  = 10;  6: lane + 10   (yields ValueId(6))
    //   -> OpPhi defines ValueId(7)!
    //   StoreU32(lane, ValueId(7))
    let prog = StructuredProgram {
        local_size: [32, 1, 1],
        stmts: vec![
            StructuredStmt::Op(IrOp::LaneId),
            StructuredStmt::Op(IrOp::ConstU32(1)),
            StructuredStmt::Op(IrOp::BitAnd(ValueId(0), ValueId(1))),
            StructuredStmt::IfPhi {
                cond_nonzero: ValueId(2),
                then_body: vec![
                    StructuredStmt::Op(IrOp::ConstU32(200)),
                    StructuredStmt::Op(IrOp::IAdd(ValueId(0), ValueId(3))),
                ],
                then_val: ValueId(4),
                else_body: vec![
                    StructuredStmt::Op(IrOp::ConstU32(10)),
                    StructuredStmt::Op(IrOp::IAdd(ValueId(0), ValueId(5))),
                ],
                else_val: ValueId(6),
            },
            StructuredStmt::Op(IrOp::StoreU32(ValueId(0), ValueId(7))),
        ],
    };

    let spirv = emit_structured_spirv(&prog);
    validate_vulkan13(&spirv)?;

    let dev = ComputeDevice::new()?;
    let out = dev.dispatch_u32(&spirv, &[0u32; 32], 1)?;
    for (lane, &actual) in out.iter().enumerate() {
        let lane_u32 = u32::try_from(lane)?;
        let expected = if lane & 1 != 0 {
            lane_u32 + 200
        } else {
            lane_u32 + 10
        };
        assert_eq!(actual, expected, "lane {lane}: got {actual}, expected {expected}");
    }
    Ok(())
}
