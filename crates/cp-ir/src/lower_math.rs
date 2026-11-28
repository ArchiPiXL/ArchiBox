//! SPIR-V 1.6 lowering for `VOP1`/`VOP3` math, transcendentals, and type conversions (`IR-03`).

use crate::lower_spirv::LowerCtx;
use crate::{IrOp, ValueId};
use cp_spirv::{GlslStd450, Id, Op};

pub(crate) fn emit_math_op(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::FNeg(v) => emit_unary(ctx, ctx.f32_ty, Op::FNegate, v),
        IrOp::FAbs(v) => emit_glsl_unary(ctx, GlslStd450::FAbs, v),
        IrOp::FSqrt(v) => emit_glsl_unary(ctx, GlslStd450::Sqrt, v),
        IrOp::FRsq(v) => emit_glsl_unary(ctx, GlslStd450::InverseSqrt, v),
        IrOp::FRcp(v) => emit_frcp(ctx, v),
        IrOp::FFloor(v) => emit_glsl_unary(ctx, GlslStd450::Floor, v),
        IrOp::FFract(v) => emit_glsl_unary(ctx, GlslStd450::Fract, v),
        IrOp::FSin(v) => emit_glsl_unary(ctx, GlslStd450::Sin, v),
        IrOp::FCos(v) => emit_glsl_unary(ctx, GlslStd450::Cos, v),
        IrOp::FExp2(v) => emit_glsl_unary(ctx, GlslStd450::Exp2, v),
        IrOp::FLog2(v) => emit_glsl_unary(ctx, GlslStd450::Log2, v),
        IrOp::Fma(a, b, c) => emit_fma(ctx, a, b, c),
        other => emit_cvt_op(ctx, other),
    }
}

fn emit_cvt_op(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::CvtF32ToI32(v) => emit_unary(ctx, ctx.u32_ty, Op::ConvertFToS, v),
        IrOp::CvtI32ToF32(v) => emit_unary(ctx, ctx.f32_ty, Op::ConvertSToF, v),
        IrOp::CvtF32ToU32(v) => emit_unary(ctx, ctx.u32_ty, Op::ConvertFToU, v),
        IrOp::CvtU32ToF32(v) => emit_unary(ctx, ctx.f32_ty, Op::ConvertUToF, v),
        IrOp::LdsLoad(idx) => emit_lds_load(ctx, idx),
        IrOp::LdsStore(idx, val) => emit_lds_store(ctx, idx, val),
        IrOp::LdsAtomicAdd(idx, val) => emit_lds_atomic_add(ctx, idx, val),
        IrOp::Barrier => emit_barrier(ctx),
        _ => Id(0),
    }
}

fn emit_lds_load(ctx: &mut LowerCtx, idx: ValueId) -> Id {
    let Some(ptr) = ctx.emit_lds_ptr(idx) else {
        return Id(0);
    };
    let res = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::Load, &[ctx.u32_ty.0, res.0, ptr.0]);
    res
}

fn emit_lds_store(ctx: &mut LowerCtx, idx: ValueId, val: ValueId) -> Id {
    if let Some(ptr) = ctx.emit_lds_ptr(idx) {
        let v = ctx.val(val);
        ctx.module.emit_code(Op::Store, &[ptr.0, v]);
    }
    Id(0)
}

fn emit_lds_atomic_add(ctx: &mut LowerCtx, idx: ValueId, val: ValueId) -> Id {
    let Some(ptr) = ctx.emit_lds_ptr(idx) else {
        return Id(0);
    };
    let scope = ctx.emit_const(ctx.u32_ty, 2); // Workgroup
    let sem = ctx.emit_const(ctx.u32_ty, 0); // Relaxed
    let v = ctx.val(val);
    let res = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::AtomicIAdd, &[ctx.u32_ty.0, res.0, ptr.0, scope.0, sem.0, v]);
    res
}

fn emit_barrier(ctx: &mut LowerCtx) -> Id {
    let scope = ctx.emit_const(ctx.u32_ty, 2); // Workgroup
    let sem = ctx.emit_const(ctx.u32_ty, 0x108); // AcquireRelease | WorkgroupMemory
    ctx.module
        .emit_code(Op::ControlBarrier, &[scope.0, scope.0, sem.0]);
    Id(0)
}

fn emit_unary(ctx: &mut LowerCtx, ty: Id, op: Op, v: ValueId) -> Id {
    let res = ctx.module.fresh_id();
    let val = ctx.val(v);
    ctx.module.emit_code(op, &[ty.0, res.0, val]);
    res
}

fn emit_glsl_unary(ctx: &mut LowerCtx, ext_op: GlslStd450, v: ValueId) -> Id {
    let res = ctx.module.fresh_id();
    let val = ctx.val(v);
    ctx.module.emit_code(
        Op::ExtInst,
        &[ctx.f32_ty.0, res.0, ctx.glsl_ext.0, ext_op as u32, val],
    );
    res
}

fn emit_frcp(ctx: &mut LowerCtx, v: ValueId) -> Id {
    let one = ctx.emit_const(ctx.f32_ty, 1.0_f32.to_bits());
    let val = ctx.val(v);
    let res = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::FDiv, &[ctx.f32_ty.0, res.0, one.0, val]);
    res
}

fn emit_fma(ctx: &mut LowerCtx, a: ValueId, b: ValueId, c: ValueId) -> Id {
    let res = ctx.module.fresh_id();
    let av = ctx.val(a);
    let bv = ctx.val(b);
    let cv = ctx.val(c);
    ctx.module.emit_code(
        Op::ExtInst,
        &[
            ctx.f32_ty.0,
            res.0,
            ctx.glsl_ext.0,
            GlslStd450::Fma as u32,
            av,
            bv,
            cv,
        ],
    );
    res
}
