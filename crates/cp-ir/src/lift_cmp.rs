//! GFX10 comparison (`SOPC`, `VOPC`) and packed (`VOP3P`) lifters.

use crate::lift::LiftState;
use crate::operand::decode_src;
use crate::{IrError, IrOp};
use cp_gfx10::Instruction;

pub(crate) fn lift_sopc(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    if !matches!(inst.opcode, 0x00 | 0x01 | 0x06 | 0x07) {
        return Err(IrError {
            offset: inst.offset,
            reason: "unsupported SOPC comparison opcode",
        });
    }
    let w0 = inst.words()[0];
    let lit = inst.words().get(1).copied();
    let s0 = decode_src(w0 & 0xFF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported SOPC ssrc0",
    })?;
    let s1 = decode_src((w0 >> 8) & 0xFF, lit).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported SOPC ssrc1",
    })?;
    let a = state.resolve_src(s0, false);
    let b = state.resolve_src(s1, false);
    state.scc = Some(state.push(IrOp::BitXor(a, b)));
    Ok(())
}

pub(crate) fn lift_vopc(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    if !matches!(inst.opcode, 0x82 | 0x85 | 0xC2 | 0xC5) {
        return Err(IrError {
            offset: inst.offset,
            reason: "unsupported VOPC comparison opcode",
        });
    }
    let w0 = inst.words()[0];
    let vsrc1 = ((w0 >> 9) & 0xFF) as u8;
    let s0 = decode_src(w0 & 0x1FF, inst.words().get(1).copied()).ok_or(IrError {
        offset: inst.offset,
        reason: "unsupported VOPC src0",
    })?;
    let a = state.resolve_src(s0, false);
    let b = state.read_vgpr(vsrc1, false);
    state.vcc = Some(state.push(IrOp::BitXor(a, b)));
    Ok(())
}

pub(crate) const fn lift_vop3p(inst: &Instruction) -> Result<(), IrError> {
    Err(IrError {
        offset: inst.offset,
        reason: "unsupported VOP3P packed opcode",
    })
}
