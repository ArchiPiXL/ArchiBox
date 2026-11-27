//! Pure control-flow classification and far-jump resolution for GFX10.

use crate::{DecodeError, Encoding, Instruction};

const SOPP_ENDPGM_OPS: [u16; 4] = [0x01, 0x1B, 0x1E, 0x1F];
const SOPP_BRANCH: u16 = 0x02;
const SOPK_CALL_B64: u16 = 0x16;
const SOP1_GETPC_B64: u16 = 0x1F;
const SOP1_SETPC_B64: u16 = 0x20;
const SOP2_ADD_U32: u16 = 0x00;
const SOP2_SUB_U32: u16 = 0x01;

/// Pure control-flow successor(s) of a single decoded GFX10 instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlFlow {
    /// Fall through to the immediately following instruction.
    Next,
    /// Terminates this control-flow path (`s_endpgm`, indirect jump, etc.).
    Stop,
    /// Unconditional transfer to `target` byte offset.
    Jump(usize),
    /// Conditional branch or call: visits both `target` and fallthrough.
    Branch(usize),
}

/// Computes the control-flow successor of `inst`, resolving compiler far jumps.
pub(crate) fn next_flow<'a>(
    inst: &Instruction,
    code_len: usize,
    before: impl Fn(usize) -> Option<&'a Instruction>,
) -> Result<ControlFlow, DecodeError> {
    let base = direct_flow(inst, code_len)?;
    if base == ControlFlow::Stop
        && inst.encoding == Encoding::Sop1
        && inst.opcode == SOP1_SETPC_B64
    {
        return Ok(resolve_far_jump(inst, code_len, before)?.map_or(ControlFlow::Stop, ControlFlow::Jump));
    }
    Ok(base)
}

fn direct_flow(inst: &Instruction, code_len: usize) -> Result<ControlFlow, DecodeError> {
    let next = inst.offset + inst.byte_len();
    match inst.encoding {
        Encoding::Sopp if SOPP_ENDPGM_OPS.contains(&inst.opcode) => Ok(ControlFlow::Stop),
        Encoding::Sopp if inst.opcode == SOPP_BRANCH => {
            Ok(ControlFlow::Jump(branch_target(inst, next, code_len)?))
        }
        Encoding::Sopp if is_cbranch(inst.opcode) => {
            Ok(ControlFlow::Branch(branch_target(inst, next, code_len)?))
        }
        Encoding::Sopk if inst.opcode == SOPK_CALL_B64 => {
            Ok(ControlFlow::Branch(branch_target(inst, next, code_len)?))
        }
        Encoding::Sop1 if inst.opcode == SOP1_SETPC_B64 => Ok(ControlFlow::Stop),
        _ => Ok(ControlFlow::Next),
    }
}

const fn is_cbranch(opcode: u16) -> bool {
    matches!(opcode, 0x04..=0x09 | 0x17..=0x1A)
}

fn branch_target(inst: &Instruction, next: usize, code_len: usize) -> Result<usize, DecodeError> {
    let simm16 = (inst.words()[0] & 0xFFFF) as u16;
    let delta = 4 * i64::from(simm16.cast_signed());
    let next_i64 = i64::try_from(next).map_err(|_| DecodeError {
        offset: inst.offset,
        reason: "instruction offset overflow",
    })?;
    usize::try_from(next_i64 + delta)
        .ok()
        .filter(|&target| target < code_len)
        .ok_or(DecodeError {
            offset: inst.offset,
            reason: "branch target outside code bounds",
        })
}

fn resolve_far_jump<'a>(
    setpc: &Instruction,
    code_len: usize,
    before: impl Fn(usize) -> Option<&'a Instruction>,
) -> Result<Option<usize>, DecodeError> {
    let reg = setpc.words()[0] & 0xFF;
    let mut delta: Option<i64> = None;
    let mut cursor = setpc.offset;
    for _ in 0..4 {
        let Some(prev) = before(cursor).filter(|p| p.offset + p.byte_len() == cursor) else {
            break;
        };
        if let Some(d) = match_far_delta(prev, reg, delta) {
            delta = Some(d);
        } else if is_getpc_for(prev, reg) {
            return finish_far_jump(prev.offset, delta, setpc.offset, code_len);
        }
        cursor = prev.offset;
    }
    Ok(None)
}

fn match_far_delta(prev: &Instruction, reg: u32, existing: Option<i64>) -> Option<i64> {
    if existing.is_some() || prev.encoding != Encoding::Sop2 {
        return None;
    }
    let w0 = prev.words()[0];
    let (sdst, ssrc0, ssrc1) = ((w0 >> 16) & 0x7F, w0 & 0xFF, (w0 >> 8) & 0xFF);
    if sdst != reg || ssrc0 != reg || ssrc1 != 0xFF || prev.words().len() < 2 {
        return None;
    }
    let literal = i64::from(prev.words()[1].cast_signed());
    match prev.opcode {
        SOP2_ADD_U32 => Some(literal),
        SOP2_SUB_U32 => Some(-literal),
        _ => None,
    }
}

fn is_getpc_for(prev: &Instruction, reg: u32) -> bool {
    let sdst = (prev.words()[0] >> 16) & 0x7F;
    prev.encoding == Encoding::Sop1 && prev.opcode == SOP1_GETPC_B64 && sdst == reg
}

fn finish_far_jump(
    getpc_offset: usize,
    delta: Option<i64>,
    setpc_offset: usize,
    code_len: usize,
) -> Result<Option<usize>, DecodeError> {
    let Some(offset_delta) = delta else {
        return Ok(None);
    };
    let base = i64::try_from(getpc_offset + 4).map_err(|_| DecodeError {
        offset: setpc_offset,
        reason: "far jump base overflow",
    })?;
    usize::try_from(base + offset_delta)
        .ok()
        .filter(|&target| target < code_len)
        .map(Some)
        .ok_or(DecodeError {
            offset: setpc_offset,
            reason: "far jump target outside code bounds",
        })
}
