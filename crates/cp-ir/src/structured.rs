//! Pure structured control-flow AST (`If`, `Loop`, `Dispatch`) and SPIR-V 1.6 emitter.

use crate::lower_spirv::LowerCtx;
use crate::structured_dispatch::{alloc_state_var, emit_dispatch};
use crate::{IrOp, ValueId};
use cp_spirv::{Id, Op};

/// Next-block transition for a block inside a [`StructuredStmt::Dispatch`] state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchNext {
    /// Unconditional transition to block `id`.
    Jump(u32),
    /// Conditional transition: `cond_nonzero != 0 ? taken : fallthrough`.
    Branch {
        /// Condition `u32` SSA value defined inside this block.
        cond_nonzero: ValueId,
        /// Target block ID when condition is nonzero.
        taken: u32,
        /// Target block ID when condition is zero.
        fallthrough: u32,
    },
    /// Exit the dispatcher loop.
    Exit,
}

/// One basic block inside a [`StructuredStmt::Dispatch`] state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchBlock {
    /// Unique block identifier matched by `OpSwitch`.
    pub id: u32,
    /// Block-local SSA operations.
    pub body: Vec<IrOp>,
    /// State transition executed at the end of this block.
    pub next: DispatchNext,
}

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
    /// Structured `if (cond_nonzero != 0)` with an SSA `OpPhi` merge of two `u32` values (`IR-06`).
    IfPhi {
        /// Condition `u32` SSA value (nonzero = true).
        cond_nonzero: ValueId,
        /// Statements executed when `cond_nonzero != 0`.
        then_body: Vec<Self>,
        /// `u32` SSA value yielded by the `then` branch.
        then_val: ValueId,
        /// Statements executed when `cond_nonzero == 0`.
        else_body: Vec<Self>,
        /// `u32` SSA value yielded by the `else` branch.
        else_val: ValueId,
    },
    /// Structured pre-tested loop `while (cond_nonzero != 0) { body }`.
    Loop {
        /// Condition `u32` SSA value evaluated at the loop header.
        cond_nonzero: ValueId,
        /// Loop body statements.
        body: Vec<Self>,
    },
    /// Single-loop `OpSwitch` block dispatcher for irreducible CFGs.
    Dispatch {
        /// Initial block ID.
        entry: u32,
        /// Dispatched basic blocks.
        blocks: Vec<DispatchBlock>,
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
    let state_var = stmts_have_dispatch(&program.stmts).then(|| alloc_state_var(&mut ctx));
    emit_stmts(&mut ctx, &program.stmts, state_var);
    ctx.module.emit_code(Op::Return, &[]);
    ctx.module.emit_code(Op::FunctionEnd, &[]);
    ctx.module.finish()
}

fn stmts_have_dispatch(stmts: &[StructuredStmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        StructuredStmt::Dispatch { .. } => true,
        StructuredStmt::If {
            then_body,
            else_body,
            ..
        }
        | StructuredStmt::IfPhi {
            then_body,
            else_body,
            ..
        } => stmts_have_dispatch(then_body) || stmts_have_dispatch(else_body),
        StructuredStmt::Loop { body, .. } => stmts_have_dispatch(body),
        StructuredStmt::Op(_) => false,
    })
}

fn stmts_need_io(stmts: &[StructuredStmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        StructuredStmt::Op(op) => is_io_op(*op),
        StructuredStmt::If {
            then_body,
            else_body,
            ..
        }
        | StructuredStmt::IfPhi {
            then_body,
            else_body,
            ..
        } => stmts_need_io(then_body) || stmts_need_io(else_body),
        StructuredStmt::Loop { body, .. } => stmts_need_io(body),
        StructuredStmt::Dispatch { blocks, .. } => {
            blocks.iter().any(|b| b.body.iter().copied().any(is_io_op))
        }
    })
}

const fn is_io_op(op: IrOp) -> bool {
    matches!(op, IrOp::LaneId | IrOp::LoadU32(_) | IrOp::StoreU32(_, _))
}

struct IfBodies<'a> {
    then_body: &'a [StructuredStmt],
    else_body: &'a [StructuredStmt],
    phi: Option<(ValueId, ValueId)>,
}

fn emit_stmts(ctx: &mut LowerCtx, stmts: &[StructuredStmt], state_var: Option<Id>) {
    for stmt in stmts {
        match stmt {
            StructuredStmt::Op(op) => ctx.emit_op(*op),
            StructuredStmt::If {
                cond_nonzero,
                then_body,
                else_body,
            } => emit_if(
                ctx,
                *cond_nonzero,
                &IfBodies {
                    then_body,
                    else_body,
                    phi: None,
                },
                state_var,
            ),
            StructuredStmt::IfPhi {
                cond_nonzero,
                then_body,
                then_val,
                else_body,
                else_val,
            } => emit_if(
                ctx,
                *cond_nonzero,
                &IfBodies {
                    then_body,
                    else_body,
                    phi: Some((*then_val, *else_val)),
                },
                state_var,
            ),
            StructuredStmt::Loop { cond_nonzero, body } => {
                emit_loop(ctx, *cond_nonzero, body, state_var);
            }
            StructuredStmt::Dispatch { entry, blocks } => {
                if let Some(var) = state_var {
                    emit_dispatch(ctx, var, *entry, blocks);
                }
            }
        }
    }
}

fn emit_if(
    ctx: &mut LowerCtx,
    cond_nonzero: ValueId,
    bodies: &IfBodies<'_>,
    state_var: Option<Id>,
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
    emit_stmts(ctx, bodies.then_body, state_var);
    ctx.module.emit_code(Op::Branch, &[merge_lbl.0]);

    ctx.module.emit_code(Op::Label, &[else_lbl.0]);
    emit_stmts(ctx, bodies.else_body, state_var);
    ctx.module.emit_code(Op::Branch, &[merge_lbl.0]);

    ctx.module.emit_code(Op::Label, &[merge_lbl.0]);
    if let Some((t_val, e_val)) = bodies.phi {
        let res = ctx.module.fresh_id();
        let (tv, ev) = (ctx.val(t_val), ctx.val(e_val));
        ctx.module.emit_code(
            Op::Phi,
            &[ctx.u32_ty.0, res.0, tv, then_lbl.0, ev, else_lbl.0],
        );
        ctx.ids.push(res);
    }
}

fn emit_loop(
    ctx: &mut LowerCtx,
    cond_nonzero: ValueId,
    body: &[StructuredStmt],
    state_var: Option<Id>,
) {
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
    emit_stmts(ctx, body, state_var);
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
