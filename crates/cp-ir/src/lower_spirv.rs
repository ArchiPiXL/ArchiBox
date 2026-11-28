//! Pure `cp-ir` -> SPIR-V 1.6 lowering pass (with `GlobalInvocationId` & SSBO).

use crate::lower_ext::{emit_fround_even, emit_pack_half2x16, emit_perm_lane16, emit_sad_u8};
use crate::lower_io::{BindingIds, declare_io};
use crate::{IrOp, IrProgram, ValueId};
use cp_spirv::{Capability, ExecutionModel, Id, ModuleBuilder, Op, emit_ext_inst_import};

pub(crate) struct LowerCtx {
    pub(crate) module: ModuleBuilder,
    pub(crate) glsl_ext: Id,
    pub(crate) bool_ty: Id,
    pub(crate) f32_ty: Id,
    pub(crate) v2f32_ty: Id,
    pub(crate) u32_ty: Id,
    pub(crate) const_u32_zero: Id,
    bindings: Option<BindingIds>,
    pub(crate) ids: Vec<Id>,
}

impl LowerCtx {
    pub(crate) fn new_with_io(local_size: [u32; 3], needs_io: bool) -> Self {
        Self::new_with_caps(local_size, needs_io, false, false)
    }

    pub(crate) fn new_with_caps(
        local_size: [u32; 3],
        needs_io: bool,
        needs_shuffle: bool,
        needs_lds: bool,
    ) -> Self {
        let mut module = ModuleBuilder::new();
        module.capability(Capability::Shader);
        if needs_shuffle {
            module.capability(Capability::GroupNonUniform);
            module.capability(Capability::GroupNonUniformShuffle);
        }
        let glsl_ext = emit_ext_inst_import(&mut module, "GLSL.std.450");
        module.memory_model_glsl450();

        let (void_ty, fn_ty, bool_ty) = (module.fresh_id(), module.fresh_id(), module.fresh_id());
        let (f32_ty, v2f32_ty, u32_ty) = (module.fresh_id(), module.fresh_id(), module.fresh_id());
        let (const_u32_zero, main_fn, entry_lbl) =
            (module.fresh_id(), module.fresh_id(), module.fresh_id());

        module.emit_type(Op::TypeVoid, &[void_ty.0]);
        module.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
        module.emit_type(Op::TypeBool, &[bool_ty.0]);
        module.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
        module.emit_type(Op::TypeVector, &[v2f32_ty.0, f32_ty.0, 2]);
        module.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
        module.emit_type(Op::Constant, &[u32_ty.0, const_u32_zero.0, 0]);

        let bindings = needs_io.then(|| declare_io(&mut module, u32_ty, const_u32_zero, needs_lds));
        let mut interface: Vec<Id> = bindings.as_ref().map_or_else(Vec::new, |b| {
            vec![b.global_id_var, b.workgroup_id_var, b.local_id_var, b.ssbo_var]
        });
        if let Some(lds) = bindings.as_ref().and_then(|b| b.lds_var) {
            interface.push(lds);
        }

        module.entry_point(ExecutionModel::GlCompute, main_fn, "main", &interface);
        module.local_size(main_fn, local_size);
        module.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
        module.emit_code(Op::Label, &[entry_lbl.0]);

        Self {
            module,
            glsl_ext,
            bool_ty,
            f32_ty,
            v2f32_ty,
            u32_ty,
            const_u32_zero,
            bindings,
            ids: Vec::new(),
        }
    }

    pub(crate) fn val(&self, id: ValueId) -> u32 {
        self.ids.get(id.0 as usize).copied().map_or(0, |s| s.0)
    }

    pub(crate) fn emit_nop_slot(&mut self) {
        self.ids.push(Id(0));
    }

    pub(crate) fn emit_binop(&mut self, ty: Id, op: Op, lhs: ValueId, rhs: ValueId) -> Id {
        let res = self.module.fresh_id();
        let (a, b) = (self.val(lhs), self.val(rhs));
        self.module.emit_code(op, &[ty.0, res.0, a, b]);
        res
    }

    pub(crate) fn emit_const(&mut self, ty: Id, bits: u32) -> Id {
        let res = self.module.fresh_id();
        self.module.emit_type(Op::Constant, &[ty.0, res.0, bits]);
        res
    }

