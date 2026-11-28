//! Pure Paired-Wave64-on-Wave32 IR transform for NVIDIA Ada Lovelace GPUs.
//!
//! Halves `local_size[0]` from 64 to 32 and runs both console lane `n` and
//! `n + 32` per host Wave32 thread, preserving multi-workgroup 64-lane indices:
//! `console_lane = ((GlobalInvocationId.x >> 5) << 6) | (GlobalInvocationId.x & 31) + offset`.

use crate::{IrOp, IrProgram, ValueId};

/// Lowers a Wave64 (`local_size[0] == 64`) compute program into a Wave32-paired
/// (`local_size[0] == 32`) program. Non-Wave64 programs are returned unchanged.
#[must_use]
pub fn pair_wave64_for_wave32(program: &IrProgram) -> IrProgram {
    if program.local_size[0] != 64 {
        return program.clone();
    }
    let mut ops = Vec::with_capacity(program.ops.len() * 2 + 12);
    let _pass0 = emit_lane_pass(&program.ops, &mut ops, 0);
    let _pass1 = emit_lane_pass(&program.ops, &mut ops, 32);
    ops.push(IrOp::Return);
    IrProgram {
        ops,
        local_size: [32, program.local_size[1], program.local_size[2]],
    }
}

fn emit_lane_pass(src: &[IrOp], out: &mut Vec<IrOp>, lane_offset: u32) -> Vec<ValueId> {
    let mut map = Vec::with_capacity(src.len());
    for &op in src {
        let mapped = match op {
            IrOp::Return => ValueId(0),
            IrOp::LaneId => emit_lane_id(out, lane_offset),
            other => push_op(out, remap_op(other, &map)),
        };
        map.push(mapped);
    }
    map
}

fn emit_lane_id(out: &mut Vec<IrOp>, lane_offset: u32) -> ValueId {
    let gid = push_op(out, IrOp::LaneId);
    let c5 = push_op(out, IrOp::ConstU32(5));
    let c6 = push_op(out, IrOp::ConstU32(6));
    let c31 = push_op(out, IrOp::ConstU32(31));
    let wg = push_op(out, IrOp::ShrU(gid, c5));
    let wg_base = push_op(out, IrOp::Shl(wg, c6));
    let local = push_op(out, IrOp::BitAnd(gid, c31));
    let base = push_op(out, IrOp::BitOr(wg_base, local));
    if lane_offset == 0 {
        return base;
    }
    let bias = push_op(out, IrOp::ConstU32(lane_offset));
    push_op(out, IrOp::IAdd(base, bias))
}

fn push_op(out: &mut Vec<IrOp>, op: IrOp) -> ValueId {
    let id = ValueId(u32::try_from(out.len()).unwrap_or(0));
    out.push(op);
    id
}

fn remap_op(op: IrOp, map: &[ValueId]) -> IrOp {
    let r = |id: ValueId| map.get(id.0 as usize).copied().unwrap_or(id);
    match op {
        IrOp::LoadU32(idx) => IrOp::LoadU32(r(idx)),
        IrOp::StoreU32(idx, val) => IrOp::StoreU32(r(idx), r(val)),
        IrOp::LdsLoad(idx) => IrOp::LdsLoad(r(idx)),
        IrOp::LdsStore(idx, val) => IrOp::LdsStore(r(idx), r(val)),
        IrOp::LdsAtomicAdd(idx, val) => IrOp::LdsAtomicAdd(r(idx), r(val)),
        IrOp::BitcastF32(v) => IrOp::BitcastF32(r(v)),
        IrOp::BitcastU32(v) => IrOp::BitcastU32(r(v)),
        IrOp::Export { target, vals } => IrOp::Export {
            target,
            vals: [r(vals[0]), r(vals[1]), r(vals[2]), r(vals[3])],
        },
        other => remap_ext(other, &r),
    }
}

