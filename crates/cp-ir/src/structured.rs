//! Pure structured control-flow AST (`If`, `Loop`) and SPIR-V 1.6 emitter.

use crate::lower_spirv::LowerCtx;
use crate::{IrOp, ValueId};
use cp_spirv::Op;

/// Structured control-flow statement lowered to `OpSelectionMerge` / `OpLoopMerge`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StructuredStmt {
    /// Pure SSA instruction.
    Op(IrOp),
    /// Structured `if (cond_nonzero != 0) { then_body } else { else_body }`.
    If {
        /// Condition `u32` SSA value (nonzero = true).
        cond_nonzero: ValueId,
        /// Statements executed when `cond_nonzero != 0`.
        then_body: Vec<Self>,
        /// Statements executed when `cond_nonzero == 0`.
        else_body: Vec<Self>,
    },
    /// Structured pre-tested loop `while (cond_nonzero != 0) { body }`.
    Loop {
        /// Condition `u32` SSA value evaluated at the loop header.
        cond_nonzero: ValueId,
        /// Loop body statements.
        body: Vec<Self>,
    },
}

/// Structured compute shader AST ready for SPIR-V 1.6 emission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuredProgram {
    /// Top-level statements in execution order.
    pub stmts: Vec<StructuredStmt>,
    /// Compute workgroup dimensions `[x, y, z]`.
    pub local_size: [u32; 3],
}

/// Compiles a [`StructuredProgram`] into structured SPIR-V 1.6 words.
#[must_use]
pub fn emit_structured_spirv(program: &StructuredProgram) -> Vec<u32> {
    let needs_io = stmts_need_io(&program.stmts);
    let mut ctx = LowerCtx::new_with_io(program.local_size, needs_io);
    emit_stmts(&mut ctx, &program.stmts);
    ctx.module.emit_code(Op::Return, &[]);
    ctx.module.emit_code(Op::FunctionEnd, &[]);
    ctx.module.finish()
}

fn stmts_need_io(stmts: &[StructuredStmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        StructuredStmt::Op(op) => {
            matches!(op, IrOp::LaneId | IrOp::LoadU32(_) | IrOp::StoreU32(_, _))
        }
        StructuredStmt::If {
            then_body,
            else_body,
            ..
        } => stmts_need_io(then_body) || stmts_need_io(else_body),
        StructuredStmt::Loop { body, .. } => stmts_need_io(body),
    })
}

fn emit_stmts(ctx: &mut LowerCtx, stmts: &[StructuredStmt]) {
    for stmt in stmts {
        match stmt {
            StructuredStmt::Op(op) => ctx.emit_op(*op),
            StructuredStmt::If {
                cond_nonzero,
                then_body,
                else_body,
            } => emit_if(ctx, *cond_nonzero, then_body, else_body),
            StructuredStmt::Loop { cond_nonzero, body } => emit_loop(ctx, *cond_nonzero, body),
        }
    }
}

fn emit_if(
    ctx: &mut LowerCtx,
    cond_nonzero: ValueId,
    then_body: &[StructuredStmt],
    else_body: &[StructuredStmt],
) {
    let cond_bool = emit_nonzero_bool(ctx, cond_nonzero);
    let then_lbl = ctx.module.fresh_id();
    let else_lbl = ctx.module.fresh_id();
    let merge_lbl = ctx.module.fresh_id();

    ctx.module
        .emit_code(Op::SelectionMerge, &[merge_lbl.0, 0]);
    ctx.module
        .emit_code(Op::BranchConditional, &[cond_bool, then_lbl.0, else_lbl.0]);

    ctx.module.emit_code(Op::Label, &[then_lbl.0]);
    emit_stmts(ctx, then_body);
    ctx.module.emit_code(Op::Branch, &[merge_lbl.0]);

    ctx.module.emit_code(Op::Label, &[else_lbl.0]);
    emit_stmts(ctx, else_body);
    ctx.module.emit_code(Op::Branch, &[merge_lbl.0]);

    ctx.module.emit_code(Op::Label, &[merge_lbl.0]);
}

fn emit_loop(ctx: &mut LowerCtx, cond_nonzero: ValueId, body: &[StructuredStmt]) {
    let header_lbl = ctx.module.fresh_id();
    let body_lbl = ctx.module.fresh_id();
    let cont_lbl = ctx.module.fresh_id();
    let merge_lbl = ctx.module.fresh_id();

    ctx.module.emit_code(Op::Branch, &[header_lbl.0]);
    ctx.module.emit_code(Op::Label, &[header_lbl.0]);
    let cond_bool = emit_nonzero_bool(ctx, cond_nonzero);
    ctx.module
        .emit_code(Op::LoopMerge, &[merge_lbl.0, cont_lbl.0, 0]);
    ctx.module
        .emit_code(Op::BranchConditional, &[cond_bool, body_lbl.0, merge_lbl.0]);

    ctx.module.emit_code(Op::Label, &[body_lbl.0]);
    emit_stmts(ctx, body);
    ctx.module.emit_code(Op::Branch, &[cont_lbl.0]);

    ctx.module.emit_code(Op::Label, &[cont_lbl.0]);
    ctx.module.emit_code(Op::Branch, &[header_lbl.0]);

    ctx.module.emit_code(Op::Label, &[merge_lbl.0]);
}

fn emit_nonzero_bool(ctx: &mut LowerCtx, cond_nonzero: ValueId) -> u32 {
    let res = ctx.module.fresh_id();
    let val = ctx.val(cond_nonzero);
    ctx.module
        .emit_code(Op::INotEqual, &[ctx.bool_ty.0, res.0, val, ctx.const_u32_zero.0]);
    res.0
}