    pub(crate) fn emit_bitcast(&mut self, ty: Id, src: ValueId) -> Id {
        let res = self.module.fresh_id();
        let val = self.val(src);
        self.module.emit_code(Op::Bitcast, &[ty.0, res.0, val]);
        res
    }

    fn emit_builtin_x(&mut self, which: u8) -> Id {
        let Some(b) = &self.bindings else {
            return Id(0);
        };
        let vec_val = self.module.fresh_id();
        let lane_x = self.module.fresh_id();
        let var = match which {
            1 => b.workgroup_id_var.0,
            2 => b.local_id_var.0,
            _ => b.global_id_var.0,
        };
        let v3_ty = b.v3u32_ty.0;
        self.module.emit_code(Op::Load, &[v3_ty, vec_val.0, var]);
        self.module
            .emit_code(Op::CompositeExtract, &[self.u32_ty.0, lane_x.0, vec_val.0, 0]);
        lane_x
    }

    fn emit_ssbo_ptr(&mut self, idx: ValueId) -> Option<Id> {
        let b = self.bindings.as_ref()?;
        let ptr = self.module.fresh_id();
        let (ptr_ty, var, zero) = (b.ptr_ssbo_u32.0, b.ssbo_var.0, b.const_zero.0);
        let idx_id = self.val(idx);
        self.module
            .emit_code(Op::AccessChain, &[ptr_ty, ptr.0, var, zero, idx_id]);
        Some(ptr)
    }

    pub(crate) fn emit_lds_ptr(&mut self, idx: ValueId) -> Option<Id> {
        let b = self.bindings.as_ref()?;
        let ptr_ty = b.ptr_wg_u32?.0;
        let var = b.lds_var?.0;
        let ptr = self.module.fresh_id();
        let idx_id = self.val(idx);
        self.module
            .emit_code(Op::AccessChain, &[ptr_ty, ptr.0, var, idx_id]);
        Some(ptr)
    }

    pub(crate) fn emit_op(&mut self, ir_op: IrOp) {
        let id = match ir_op {
            IrOp::ConstF32(bits) => self.emit_const(self.f32_ty, bits),
            IrOp::ConstU32(val) => self.emit_const(self.u32_ty, val),
            IrOp::LaneId => self.emit_builtin_x(0),
            IrOp::WorkgroupIdX => self.emit_builtin_x(1),
            IrOp::LocalIdX => self.emit_builtin_x(2),
            IrOp::LoadU32(idx) => emit_load_u32(self, idx),
            IrOp::StoreU32(idx, val) => emit_store_u32(self, idx, val),
            IrOp::BitcastF32(v) => self.emit_bitcast(self.f32_ty, v),
            IrOp::BitcastU32(v) => self.emit_bitcast(self.u32_ty, v),
            IrOp::Return => {
                self.module.emit_code(Op::Return, &[]);
                Id(0)
            }
            IrOp::Export { .. } => Id(0),
            other => emit_float_or_int(self, other),
        };
        self.ids.push(id);
    }
}

fn emit_float_or_int(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::FAdd(a, b) => ctx.emit_binop(ctx.f32_ty, Op::FAdd, a, b),
        IrOp::FSub(a, b) => ctx.emit_binop(ctx.f32_ty, Op::FSub, a, b),
        IrOp::FMul(a, b) => ctx.emit_binop(ctx.f32_ty, Op::FMul, a, b),
        IrOp::FDiv(a, b) => ctx.emit_binop(ctx.f32_ty, Op::FDiv, a, b),
        IrOp::FMin(a, b) => emit_fminmax(ctx, a, b, true),
        IrOp::FMax(a, b) => emit_fminmax(ctx, a, b, false),
        IrOp::FLe(a, b) => ctx.emit_binop(ctx.bool_ty, Op::FOrdLessThanEqual, a, b),
        IrOp::SelectF32(c, t, f) => emit_select_f32(ctx, c, t, f),
        other => emit_int_or_ext(ctx, other),
    }
}

