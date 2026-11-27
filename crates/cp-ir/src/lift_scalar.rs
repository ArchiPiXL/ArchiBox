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
    let val = state.resolve_src(src0, false);
    if matches!(inst.opcode, 0x24..=0x2B | 0x37..=0x47) {
        let cur_exec = state
            .exec_mask
            .unwrap_or_else(|| state.push(IrOp::ConstU32(u32::MAX)));
        state.write_sgpr(sdst, cur_exec, false);
        state.exec_mask = Some(state.push(IrOp::BitAnd(cur_exec, val)));
        return Ok(());
    }
    state.write_sgpr(sdst, val, false);
    Ok(())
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
        0x01 | 0x03 | 0x05 => IrOp::ISub(a, b),
        0x0E | 0x0F | 0x14 | 0x15 => IrOp::BitAnd(a, b),
        0x10 | 0x11 | 0x16 | 0x17 => IrOp::BitOr(a, b),
        0x12 | 0x13 | 0x1C | 0x1D => IrOp::BitXor(a, b),
        0x1E | 0x1F => IrOp::Shl(a, b),
        0x20 | 0x21 => IrOp::ShrU(a, b),
        0x22 | 0x23 => IrOp::ShrS(a, b),
        0x26 | 0x35 | 0x36 => IrOp::IMul(a, b),
        _ => IrOp::IAdd(a, b),
    };
    let val = state.push(op);
    state.write_sgpr(sdst, val, false);
    Ok(())
}

pub(crate) fn lift_sopk(state: &mut LiftState, inst: &Instruction) {
    let w0 = inst.words()[0];
    let sdst = ((w0 >> 16) & 0x7F) as u8;
    let imm = i32::from(((w0 & 0xFFFF) as u16).cast_signed()).cast_unsigned();
    let imm_val = state.push(IrOp::ConstU32(imm));
    let val = match inst.opcode {
        0x0F => {
            let cur = state.read_sgpr(sdst, false);
            state.push(IrOp::IAdd(cur, imm_val))
        }
        0x10 => {
            let cur = state.read_sgpr(sdst, false);
            state.push(IrOp::IMul(cur, imm_val))
        }
        _ => imm_val,
    };
    state.write_sgpr(sdst, val, false);
}

pub(crate) fn lift_sopp(state: &mut LiftState, inst: &Instruction) {
    if matches!(inst.opcode, 0x01 | 0x1B | 0x1E | 0x1F) {
        state.push(IrOp::Return);
    }
}
