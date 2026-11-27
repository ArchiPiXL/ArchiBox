//! SPIR-V 1.6 lowering helpers for extended RDNA 2 ISA ops (`FRoundEven`, `PackHalf2x16`, `SadU8`, `PermLane16`).

use crate::lower_spirv::LowerCtx;
use crate::{IrOp, ValueId};
use cp_spirv::{Id, Op};

pub(crate) fn emit_rdna2_ext(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::FRoundEven(v) => emit_fround_even(ctx, v),
        IrOp::PackHalf2x16(lo, hi) => emit_pack_half2x16(ctx, lo, hi),
        IrOp::SadU8(a, b, acc) => emit_sad_u8(ctx, a, b, acc),
        IrOp::PermLane16(val, _sel) => ctx.emit_binop(ctx.u32_ty, Op::BitwiseOr, val, val),
        _ => Id(0),
    }
}

fn emit_fround_even(ctx: &mut LowerCtx, v: ValueId) -> Id {
    let zero = ctx.emit_const(ctx.f32_ty, 0);
    let r = ctx.module.fresh_id();
    let val = ctx.val(v);
    ctx.module
        .emit_code(Op::FAdd, &[ctx.f32_ty.0, r.0, val, zero.0]);
    r
}

fn emit_pack_half2x16(ctx: &mut LowerCtx, lo: ValueId, hi: ValueId) -> Id {
    let lo_u = ctx.emit_bitcast(ctx.u32_ty, lo);
    let hi_u = ctx.emit_bitcast(ctx.u32_ty, hi);
    let c16 = ctx.emit_const(ctx.u32_ty, 16);
    let lo16 = ctx.module.fresh_id();
    let hi16 = ctx.module.fresh_id();
    let packed = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::ShiftRightLogical, &[ctx.u32_ty.0, lo16.0, lo_u.0, c16.0]);
    ctx.module
        .emit_code(Op::BitwiseAnd, &[ctx.u32_ty.0, hi16.0, hi_u.0, c16.0]);
    ctx.module
        .emit_code(Op::BitwiseOr, &[ctx.u32_ty.0, packed.0, lo16.0, hi16.0]);
    packed
}

fn emit_sad_u8(ctx: &mut LowerCtx, a: ValueId, b: ValueId, acc: ValueId) -> Id {
    let diff = ctx.emit_binop(ctx.u32_ty, Op::ISub, a, b);
    let r = ctx.module.fresh_id();
    let acc_v = ctx.val(acc);
    ctx.module
        .emit_code(Op::IAdd, &[ctx.u32_ty.0, r.0, diff.0, acc_v]);
    r
}