fn emit_int_or_ext(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::IAdd(a, b) => ctx.emit_binop(ctx.u32_ty, Op::IAdd, a, b),
        IrOp::ISub(a, b) => ctx.emit_binop(ctx.u32_ty, Op::ISub, a, b),
        IrOp::IMul(a, b) => ctx.emit_binop(ctx.u32_ty, Op::IMul, a, b),
        IrOp::Shl(a, b) => ctx.emit_binop(ctx.u32_ty, Op::ShiftLeftLogical, a, b),
        IrOp::ShrU(a, b) => ctx.emit_binop(ctx.u32_ty, Op::ShiftRightLogical, a, b),
        IrOp::ShrS(a, b) => ctx.emit_binop(ctx.u32_ty, Op::ShiftRightArithmetic, a, b),
        IrOp::BitAnd(a, b) => ctx.emit_binop(ctx.u32_ty, Op::BitwiseAnd, a, b),
        IrOp::BitOr(a, b) => ctx.emit_binop(ctx.u32_ty, Op::BitwiseOr, a, b),
        IrOp::BitXor(a, b) => ctx.emit_binop(ctx.u32_ty, Op::BitwiseXor, a, b),
        other => emit_ext_op(ctx, other),
    }
}

fn emit_ext_op(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
    match ir_op {
        IrOp::FRoundEven(v) => emit_fround_even(ctx, v),
        IrOp::PackHalf2x16(lo, hi) => emit_pack_half2x16(ctx, lo, hi),
        IrOp::SadU8(a, b, acc) => emit_sad_u8(ctx, a, b, acc),
        IrOp::PermLane16(val, sel) => emit_perm_lane16(ctx, val, sel),
        other => crate::lower_math::emit_math_op(ctx, other),
    }
}

fn emit_fminmax(ctx: &mut LowerCtx, a: ValueId, b: ValueId, is_min: bool) -> Id {
    let (lhs, rhs) = if is_min { (a, b) } else { (b, a) };
    let cmp = ctx.emit_binop(ctx.bool_ty, Op::FOrdLessThan, lhs, rhs);
    let res = ctx.module.fresh_id();
    let (av, bv) = (ctx.val(a), ctx.val(b));
    ctx.module
        .emit_code(Op::Select, &[ctx.f32_ty.0, res.0, cmp.0, av, bv]);
    res
}

fn emit_select_f32(ctx: &mut LowerCtx, cond: ValueId, when_t: ValueId, when_f: ValueId) -> Id {
    let res = ctx.module.fresh_id();
    let (c, t, f) = (ctx.val(cond), ctx.val(when_t), ctx.val(when_f));
    ctx.module
        .emit_code(Op::Select, &[ctx.f32_ty.0, res.0, c, t, f]);
    res
}

fn emit_load_u32(ctx: &mut LowerCtx, idx: ValueId) -> Id {
    let Some(ptr) = ctx.emit_ssbo_ptr(idx) else {
        return Id(0);
    };
    let res = ctx.module.fresh_id();
    ctx.module
        .emit_code(Op::Load, &[ctx.u32_ty.0, res.0, ptr.0]);
    res
}

fn emit_store_u32(ctx: &mut LowerCtx, idx: ValueId, val: ValueId) -> Id {
    if let Some(ptr) = ctx.emit_ssbo_ptr(idx) {
        let val_id = ctx.val(val);
        ctx.module.emit_code(Op::Store, &[ptr.0, val_id]);
    }
    Id(0)
}

/// Compiles a pure [`IrProgram`] into a SPIR-V 1.6 binary word stream.
#[must_use]
pub fn emit_spirv(program: &IrProgram) -> Vec<u32> {
    let needs_lds = program.ops.iter().any(|op| {
        matches!(
            op,
            IrOp::LdsLoad(_) | IrOp::LdsStore(_, _) | IrOp::LdsAtomicAdd(_, _)
        )
    });
    let needs_io = needs_lds
        || program.ops.iter().any(|op| {
            matches!(
                op,
                IrOp::LaneId
                    | IrOp::WorkgroupIdX
                    | IrOp::LocalIdX
                    | IrOp::LoadU32(_)
                    | IrOp::StoreU32(_, _)
            )
        });
    let needs_shuffle = program
        .ops
        .iter()
        .any(|op| matches!(op, IrOp::PermLane16(_, _)));
    let mut ctx = LowerCtx::new_with_caps(program.local_size, needs_io, needs_shuffle, needs_lds);
    for &op in &program.ops {
        if op == IrOp::Return {
            ctx.emit_nop_slot();
        } else {
            ctx.emit_op(op);
        }
    }
    ctx.module.emit_code(Op::Return, &[]);
    ctx.module.emit_code(Op::FunctionEnd, &[]);
    ctx.module.finish()
}
