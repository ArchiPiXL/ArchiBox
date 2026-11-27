//! GFX10 memory, image, interpolation, LDS, and export lifters.

use crate::lift::LiftState;
use crate::{IrError, IrOp};
use cp_gfx10::{Encoding, Instruction};

pub(crate) fn lift_mem(state: &mut LiftState, inst: &Instruction) -> Result<(), IrError> {
    match inst.encoding {
        Encoding::Smem => lift_smem(state, inst),
        Encoding::Mubuf | Encoding::Mtbuf => lift_buf(state, inst),
        Encoding::Mimg => lift_mimg(state, inst),
        Encoding::Ds | Encoding::Flat | Encoding::Global | Encoding::Scratch => {
            lift_generic_vmem(state, inst);
        }
        Encoding::Vintrp => lift_vintrp(state, inst),
        Encoding::Exp => lift_exp(state, inst),
        _ => {
            return Err(IrError {
                offset: inst.offset,
                reason: "unexpected encoding in lift_mem",
            });
        }
    }
    Ok(())
}

fn lift_smem(state: &mut LiftState, inst: &Instruction) {
    let w0 = inst.words()[0];
    let sdst = ((w0 >> 6) & 0x7F) as u8;
    let is_store = matches!(inst.opcode, 0x10..=0x1A);
    let idx = state.push(IrOp::ConstU32(0));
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

fn lift_mimg(state: &mut LiftState, inst: &Instruction) {
    let w1 = inst.words()[1];
    let vdata = ((w1 >> 8) & 0xFF) as u8;
    let lane = state.push(IrOp::LaneId);
    let is_store = matches!(inst.opcode, 0x08..=0x0F);
    if is_store {
        let val = state.read_vgpr(vdata, false);
        state.push(IrOp::StoreU32(lane, val));
    } else {
        let val = state.push(IrOp::LoadU32(lane));
        state.write_vgpr(vdata, val, false);
    }
}

fn lift_generic_vmem(state: &mut LiftState, inst: &Instruction) {
    let w1 = inst.words()[1];
    let vdst = ((w1 >> 24) & 0xFF) as u8;
    let _ = state.read_vgpr_pair(vdst);
    let zero = state.push(IrOp::ConstU32(0));
    state.write_vgpr(vdst, zero, false);
}

fn lift_vintrp(state: &mut LiftState, inst: &Instruction) {
    let w0 = inst.words()[0];
    let vdst = ((w0 >> 18) & 0xFF) as u8;
    let zero = state.push(IrOp::ConstF32(0));
    state.write_vgpr(vdst, zero, true);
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
