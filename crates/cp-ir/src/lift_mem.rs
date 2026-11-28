//! GFX10 memory and export lifters (`SMEM`, `MUBUF`, `MTBUF`, `EXP`).
//!
//! Unimplemented memory/image/interpolation encodings fail loudly with [`IrError`].

use crate::lift::LiftState;
use crate::{IrError, IrOp};
use cp_gfx10::{Encoding, Instruction};

pub(crate) fn lift_mem(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    match inst.encoding {
        Encoding::Smem => lift_smem(state, inst),
        Encoding::Mubuf | Encoding::Mtbuf => lift_buf(state, inst),
        Encoding::Ds => lift_ds(state, inst)?,
        Encoding::Exp => lift_exp(state, inst),
        Encoding::Mimg => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported MIMG texture/BVH opcode",
            });
        }
        Encoding::Flat | Encoding::Global | Encoding::Scratch => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported FLAT/GLOBAL/SCRATCH memory opcode",
            });
        }
        Encoding::Vintrp => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported VINTRP interpolation opcode",
            });
        }
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unexpected encoding in lift_mem",
            });
        }
    }
    Ok(())
}

fn lift_ds(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    let w0 = inst.words()[0];
    let w1 = inst.words()[1];
    let offset0 = (w0 & 0xFF) >> 2;
    let vaddr = (w1 & 0xFF) as u8;
    let vdata0 = ((w1 >> 8) & 0xFF) as u8;
    let vdst = ((w1 >> 24) & 0xFF) as u8;
    let base_idx = state.read_vgpr(vaddr, false);
    let idx = if offset0 == 0 {
        base_idx
    } else {
        let off = state.push(IrOp::ConstU32(offset0));
        state.push(IrOp::IAdd(base_idx, off))
    };
    match inst.opcode {
        0x0D => {
            let val = state.read_vgpr(vdata0, false);
            state.push(IrOp::LdsStore(idx, val));
        }
        0x36 => {
            let val = state.push(IrOp::LdsLoad(idx));
            state.write_vgpr(vdst, val, false);
        }
        0x00 | 0x20 => {
            let val = state.read_vgpr(vdata0, false);
            let prev = state.push(IrOp::LdsAtomicAdd(idx, val));
            if inst.opcode == 0x20 {
                state.write_vgpr(vdst, prev, false);
            }
        }
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unsupported DS opcode",
            });
        }
    }
    Ok(())
}

fn lift_smem(state: &mut LiftState, inst: &Instruction) {
    let w0 = inst.words()[0];
    let w1 = inst.words().get(1).copied().unwrap_or(0);
    let sdst = ((w0 >> 6) & 0x7F) as u8;
    let is_store = matches!(inst.opcode, 0x10..=0x1A);
    let dword_off = (w1 & 0x000F_FFFF) >> 2;
    let idx = state.push(IrOp::ConstU32(dword_off));
    if is_store {
        let val = state.read_sgpr(sdst, false);
        state.push(IrOp::StoreU32(idx, val));
    } else {
        let val = state.push(IrOp::LoadU32(idx));
        state.write_sgpr(sdst, val, false);
    }
}

fn lift_buf(state: &mut LiftState, inst: &Instruction) {
    let w1 = inst.words()[1];
    let vdata = ((w1 >> 8) & 0xFF) as u8;
    let lane = state.push(IrOp::LaneId);
    let is_store = matches!(inst.opcode, 0x18..=0x1F)
        || (inst.encoding == Encoding::Mtbuf && matches!(inst.opcode, 0x04..=0x07));
    if is_store {
        let val = state.read_vgpr(vdata, false);
        state.push(IrOp::StoreU32(lane, val));
    } else {
        let val = state.push(IrOp::LoadU32(lane));
        state.write_vgpr(vdata, val, false);
    }
}

fn lift_exp(state: &mut LiftState, inst: &Instruction) {
    let w0 = inst.words()[0];
    let w1 = inst.words()[1];
    let target = ((w0 >> 4) & 0x3F) as u8;
    let v0 = state.read_vgpr((w1 & 0xFF) as u8, true);
    let v1 = state.read_vgpr(((w1 >> 8) & 0xFF) as u8, true);
    let v2 = state.read_vgpr(((w1 >> 16) & 0xFF) as u8, true);
    let v3 = state.read_vgpr(((w1 >> 24) & 0xFF) as u8, true);
    state.push(IrOp::Export {
        target,
        vals: [v0, v1, v2, v3],
    });
}
