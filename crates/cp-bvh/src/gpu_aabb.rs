//! Pure `cp-ir` Wave64 GPU ray-AABB64 slab intersection kernel.

use cp_ir::{IrOp, IrProgram, ValueId};

struct Builder {
    ops: Vec<IrOp>,
}

impl Builder {
    fn push(&mut self, op: IrOp) -> ValueId {
        let id = ValueId(u32::try_from(self.ops.len()).unwrap_or(0));
        self.ops.push(op);
        id
    }

    fn load_f32(&mut self, idx: ValueId) -> ValueId {
        let raw = self.push(IrOp::LoadU32(idx));
        self.push(IrOp::BitcastF32(raw))
    }

    fn load_const_f32(&mut self, slot: u32) -> ValueId {
        let idx = self.push(IrOp::ConstU32(slot));
        self.load_f32(idx)
    }

    fn load_box_field(&mut self, base: ValueId, field: u32) -> ValueId {
        let off = self.push(IrOp::ConstU32(field));
        let idx = self.push(IrOp::IAdd(base, off));
        self.load_f32(idx)
    }

    fn slab_axis(&mut self, base: ValueId, axis: u32, bounds: (ValueId, ValueId)) -> (ValueId, ValueId) {
        let origin = self.load_const_f32(axis);
        let inv_d = self.load_const_f32(4 + axis);
        let bmin = self.load_box_field(base, axis);
        let bmax = self.load_box_field(base, 3 + axis);
        let d0 = self.push(IrOp::FSub(bmin, origin));
        let d1 = self.push(IrOp::FSub(bmax, origin));
        let t0 = self.push(IrOp::FMul(d0, inv_d));
        let t1 = self.push(IrOp::FMul(d1, inv_d));
        let lo = self.push(IrOp::FMin(t0, t1));
        let hi = self.push(IrOp::FMax(t0, t1));
        let next_min = self.push(IrOp::FMax(bounds.0, lo));
        let next_max = self.push(IrOp::FMin(bounds.1, hi));
        (next_min, next_max)
    }
}

/// Builds a Wave64 `IrProgram` that intersects one ray (`ssbo[0..8]`) against
/// 64 AABBs (`ssbo[8 + lane*6 .. +6]`) and writes `t_near` or `-1.0f` to
/// `ssbo[392 + lane]`.
#[must_use]
pub fn build_gpu_aabb64_ir() -> IrProgram {
    let mut b = Builder { ops: Vec::new() };
    let lane = b.push(IrOp::LaneId);
    let six = b.push(IrOp::ConstU32(6));
    let eight = b.push(IrOp::ConstU32(8));
    let scaled = b.push(IrOp::IMul(lane, six));
    let base = b.push(IrOp::IAdd(eight, scaled));

    let t_min0 = b.push(IrOp::ConstF32(0.0_f32.to_bits()));
    let t_max0 = b.load_const_f32(3);
    let b0 = b.slab_axis(base, 0, (t_min0, t_max0));
    let b1 = b.slab_axis(base, 1, b0);
    let (t_min, t_max) = b.slab_axis(base, 2, b1);

    let hit = b.push(IrOp::FLe(t_min, t_max));
    let miss = b.push(IrOp::ConstF32((-1.0_f32).to_bits()));
    let res_f = b.push(IrOp::SelectF32(hit, t_min, miss));
    let res_u = b.push(IrOp::BitcastU32(res_f));

    let out_base = b.push(IrOp::ConstU32(392));
    let out_idx = b.push(IrOp::IAdd(out_base, lane));
    b.push(IrOp::StoreU32(out_idx, res_u));
    b.push(IrOp::Return);

    IrProgram {
        ops: b.ops,
        local_size: [64, 1, 1],
    }
}
