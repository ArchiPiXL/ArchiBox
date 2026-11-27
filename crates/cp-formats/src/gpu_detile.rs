//! Pure `cp-ir` GPU compute shader generator for 8x8 `u32` micro-tile detiling.

use cp_ir::{IrOp, IrProgram, ValueId};

struct IrBuilder {
    ops: Vec<IrOp>,
}

impl IrBuilder {
    fn push(&mut self, op: IrOp) -> ValueId {
        let id = ValueId(u32::try_from(self.ops.len()).unwrap_or(0));
        self.ops.push(op);
        id
    }

    fn masked_shl(&mut self, lane: ValueId, mask: u32, shift: u32) -> ValueId {
        let m = self.push(IrOp::ConstU32(mask));
        let bits = self.push(IrOp::BitAnd(lane, m));
        if shift == 0 {
            return bits;
        }
        let s = self.push(IrOp::ConstU32(shift));
        self.push(IrOp::Shl(bits, s))
    }

    fn masked_shr(&mut self, lane: ValueId, mask: u32, shift: u32) -> ValueId {
        let m = self.push(IrOp::ConstU32(mask));
        let bits = self.push(IrOp::BitAnd(lane, m));
        let s = self.push(IrOp::ConstU32(shift));
        self.push(IrOp::ShrU(bits, s))
    }
}

/// Builds a pure Wave64 `IrProgram` that detiles one 8x8 `u32` micro-tile
/// (64 texels) from `ssbo[0..64]` into `ssbo[64..128]` on the GPU.
#[must_use]
pub fn build_gpu_detile_microtile_ir() -> IrProgram {
    let mut b = IrBuilder { ops: Vec::new() };
    let lane = b.push(IrOp::LaneId);
    // Morton(x = lane & 7, y = lane >> 3) from linear lane bits 0..5:
    let x0 = b.masked_shl(lane, 0x01, 0);
    let x1 = b.masked_shl(lane, 0x02, 1);
    let x2 = b.masked_shl(lane, 0x04, 2);
    let y0 = b.masked_shr(lane, 0x08, 2);
    let y1 = b.masked_shr(lane, 0x10, 1);
    let y2 = b.masked_shl(lane, 0x20, 0);

    let m0 = b.push(IrOp::BitOr(x0, y0));
    let m1 = b.push(IrOp::BitOr(x1, y1));
    let m2 = b.push(IrOp::BitOr(x2, y2));
    let m01 = b.push(IrOp::BitOr(m0, m1));
    let tiled_idx = b.push(IrOp::BitOr(m01, m2));

    let texel = b.push(IrOp::LoadU32(tiled_idx));
    let out_base = b.push(IrOp::ConstU32(64));
    let out_idx = b.push(IrOp::IAdd(out_base, lane));
    b.push(IrOp::StoreU32(out_idx, texel));
    b.push(IrOp::Return);

    IrProgram {
        ops: b.ops,
        local_size: [64, 1, 1],
    }
}
