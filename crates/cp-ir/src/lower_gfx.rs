//! Pure GFX10 `IrProgram` -> Graphics SPIR-V 1.6 (`Vertex` / `Fragment`) lowering.

use crate::lower_spirv::emit_spirv;
use crate::{IrOp, IrProgram, ValueId};
use cp_spirv::{
    BuiltIn, Capability, Decoration, ExecutionModel, Id, ModuleBuilder, Op, StorageClass,
    emit_origin_upper_left,
};

/// Target Vulkan shader stage for SPIR-V 1.6 emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderStage {
    /// Compute shader (`GLCompute`).
    Compute,
    /// Vertex shader (`Vertex` with `BuiltIn Position` output from `EXP POS0`).
    Vertex,
    /// Fragment / pixel shader (`Fragment` with `Location 0` output from `EXP MRT0`).
    Fragment,
}

/// Emits a validated SPIR-V 1.6 module for the requested [`ShaderStage`].
#[must_use]
pub fn emit_stage_spirv(program: &IrProgram, stage: ShaderStage) -> Vec<u32> {
    match stage {
        ShaderStage::Compute => emit_spirv(program),
        ShaderStage::Vertex | ShaderStage::Fragment => emit_graphics_stage(program, stage),
    }
}

#[derive(Clone, Copy)]
struct BinOperands {
    lhs: ValueId,
    rhs: ValueId,
}

struct GfxCtx {
    module: ModuleBuilder,
    f32_ty: Id,
    u32_ty: Id,
    v4_ty: Id,
    out_var: Id,
    ids: Vec<Id>,
}

fn emit_graphics_stage(program: &IrProgram, stage: ShaderStage) -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let (void_ty, fn_ty, f32_ty, u32_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (v4_ty, ptr_out_v4, out_var, main_fn) =
        (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let entry_lbl = m.fresh_id();
    let out_sc = StorageClass::Output as u32;

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, out_sc, v4_ty.0]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, out_var.0, out_sc]);

    if stage == ShaderStage::Vertex {
        m.emit_annotation(
            Op::Decorate,
            &[out_var.0, Decoration::BuiltIn as u32, BuiltIn::Position as u32],
        );
        m.entry_point(ExecutionModel::Vertex, main_fn, "main", &[out_var]);
    } else {
        m.emit_annotation(Op::Decorate, &[out_var.0, Decoration::Location as u32, 0]);
        m.entry_point(ExecutionModel::Fragment, main_fn, "main", &[out_var]);
        emit_origin_upper_left(&mut m, main_fn);
    }
    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[entry_lbl.0]);

    let mut ctx = GfxCtx {
        module: m,
        f32_ty,
        u32_ty,
        v4_ty,
        out_var,
        ids: Vec::with_capacity(program.ops.len()),
    };
    for &op in &program.ops {
        emit_gfx_op(&mut ctx, op, stage);
    }
    ctx.module.emit_code(Op::Return, &[]);
    ctx.module.emit_code(Op::FunctionEnd, &[]);
    ctx.module.finish()
}

fn emit_gfx_op(ctx: &mut GfxCtx, op: IrOp, stage: ShaderStage) {
    let id = match op {
        IrOp::ConstF32(bits) => emit_const(ctx, ctx.f32_ty, bits),
        IrOp::ConstU32(bits) => emit_const(ctx, ctx.u32_ty, bits),
        IrOp::FAdd(lhs, rhs) => emit_bin(ctx, ctx.f32_ty, Op::FAdd, BinOperands { lhs, rhs }),
        IrOp::FSub(lhs, rhs) => emit_bin(ctx, ctx.f32_ty, Op::FSub, BinOperands { lhs, rhs }),
        IrOp::FMul(lhs, rhs) => emit_bin(ctx, ctx.f32_ty, Op::FMul, BinOperands { lhs, rhs }),
        IrOp::FDiv(lhs, rhs) => emit_bin(ctx, ctx.f32_ty, Op::FDiv, BinOperands { lhs, rhs }),
        IrOp::BitcastF32(v) => emit_bitcast(ctx, ctx.f32_ty, v),
        IrOp::BitcastU32(v) => emit_bitcast(ctx, ctx.u32_ty, v),
        IrOp::Export { target, vals } => {
            emit_export(ctx, stage, target, vals);
            Id(0)
        }
        other => emit_gfx_int_or_nop(ctx, other),
    };
    ctx.ids.push(id);
}

fn emit_gfx_int_or_nop(ctx: &mut GfxCtx, op: IrOp) -> Id {
    match op {
        IrOp::IAdd(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::IAdd, BinOperands { lhs, rhs }),
        IrOp::ISub(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::ISub, BinOperands { lhs, rhs }),
        IrOp::IMul(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::IMul, BinOperands { lhs, rhs }),
        IrOp::BitAnd(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::BitwiseAnd, BinOperands { lhs, rhs }),
        IrOp::BitOr(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::BitwiseOr, BinOperands { lhs, rhs }),
        IrOp::BitXor(lhs, rhs) => emit_bin(ctx, ctx.u32_ty, Op::BitwiseXor, BinOperands { lhs, rhs }),
        IrOp::FMin(_, _) | IrOp::FMax(_, _) | IrOp::SelectF32(_, _, _) => {
            emit_const(ctx, ctx.f32_ty, 0)
        }
        IrOp::StoreU32(_, _) | IrOp::Return | IrOp::Export { .. } => Id(0),
        _ => emit_const(ctx, ctx.u32_ty, 0),
    }
}

fn emit_const(ctx: &mut GfxCtx, ty: Id, bits: u32) -> Id {
    let r = ctx.module.fresh_id();
    ctx.module.emit_type(Op::Constant, &[ty.0, r.0, bits]);
    r
}

fn emit_bitcast(ctx: &mut GfxCtx, ty: Id, v: ValueId) -> Id {
    let r = ctx.module.fresh_id();
    let s = ctx.ids.get(v.0 as usize).copied().map_or(0, |id| id.0);
    ctx.module.emit_code(Op::Bitcast, &[ty.0, r.0, s]);
    r
}

fn emit_export(ctx: &mut GfxCtx, stage: ShaderStage, target: u8, vals: [ValueId; 4]) {
    let matches_stage = (stage == ShaderStage::Vertex && target == 12)
        || (stage == ShaderStage::Fragment && target == 0);
    if !matches_stage {
        return;
    }
    let val = |v: ValueId| ctx.ids.get(v.0 as usize).copied().map_or(0, |id| id.0);
    let vec_id = ctx.module.fresh_id();
    ctx.module.emit_code(
        Op::CompositeConstruct,
        &[ctx.v4_ty.0, vec_id.0, val(vals[0]), val(vals[1]), val(vals[2]), val(vals[3])],
    );
    ctx.module.emit_code(Op::Store, &[ctx.out_var.0, vec_id.0]);
}

fn emit_bin(ctx: &mut GfxCtx, ty: Id, op: Op, args: BinOperands) -> Id {
    let r = ctx.module.fresh_id();
    let a = ctx.ids.get(args.lhs.0 as usize).copied().map_or(0, |id| id.0);
    let b = ctx.ids.get(args.rhs.0 as usize).copied().map_or(0, |id| id.0);
    ctx.module.emit_code(op, &[ty.0, r.0, a, b]);
    r
}
