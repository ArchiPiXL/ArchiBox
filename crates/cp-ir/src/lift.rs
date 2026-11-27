//! Pure GFX10-to-SSA lifter state and top-level dispatch with typed bitcast coercion.

use crate::lift_cmp::{lift_sopc, lift_vop3p, lift_vopc};
use crate::lift_mem::lift_mem;
use crate::lift_scalar::{lift_sop1, lift_sop2, lift_sopk, lift_sopp};
use crate::lift_vector::{lift_vop1, lift_vop2, lift_vop3};
use crate::operand::SrcOperand;
use crate::{IrError, IrOp, IrProgram, ValueId};
use cp_gfx10::{Encoding, Instruction};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(crate) struct LiftState {
    pub(crate) ops: Vec<IrOp>,
    vgprs: BTreeMap<u8, (ValueId, bool)>,
    sgprs: BTreeMap<u8, (ValueId, bool)>,
    pub(crate) scc: Option<ValueId>,
    pub(crate) vcc: Option<ValueId>,
    pub(crate) exec_mask: Option<ValueId>,
}

impl LiftState {
    pub(crate) fn push(&mut self, op: IrOp) -> ValueId {
        let id = ValueId(u32::try_from(self.ops.len()).unwrap_or(0));
        self.ops.push(op);
        id
    }

    pub(crate) fn write_vgpr(&mut self, reg: u8, id: ValueId, is_float: bool) {
        self.vgprs.insert(reg, (id, is_float));
    }

    pub(crate) fn write_sgpr(&mut self, reg: u8, id: ValueId, is_float: bool) {
        self.sgprs.insert(reg, (id, is_float));
    }

    pub(crate) fn read_vgpr(&mut self, reg: u8, want_float: bool) -> ValueId {
        if let Some(&(id, have_float)) = self.vgprs.get(&reg) {
            return self.coerce(id, have_float, want_float);
        }
        let zero = self.push_zero(want_float);
        self.vgprs.insert(reg, (zero, want_float));
        zero
    }

    /// Reads an aligned VGPR pair `(v[base], v[base+1])`, rejecting `base == 255` wrap-around.
    pub(crate) fn read_vgpr_pair(&mut self, base: u8) -> Option<(ValueId, ValueId)> {
        let hi = base.checked_add(1)?;
        Some((self.read_vgpr(base, false), self.read_vgpr(hi, false)))
    }

    pub(crate) fn read_sgpr(&mut self, reg: u8, want_float: bool) -> ValueId {
        if let Some(&(id, have_float)) = self.sgprs.get(&reg) {
            return self.coerce(id, have_float, want_float);
        }
        let zero = self.push_zero(want_float);
        self.sgprs.insert(reg, (zero, want_float));
        zero
    }

    pub(crate) fn resolve_src(&mut self, src: SrcOperand, want_float: bool) -> ValueId {
        match src {
            SrcOperand::Sgpr(reg) => self.read_sgpr(reg, want_float),
            SrcOperand::Vgpr(reg) => self.read_vgpr(reg, want_float),
            SrcOperand::Imm32(bits) if want_float => self.push(IrOp::ConstF32(bits)),
            SrcOperand::Imm32(bits) => self.push(IrOp::ConstU32(bits)),
        }
    }

    fn coerce(&mut self, id: ValueId, have_float: bool, want_float: bool) -> ValueId {
        if have_float == want_float {
            return id;
        }
        if want_float {
            self.push(IrOp::BitcastF32(id))
        } else {
            self.push(IrOp::BitcastU32(id))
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
        Encoding::Sopk => {
            lift_sopk(state, inst);
            Ok(())
        }
        Encoding::Sopc => lift_sopc(state, inst),
        Encoding::Sopp => {
            lift_sopp(state, inst);
            Ok(())
        }
        _ => lift_vector_or_mem(state, inst),
    }
}

fn lift_vector_or_mem(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    match inst.encoding {
        Encoding::Vop1 => lift_vop1(state, inst),
        Encoding::Vop2 => lift_vop2(state, inst),
        Encoding::Vopc => lift_vopc(state, inst),
        Encoding::Vop3 => lift_vop3(state, inst),
        Encoding::Vop3p => {
            lift_vop3p(state, inst);
            Ok(())
        }
        _ => lift_mem(state, inst),
    }
}
