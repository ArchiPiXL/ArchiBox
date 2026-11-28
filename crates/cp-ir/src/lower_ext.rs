//! SPIR-V 1.6 lowering helpers for extended RDNA 2 ISA ops (`FRoundEven`, `PackHalf2x16`, `SadU8`, `PermLane16`).

use crate::lower_spirv::LowerCtx;
use crate::ValueId;
use cp_spirv::{GlslStd450, Id, Op};

const SCOPE_SUBGROUP: u32 = 3;

pub(crate) fn emit_fround_even(ctx: &mut LowerCtx, v: ValueId) -> Id {
    let res = ctx.module.fresh_id();
    let val = ctx.val(v);
    ctx.module.emit_code(
        Op::ExtInst,
        &[
            ctx.f32_ty.0,
            res.0,
            ctx.glsl_ext.0,
            GlslStd450::RoundEven as u32,
            val,
        ],
    );
    res
}

pub(crate) fn emit_pack_half2x16(ctx: &mut LowerCtx, lo: ValueId, hi: ValueId) -> Id {
    let vec_id = ctx.module.fresh_id();
    let (lo_v, hi_v) = (ctx.val(lo), ctx.val(hi));
    ctx.module.emit_code(
        Op::CompositeConstruct,
        &[ctx.v2f32_ty.0, vec_id.0, lo_v, hi_v],
    );
    let res = ctx.module.fresh_id();
    ctx.module.emit_code(
        Op::ExtInst,
        &[
            ctx.u32_ty.0,
            res.0,
            ctx.glsl_ext.0,
            GlslStd450::PackHalf2x16 as u32,
            vec_id.0,
        ],
    );
    res
}

pub(crate) fn emit_sad_u8(ctx: &mut LowerCtx, a: ValueId, b: ValueId, acc: ValueId) -> Id {
    let (av, bv) = (ctx.val(a), ctx.val(b));
    let mask_ff = ctx.emit_const(ctx.u32_ty, 0xFF);
    let mut sum = Id(ctx.val(acc));
    for shift in [0_u32, 8, 16, 24] {
        let ba = extract_byte(ctx, av, shift, mask_ff);
        let bb = extract_byte(ctx, bv, shift, mask_ff);
        let hi = emit_glsl_u32_bin(ctx, GlslStd450::UMax, ba, bb);
        let lo = emit_glsl_u32_bin(ctx, GlslStd450::UMin, ba, bb);
        let diff = ctx.module.fresh_id();
        ctx.module
            .emit_code(Op::ISub, &[ctx.u32_ty.0, diff.0, hi.0, lo.0]);
        let next = ctx.module.fresh_id();
        ctx.module
            .emit_code(Op::IAdd, &[ctx.u32_ty.0, next.0, sum.0, diff.0]);
        sum = next;
    }
    sum
}

pub(crate) fn emit_perm_lane16(ctx: &mut LowerCtx, val: ValueId, sel: ValueId) -> Id {
    let scope = ctx.emit_const(ctx.u32_ty, SCOPE_SUBGROUP);
    let res = ctx.module.fresh_id();
    let (v, s) = (ctx.val(val), ctx.val(sel));
    ctx.module.emit_code(
        Op::GroupNonUniformShuffle,
        &[ctx.u32_ty.0, res.0, scope.0, v, s],
    );
    res
}

fn extract_byte(ctx: &mut LowerCtx, word: u32, shift: u32, mask_ff: Id) -> Id {
    let shifted = if shift == 0 {
        Id(word)
    } else {
        let c = ctx.emit_const(ctx.u32_ty, shift);
        let s = ctx.module.fresh_id();
        ctx.module
            .emit_code(Op::ShiftRightLogical, &[ctx.u32_ty.0, s.0, word, c.0]);
        s
    };
    let byte = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::BitwiseAnd, &[ctx.u32_ty.0, byte.0, shifted.0, mask_ff.0]);
    byte
}

fn emit_glsl_u32_bin(ctx: &mut LowerCtx, op: GlslStd450, lhs: Id, rhs: Id) -> Id {
    let res = ctx.module.fresh_id();
    ctx.module.emit_code(
        Op::ExtInst,
        &[ctx.u32_ty.0, res.0, ctx.glsl_ext.0, op as u32, lhs.0, rhs.0],
    );
    res
}