fn remap_ext(op: IrOp, r: &impl Fn(ValueId) -> ValueId) -> IrOp {
    match op {
        IrOp::FRoundEven(v) => IrOp::FRoundEven(r(v)),
        IrOp::PackHalf2x16(a, b) => IrOp::PackHalf2x16(r(a), r(b)),
        IrOp::SadU8(a, b, c) => IrOp::SadU8(r(a), r(b), r(c)),
        IrOp::PermLane16(a, b) => IrOp::PermLane16(r(a), r(b)),
        IrOp::Fma(a, b, c) => IrOp::Fma(r(a), r(b), r(c)),
        other => remap_unary_math(other, r),
    }
}

fn remap_unary_math(op: IrOp, r: &impl Fn(ValueId) -> ValueId) -> IrOp {
    match op {
        IrOp::FNeg(v) => IrOp::FNeg(r(v)),
        IrOp::FAbs(v) => IrOp::FAbs(r(v)),
        IrOp::FSqrt(v) => IrOp::FSqrt(r(v)),
        IrOp::FRsq(v) => IrOp::FRsq(r(v)),
        IrOp::FRcp(v) => IrOp::FRcp(r(v)),
        IrOp::FFloor(v) => IrOp::FFloor(r(v)),
        IrOp::FFract(v) => IrOp::FFract(r(v)),
        IrOp::FSin(v) => IrOp::FSin(r(v)),
        IrOp::FCos(v) => IrOp::FCos(r(v)),
        IrOp::FExp2(v) => IrOp::FExp2(r(v)),
        IrOp::FLog2(v) => IrOp::FLog2(r(v)),
        IrOp::CvtF32ToI32(v) => IrOp::CvtF32ToI32(r(v)),
        IrOp::CvtI32ToF32(v) => IrOp::CvtI32ToF32(r(v)),
        IrOp::CvtF32ToU32(v) => IrOp::CvtF32ToU32(r(v)),
        IrOp::CvtU32ToF32(v) => IrOp::CvtU32ToF32(r(v)),
        other => remap_alu(other, r),
    }
}

fn remap_alu(op: IrOp, r: &impl Fn(ValueId) -> ValueId) -> IrOp {
    match op {
        IrOp::FAdd(a, b) => IrOp::FAdd(r(a), r(b)),
        IrOp::FSub(a, b) => IrOp::FSub(r(a), r(b)),
        IrOp::FMul(a, b) => IrOp::FMul(r(a), r(b)),
        IrOp::FDiv(a, b) => IrOp::FDiv(r(a), r(b)),
        IrOp::FMin(a, b) => IrOp::FMin(r(a), r(b)),
        IrOp::FMax(a, b) => IrOp::FMax(r(a), r(b)),
        IrOp::FLe(a, b) => IrOp::FLe(r(a), r(b)),
        IrOp::SelectF32(c, t, f) => IrOp::SelectF32(r(c), r(t), r(f)),
        other => remap_int_bits(other, r),
    }
}

fn remap_int_bits(op: IrOp, r: &impl Fn(ValueId) -> ValueId) -> IrOp {
    match op {
        IrOp::IAdd(a, b) => IrOp::IAdd(r(a), r(b)),
        IrOp::ISub(a, b) => IrOp::ISub(r(a), r(b)),
        IrOp::IMul(a, b) => IrOp::IMul(r(a), r(b)),
        IrOp::Shl(a, b) => IrOp::Shl(r(a), r(b)),
        IrOp::ShrU(a, b) => IrOp::ShrU(r(a), r(b)),
        IrOp::ShrS(a, b) => IrOp::ShrS(r(a), r(b)),
        IrOp::BitAnd(a, b) => IrOp::BitAnd(r(a), r(b)),
        IrOp::BitOr(a, b) => IrOp::BitOr(r(a), r(b)),
        IrOp::BitXor(a, b) => IrOp::BitXor(r(a), r(b)),
        other => other,
    }
}
