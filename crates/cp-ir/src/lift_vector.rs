//! Vector GFX10 instruction lifters (`VOP1`, `VOP2`, `VOP3`).

use crate::lift::LiftState;
use crate::operand::{SrcOperand, decode_src};
use crate::{IrError, IrOp, ValueId};
use cp_gfx10::Instruction;

pub(crate) fn lift_vop1(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    if inst.opcode != 0x01 {
        return Err(IrError {
            offset: inst.offset,
            reason: "unsupported VOP1 opcode",
        });
    }
    let w0 = inst.words()[0];
    let vdst = ((w0 >> 17) & 0xFF) as u8;
    let raw_src0 = w0 & 0x1FF;
    let src0 = decode_src(raw_src0, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP1 src0 operand",
    })?;
    let val = state.resolve_src(src0, matches!(raw_src0, 240..=248));
    state.vgprs.insert(vdst, val);
    Ok(())
}

pub(crate) fn lift_vop2(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let vdst = ((w0 >> 17) & 0xFF) as u8;
    let vsrc1 = ((w0 >> 9) & 0xFF) as u8;
    let src0 = decode_src(w0 & 0x1FF, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP2 src0 operand",
    })?;
    let val = match inst.opcode {
        0x03..=0x05 | 0x08 | 0x2C | 0x2D => lift_vop2_float(state, inst, src0, vsrc1)?,
        0x16 | 0x18 | 0x1A..=0x1D | 0x25..=0x26 => lift_vop2_int(state, inst, src0, vsrc1)?,
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported VOP2 opcode",
            });
        }
    };
    state.vgprs.insert(vdst, val);
    Ok(())
}

pub(crate) fn lift_vop3(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let w1 = inst.words()[1];
    let vdst = (w0 & 0xFF) as u8;
    let lit = inst.words().get(2).copied();
    let s0 = decode_src(w1 & 0x1FF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP3 src0",
    })?;
    let s1 = decode_src((w1 >> 9) & 0x1FF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP3 src1",
    })?;
    let val = match inst.opcode {
        0x103 => bin_f32(state, s0, s1, IrOp::FAdd),
        0x104 => bin_f32(state, s0, s1, IrOp::FSub),
        0x108 => bin_f32(state, s0, s1, IrOp::FMul),
        0x14B | 0x141 => {
            let s2 = decode_src((w1 >> 18) & 0x1FF, lit).ok_or(IrError {
                offset: inst.offset,
                reason: "unsupported VOP3 src2",
            })?;
            let a = state.resolve_src(s0, true);
            let b = state.resolve_src(s1, true);
            let c = state.resolve_src(s2, true);
            let prod = state.push(IrOp::FMul(a, b));
            state.push(IrOp::FAdd(prod, c))
        }
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported VOP3 opcode",
            });
        }
    };
    state.vgprs.insert(vdst, val);
    Ok(())
}

fn bin_f32(
    state: &mut LiftState,
    s0: SrcOperand,
    s1: SrcOperand,
    ctor: fn(ValueId, ValueId) -> IrOp,
) -> ValueId {
    let a = state.resolve_src(s0, true);
    let b = state.resolve_src(s1, true);
    state.push(ctor(a, b))
}

fn lift_vop2_float(
    state: &mut LiftState,
    inst: &Instruction,
    src0: SrcOperand,
    vsrc1: u8,
) -> Result<ValueId, IrError> {
    let a = state.resolve_src(src0, true);
    let b = state.read_vgpr(vsrc1, true);
    match inst.opcode {
        0x03 => Ok(state.push(IrOp::FAdd(a, b))),
        0x04 => Ok(state.push(IrOp::FSub(a, b))),
        0x05 => Ok(state.push(IrOp::FSub(b, a))),
        0x08 => Ok(state.push(IrOp::FMul(a, b))),
        0x2C => {
            let k_bits = inst.words().get(1).copied().ok_or(IrError {
                offset: inst.offset,
                reason: "missing literal for v_fmamk_f32",
            })?;
            let k = state.push(IrOp::ConstF32(k_bits));
            let prod = state.push(IrOp::FMul(a, k));
            Ok(state.push(IrOp::FAdd(prod, b)))
        }
        0x2D => {
            let k_bits = inst.words().get(1).copied().ok_or(IrError {
                offset: inst.offset,
                reason: "missing literal for v_fmaak_f32",
            })?;
            let k = state.push(IrOp::ConstF32(k_bits));
            let prod = state.push(IrOp::FMul(a, b));
            Ok(state.push(IrOp::FAdd(prod, k)))
        }
        _ => Err(IrError {
            offset: inst.offset,
            reason: "unsupported float VOP2 opcode",
        }),
    }
}

fn lift_vop2_int(
    state: &mut LiftState,
    inst: &Instruction,
    src0: SrcOperand,
    vsrc1: u8,
) -> Result<ValueId, IrError> {
    let a = state.resolve_src(src0, false);
    let b = state.read_vgpr(vsrc1, false);
    let op = match inst.opcode {
        0x16 => IrOp::ShrU(b, a),
        0x18 => IrOp::ShrS(b, a),
        0x1A => IrOp::Shl(b, a),
        0x1B => IrOp::BitAnd(a, b),
        0x1C => IrOp::BitOr(a, b),
        0x1D => IrOp::BitXor(a, b),
        0x25 => IrOp::IAdd(a, b),
        0x26 => IrOp::ISub(a, b),
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported integer VOP2 opcode",
            });
        }
    };
    Ok(state.push(op))
}
