//! Pure `cp-ir` -> SPIR-V 1.6 lowering pass (with `GlobalInvocationId` & SSBO).

use crate::lower_ext::emit_rdna2_ext;
use crate::lower_io::{BindingIds, declare_io};
use crate::{IrOp, IrProgram, ValueId};
use cp_spirv::{Capability, ExecutionModel, Id, ModuleBuilder, Op};

pub(crate) struct LowerCtx {
    pub(crate) module: ModuleBuilder,
    pub(crate) bool_ty: Id,
    pub(crate) f32_ty: Id,
    pub(crate) u32_ty: Id,
    pub(crate) const_u32_zero: Id,
    bindings: Option<BindingIds>,
    pub(crate) ids: Vec<Id>,
}

impl LowerCtx {
    pub(crate) fn new_with_io(local_size: [u32; 3], needs_io: bool) -> Self {
        let mut module = ModuleBuilder::new();
        module.capability(Capability::Shader);
        module.memory_model_glsl450();

        let void_ty = module.fresh_id();
        let fn_ty = module.fresh_id();
        let bool_ty = module.fresh_id();
        let f32_ty = module.fresh_id();
        let u32_ty = module.fresh_id();
        let const_u32_zero = module.fresh_id();
        let main_fn = module.fresh_id();
        let entry_lbl = module.fresh_id();

        module.emit_type(Op::TypeVoid, &[void_ty.0]);
        module.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
        module.emit_type(Op::TypeBool, &[bool_ty.0]);
        module.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
        module.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
        module.emit_type(Op::Constant, &[u32_ty.0, const_u32_zero.0, 0]);

        let bindings = needs_io.then(|| declare_io(&mut module, u32_ty, const_u32_zero));
        let interface: Vec<Id> = bindings
            .as_ref()
            .map_or_else(Vec::new, |b| vec![b.global_id_var, b.ssbo_var]);

        module.entry_point(ExecutionModel::GlCompute, main_fn, "main", &interface);
        module.local_size(main_fn, local_size);
        module.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
        module.emit_code(Op::Label, &[entry_lbl.0]);

        Self {
            module,
            bool_ty,
            f32_ty,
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

    fn emit_lane_id(&mut self) -> Id {
        let Some(b) = &self.bindings else {
            return Id(0);
        };
        let vec_val = self.module.fresh_id();
        let lane_x = self.module.fresh_id();
        let (v3_ty, gid_var) = (b.v3u32_ty.0, b.global_id_var.0);
        self.module.emit_code(Op::Load, &[v3_ty, vec_val.0, gid_var]);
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

    pub(crate) fn emit_op(&mut self, ir_op: IrOp) {
        let id = match ir_op {
            IrOp::ConstF32(bits) => self.emit_const(self.f32_ty, bits),
            IrOp::ConstU32(val) => self.emit_const(self.u32_ty, val),
            IrOp::LaneId => self.emit_lane_id(),
            IrOp::LoadU32(idx) => emit_load_u32(self, idx),
            IrOp::StoreU32(idx, val) => emit_store_u32(self, idx, val),
            IrOp::BitcastF32(v) => self.emit_bitcast(self.f32_ty, v),
            IrOp::BitcastU32(v) => self.emit_bitcast(self.u32_ty, v),
            IrOp::Return => {
                self.module.emit_code(Op::Return, &[]);
                Id(0)
            }
            other => self.emit_alu(other),
        };
        self.ids.push(id);
    }

    fn emit_alu(&mut self, ir_op: IrOp) -> Id {
        match ir_op {
            IrOp::FAdd(a, b) => self.emit_binop(self.f32_ty, Op::FAdd, a, b),
            IrOp::FSub(a, b) => self.emit_binop(self.f32_ty, Op::FSub, a, b),
            IrOp::FMul(a, b) => self.emit_binop(self.f32_ty, Op::FMul, a, b),
            IrOp::FDiv(a, b) => self.emit_binop(self.f32_ty, Op::FDiv, a, b),
            IrOp::FMin(a, b) => emit_fminmax(self, a, b, true),
            IrOp::FMax(a, b) => emit_fminmax(self, a, b, false),
            IrOp::FLe(a, b) => self.emit_binop(self.bool_ty, Op::FOrdLessThanEqual, a, b),
            IrOp::SelectF32(c, t, f) => emit_select_f32(self, c, t, f),
            other => emit_int_bits(self, other),
        }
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

fn emit_int_bits(ctx: &mut LowerCtx, ir_op: IrOp) -> Id {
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
        other => emit_rdna2_ext(ctx, other),
    }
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
    let needs_io = program
        .ops
        .iter()
        .any(|op| matches!(op, IrOp::LaneId | IrOp::LoadU32(_) | IrOp::StoreU32(_, _)));
    let mut ctx = LowerCtx::new_with_io(program.local_size, needs_io);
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
