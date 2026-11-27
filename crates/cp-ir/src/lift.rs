//! Pure GFX10-to-SSA lifter state and top-level dispatch.

use crate::lift_scalar::{lift_sop1, lift_sop2, lift_sopk, lift_sopp};
use crate::lift_vector::{lift_vop1, lift_vop2, lift_vop3};
use crate::operand::SrcOperand;
use crate::{IrError, IrOp, IrProgram, ValueId};
use cp_gfx10::{Encoding, Instruction};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(crate) struct LiftState {
    pub(crate) ops: Vec<IrOp>,
    pub(crate) vgprs: BTreeMap<u8, ValueId>,
    pub(crate) sgprs: BTreeMap<u8, ValueId>,
}

impl LiftState {
    pub(crate) fn push(&mut self, op: IrOp) -> ValueId {
        let id = ValueId(u32::try_from(self.ops.len()).unwrap_or(0));
        self.ops.push(op);
        id
    }

    pub(crate) fn read_vgpr(&mut self, reg: u8, is_float: bool) -> ValueId {
        if let Some(&id) = self.vgprs.get(&reg) {
            return id;
        }
        let zero = self.push_zero(is_float);
        self.vgprs.insert(reg, zero);
        zero
    }

    pub(crate) fn read_sgpr(&mut self, reg: u8, is_float: bool) -> ValueId {
        if let Some(&id) = self.sgprs.get(&reg) {
            return id;
        }
        let zero = self.push_zero(is_float);
        self.sgprs.insert(reg, zero);
        zero
    }

    pub(crate) fn resolve_src(&mut self, src: SrcOperand, is_float: bool) -> ValueId {
        match src {
            SrcOperand::Sgpr(reg) => self.read_sgpr(reg, is_float),
            SrcOperand::Vgpr(reg) => self.read_vgpr(reg, is_float),
            SrcOperand::Imm32(bits) if is_float => self.push(IrOp::ConstF32(bits)),
            SrcOperand::Imm32(bits) => self.push(IrOp::ConstU32(bits)),
        }
    }

    fn push_zero(&mut self, is_float: bool) -> ValueId {
        if is_float {
            self.push(IrOp::ConstF32(0))
        } else {
            self.push(IrOp::ConstU32(0))
        }
    }
}

/// Lifts decoded GFX10 instructions into a pure [`IrProgram`].
///
/// # Errors
/// Returns [`IrError`] if an instruction or operand is unsupported.
pub fn lift_gfx10(insts: &[Instruction], local_size: [u32; 3]) -> Result<IrProgram, IrError> {
    let mut state = LiftState::default();
    for inst in insts {
        lift_one(&mut state, inst)?;
    }
    Ok(IrProgram {
        ops: state.ops,
        local_size,
    })
}

pub(crate) fn lift_one(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    match inst.encoding {
        Encoding::Sop1 => lift_sop1(state, inst),
        Encoding::Sop2 => lift_sop2(state, inst),
        Encoding::Sopk => lift_sopk(state, inst),
        Encoding::Sopp => lift_sopp(state, inst),
        Encoding::Vop1 => lift_vop1(state, inst),
        Encoding::Vop2 => lift_vop2(state, inst),
        Encoding::Vop3 => lift_vop3(state, inst),
        _ => Err(IrError {
            offset: inst.offset,
            reason: "unsupported GFX10 encoding in lifter",
        }),
    }
}
