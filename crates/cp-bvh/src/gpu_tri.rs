//! Pure `cp-ir` Wave64 GPU Möller-Trumbore ray-triangle kernel + Box4 sorter.

use cp_ir::{IrOp, IrProgram, ValueId};

type Vec3Id = [ValueId; 3];

struct TriBuilder {
    ops: Vec<IrOp>,
}

impl TriBuilder {
    fn push(&mut self, op: IrOp) -> ValueId {
        let id = ValueId(u32::try_from(self.ops.len()).unwrap_or(0));
        self.ops.push(op);
        id
    }

    fn load_f32(&mut self, idx: ValueId) -> ValueId {
        let raw = self.push(IrOp::LoadU32(idx));
        self.push(IrOp::BitcastF32(raw))
    }

    fn load_vec3(&mut self, base: ValueId, off: u32) -> Vec3Id {
        [
            self.load_field(base, off),
            self.load_field(base, off + 1),
            self.load_field(base, off + 2),
        ]
    }

    fn load_field(&mut self, base: ValueId, off: u32) -> ValueId {
        let c = self.push(IrOp::ConstU32(off));
        let idx = self.push(IrOp::IAdd(base, c));
        self.load_f32(idx)
    }

    fn sub3(&mut self, a: Vec3Id, b: Vec3Id) -> Vec3Id {
        [
            self.push(IrOp::FSub(a[0], b[0])),
            self.push(IrOp::FSub(a[1], b[1])),
            self.push(IrOp::FSub(a[2], b[2])),
        ]
    }

    fn dot3(&mut self, a: Vec3Id, b: Vec3Id) -> ValueId {
        let p0 = self.push(IrOp::FMul(a[0], b[0]));
        let p1 = self.push(IrOp::FMul(a[1], b[1]));
        let p2 = self.push(IrOp::FMul(a[2], b[2]));
        let s01 = self.push(IrOp::FAdd(p0, p1));
        self.push(IrOp::FAdd(s01, p2))
    }

    fn cross3(&mut self, a: Vec3Id, b: Vec3Id) -> Vec3Id {
        let cx = self.cross_comp((a[1], b[2]), (a[2], b[1]));
        let cy = self.cross_comp((a[2], b[0]), (a[0], b[2]));
        let cz = self.cross_comp((a[0], b[1]), (a[1], b[0]));
        [cx, cy, cz]
    }

    fn cross_comp(&mut self, pos: (ValueId, ValueId), neg: (ValueId, ValueId)) -> ValueId {
        let l = self.push(IrOp::FMul(pos.0, pos.1));
        let r = self.push(IrOp::FMul(neg.0, neg.1));
        self.push(IrOp::FSub(l, r))
    }

    fn gate(&mut self, cond: ValueId, val: ValueId, miss: ValueId) -> ValueId {
        self.push(IrOp::SelectF32(cond, val, miss))
    }
}

/// Builds a Wave64 `IrProgram` that intersects one ray (`ssbo[0..8]`:
/// `[ox, oy, oz, t_max, dx, dy, dz, 0]`) against 64 triangles
/// (`ssbo[8 + lane*9 .. +9]`) and writes `[t_or_neg1, u, v]` to
/// `ssbo[584 + lane*3 .. +3]`.
#[must_use]
pub fn build_gpu_tri64_ir() -> IrProgram {
    let mut b = TriBuilder { ops: Vec::new() };
    let lane = b.push(IrOp::LaneId);
    let zero_u = b.push(IrOp::ConstU32(0));
    let origin = b.load_vec3(zero_u, 0);
    let t_max = b.load_field(zero_u, 3);
    let dir = b.load_vec3(zero_u, 4);

    let nine = b.push(IrOp::ConstU32(9));
    let eight = b.push(IrOp::ConstU32(8));
    let scaled = b.push(IrOp::IMul(lane, nine));
    let base = b.push(IrOp::IAdd(eight, scaled));
    let v0 = b.load_vec3(base, 0);
    let v1 = b.load_vec3(base, 3);
    let v2 = b.load_vec3(base, 6);

    let (t_out, u, v) = emit_moller_trumbore(&mut b, (origin, dir, t_max), (v0, v1, v2));
    emit_tri_store(&mut b, lane, (t_out, u, v));
    b.push(IrOp::Return);

    IrProgram {
        ops: b.ops,
        local_size: [64, 1, 1],
    }
}

fn emit_moller_trumbore(
    b: &mut TriBuilder,
    ray: (Vec3Id, Vec3Id, ValueId),
    tri: (Vec3Id, Vec3Id, Vec3Id),
) -> (ValueId, ValueId, ValueId) {
    let (origin, dir, t_max) = ray;
    let e1 = b.sub3(tri.1, tri.0);
    let e2 = b.sub3(tri.2, tri.0);
    let pvec = b.cross3(dir, e2);
    let det = b.dot3(e1, pvec);
    let one = b.push(IrOp::ConstF32(1.0_f32.to_bits()));
    let zero = b.push(IrOp::ConstF32(0.0_f32.to_bits()));
    let miss = b.push(IrOp::ConstF32((-1.0_f32).to_bits()));
    let inv_det = b.push(IrOp::FDiv(one, det));

    let tvec = b.sub3(origin, tri.0);
    let u_num = b.dot3(tvec, pvec);
    let u = b.push(IrOp::FMul(u_num, inv_det));
    let qvec = b.cross3(tvec, e1);
    let v_num = b.dot3(dir, qvec);
    let v = b.push(IrOp::FMul(v_num, inv_det));
    let t_num = b.dot3(e2, qvec);
    let t = b.push(IrOp::FMul(t_num, inv_det));

    let uv = b.push(IrOp::FAdd(u, v));
    let c0 = b.push(IrOp::FLe(zero, u));
    let c1 = b.push(IrOp::FLe(zero, v));
    let c2 = b.push(IrOp::FLe(uv, one));
    let c3 = b.push(IrOp::FLe(zero, t));
    let c4 = b.push(IrOp::FLe(t, t_max));

    let t = b.gate(c0, t, miss);
    let t = b.gate(c1, t, miss);
    let t = b.gate(c2, t, miss);
    let t = b.gate(c3, t, miss);
    let t = b.gate(c4, t, miss);
    (t, u, v)
}

fn emit_tri_store(b: &mut TriBuilder, lane: ValueId, res: (ValueId, ValueId, ValueId)) {
    let three = b.push(IrOp::ConstU32(3));
    let out_start = b.push(IrOp::ConstU32(584));
    let off = b.push(IrOp::IMul(lane, three));
    let base = b.push(IrOp::IAdd(out_start, off));
    for (slot, val) in [res.0, res.1, res.2].into_iter().enumerate() {
        let k = b.push(IrOp::ConstU32(u32::try_from(slot).unwrap_or(0)));
        let idx = b.push(IrOp::IAdd(base, k));
        let bits = b.push(IrOp::BitcastU32(val));
        b.push(IrOp::StoreU32(idx, bits));
    }
}

/// Sorts 4 GPU AABB `t_near` results (`< 0.0` = miss) front-to-back into child indices.
#[must_use]
pub fn sort_box4_hits(t_vals: [f32; 4]) -> Vec<u8> {
    let mut hits: Vec<(u8, f32)> = t_vals
        .into_iter()
        .enumerate()
        .filter(|&(_, t)| t >= 0.0)
        .map(|(i, t)| (u8::try_from(i).unwrap_or(0), t))
        .collect();
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    hits.into_iter().map(|(child, _)| child).collect()
}
