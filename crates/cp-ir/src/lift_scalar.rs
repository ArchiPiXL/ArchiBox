//! Scalar GFX10 instruction lifters (`SOP1`, `SOP2`, `SOPK`, `SOPP`).

use crate::lift::LiftState;
use crate::operand::decode_src;
use crate::{IrError, IrOp};
use cp_gfx10::Instruction;

pub(crate) fn lift_sop1(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let sdst = ((w0 >> 16) & 0x7F) as u8;
    let src0 = decode_src(w0 & 0xFF, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported SOP1 ssrc0",
    })?;
    if inst.opcode == 0x03 {
        let val = state.resolve_src(src0, false);
        state.sgprs.insert(sdst, val);
        return Ok(());
    }
    Err(IrError {
        offset: inst.offset,
        reason: "unsupported SOP1 opcode",
    })
}

pub(crate) fn lift_sop2(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let sdst = ((w0 >> 16) & 0x7F) as u8;
    let lit = inst.words().get(1).copied();
    let s0 = decode_src(w0 & 0xFF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported SOP2 ssrc0",
    })?;
    let s1 = decode_src((w0 >> 8) & 0xFF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported SOP2 ssrc1",
    })?;
    let a = state.resolve_src(s0, false);
    let b = state.resolve_src(s1, false);
    let op = match inst.opcode {
        0x00 | 0x02 => IrOp::IAdd(a, b),
        0x01 | 0x03 => IrOp::ISub(a, b),
        0x0E => IrOp::BitAnd(a, b),
        0x10 => IrOp::BitOr(a, b),
        0x12 => IrOp::BitXor(a, b),
        0x1E => IrOp::Shl(a, b),
        0x20 => IrOp::ShrU(a, b),
        0x22 => IrOp::ShrS(a, b),
        0x26 => IrOp::IMul(a, b),
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported SOP2 opcode",
            });
        }
    };
    let val = state.push(op);
    state.sgprs.insert(sdst, val);
    Ok(())
}

pub(crate) fn lift_sopk(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let sdst = ((w0 >> 16) & 0x7F) as u8;
    let imm = i32::from(((w0 & 0xFFFF) as u16).cast_signed()).cast_unsigned();
    let imm_val = state.push(IrOp::ConstU32(imm));
    let val = match inst.opcode {
        0x00 => imm_val,
        0x0F => {
            let cur = state.read_sgpr(sdst, false);
            state.push(IrOp::IAdd(cur, imm_val))
        }
        0x10 => {
            let cur = state.read_sgpr(sdst, false);
            state.push(IrOp::IMul(cur, imm_val))
        }
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported SOPK opcode",
            });
        }
    };
    state.sgprs.insert(sdst, val);
    Ok(())
}

pub(crate) fn lift_sopp(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    match inst.opcode {
        0x00 | 0x0A | 0x0C | 0x20 | 0x21 | 0x23 => Ok(()),
        0x01 | 0x1B | 0x1E | 0x1F => {
            state.push(IrOp::Return);
            Ok(())
        }
        _ => Err(IrError {
            offset: inst.offset,
            reason: "unsupported SOPP opcode",
        }),
    }
}
