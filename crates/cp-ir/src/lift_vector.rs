//! Vector GFX10 instruction lifters (`VOP1`, `VOP2`, `VOP3`).
//!
//! Unsupported opcodes fail loudly with [`IrError`] rather than silently substituting dummy ops.

use crate::lift::LiftState;
use crate::operand::{SrcOperand, decode_src};
use crate::{IrError, IrOp, ValueId};
use cp_gfx10::Instruction;

#[derive(Clone, Copy)]
struct FmaSrcs {
    a: SrcOperand,
    b: SrcOperand,
}

#[derive(Clone, Copy)]
struct FmaValues {
    a: ValueId,
    b: ValueId,
}

pub(crate) fn lift_vop1(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let vdst = ((w0 >> 17) & 0xFF) as u8;
    let raw_src0 = w0 & 0x1FF;
    let src0 = decode_src(raw_src0, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP1 src0 operand",
    })?;
    let (val, is_float) = match inst.opcode {
        0x01 => {
            let is_f = matches!(raw_src0, 240..=248);
            (state.resolve_src(src0, is_f), is_f)
        }
        0x05 => {
            let v = state.resolve_src(src0, false);
            (state.push(IrOp::CvtI32ToF32(v)), true)
        }
        0x06 => {
            let v = state.resolve_src(src0, false);
            (state.push(IrOp::CvtU32ToF32(v)), true)
        }
        0x07 => {
            let v = state.resolve_src(src0, true);
            (state.push(IrOp::CvtF32ToU32(v)), false)
        }
        0x08 => {
            let v = state.resolve_src(src0, true);
            (state.push(IrOp::CvtF32ToI32(v)), false)
        }
        other => lift_vop1_math(state, inst.offset, other, src0)?,
    };
    state.write_vgpr(vdst, val, is_float);
    Ok(())
}

fn lift_vop1_math(
    state: &mut LiftState,
    offset: usize,
    opcode: u16,
    src0: SrcOperand,
) -> Result<(ValueId, bool), IrError> {
    let v = state.resolve_src(src0, true);
    let op = match opcode {
        0x20 => IrOp::FFract(v),
        0x23 => IrOp::FRoundEven(v),
        0x24 => IrOp::FFloor(v),
        0x25 => IrOp::FExp2(v),
        0x27 => IrOp::FLog2(v),
        0x2A => IrOp::FRcp(v),
        0x2E => IrOp::FRsq(v),
        0x33 => IrOp::FSqrt(v),
        0x35 => IrOp::FSin(v),
        0x36 => IrOp::FCos(v),
        _ => {
            return Err(IrError {
                offset,
                reason: "unsupported VOP1 opcode",
            });
        }
    };
    Ok((state.push(op), true))
}

pub(crate) fn lift_vop2(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let vdst = ((w0 >> 17) & 0xFF) as u8;
    let vsrc1 = ((w0 >> 9) & 0xFF) as u8;
    let src0 = decode_src(w0 & 0x1FF, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP2 src0 operand",
    })?;
    let is_float = matches!(
        inst.opcode,
        0x03..=0x05 | 0x07 | 0x08 | 0x0F | 0x10 | 0x20 | 0x21 | 0x2C | 0x2D
    );
    let val = if is_float {
        lift_vop2_float(state, inst, src0, vsrc1)?
    } else {
        lift_vop2_int(state, inst, src0, vsrc1)?
    };
    state.write_vgpr(vdst, val, is_float);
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
    let (val, is_float) = match inst.opcode {
        0x103 => (bin_f32(state, s0, s1, IrOp::FAdd), true),
        0x104 => (bin_f32(state, s0, s1, IrOp::FSub), true),
        0x108 => (bin_f32(state, s0, s1, IrOp::FMul), true),
        0x14B | 0x141 => (lift_vop3_fma(state, inst, FmaSrcs { a: s0, b: s1 }, lit)?, true),
        0x125 | 0x255 => (bin_u32(state, s0, s1, IrOp::IAdd), false),
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported VOP3 opcode",
            });
        }
    };
    state.write_vgpr(vdst, val, is_float);
    Ok(())
}

fn lift_vop3_fma(
    state: &mut LiftState,
    inst: &Instruction,
    srcs: FmaSrcs,
    lit: Option<u32>,
) -> Result<ValueId, IrError> {
    let s2 = decode_src((inst.words()[1] >> 18) & 0x1FF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOP3 src2",
    })?;
    let a = state.resolve_src(srcs.a, true);
    let b = state.resolve_src(srcs.b, true);
    let c = state.resolve_src(s2, true);
    let prod = state.push(IrOp::FMul(a, b));
    Ok(state.push(IrOp::FAdd(prod, c)))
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

fn bin_u32(
    state: &mut LiftState,
    s0: SrcOperand,
    s1: SrcOperand,
    ctor: fn(ValueId, ValueId) -> IrOp,
) -> ValueId {
    let a = state.resolve_src(s0, false);
    let b = state.resolve_src(s1, false);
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
        0x07 | 0x08 => Ok(state.push(IrOp::FMul(a, b))),
        0x0F => Ok(state.push(IrOp::FMin(a, b))),
        0x10 => Ok(state.push(IrOp::FMax(a, b))),
        0x20 | 0x2C => lift_vop2_fma_lit(state, inst, FmaValues { a, b }, true),
        0x21 | 0x2D => lift_vop2_fma_lit(state, inst, FmaValues { a, b }, false),
        _ => Err(IrError {
            offset: inst.offset,
            reason: "unsupported VOP2 float opcode",
        }),
    }
}

fn lift_vop2_fma_lit(
    state: &mut LiftState,
    inst: &Instruction,
    vals: FmaValues,
    mul_k: bool,
) -> Result<ValueId, IrError> {
    let k_bits = inst.words().get(1).copied().ok_or(IrError {
        offset: inst.offset,
        reason: "missing literal for v_fma*k_f32",
    })?;
    let k = state.push(IrOp::ConstF32(k_bits));
    if mul_k {
        let prod = state.push(IrOp::FMul(vals.a, k));
        Ok(state.push(IrOp::FAdd(prod, vals.b)))
    } else {
        let prod = state.push(IrOp::FMul(vals.a, vals.b));
        Ok(state.push(IrOp::FAdd(prod, k)))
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
        0x1D | 0x1E => IrOp::BitXor(a, b),
        0x25 | 0x34 => IrOp::IAdd(a, b),
        0x26 | 0x27 => IrOp::ISub(a, b),
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported VOP2 int opcode",
            });
        }
    };
    Ok(state.push(op))
}
