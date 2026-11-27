//! SPIR-V 1.6 structured `OpLoopMerge` + `OpSwitch` block-dispatcher lowering.

use crate::lower_spirv::LowerCtx;
use crate::structured::{DispatchBlock, DispatchNext};
use cp_spirv::{Id, Op};

const SC_FUNCTION: u32 = 7;

pub(crate) fn alloc_state_var(ctx: &mut LowerCtx) -> Id {
    let ptr_ty = ctx.module.fresh_id();
    let var = ctx.module.fresh_id();
    ctx.module
        .emit_type(Op::TypePointer, &[ptr_ty.0, SC_FUNCTION, ctx.u32_ty.0]);
    ctx.module
        .emit_code(Op::Variable, &[ptr_ty.0, var.0, SC_FUNCTION]);
    var
}

pub(crate) fn emit_dispatch(
    ctx: &mut LowerCtx,
    state_var: Id,
    entry: u32,
    blocks: &[DispatchBlock],
) {
    let entry_const = emit_u32_const(ctx, entry);
    let (loop_hdr, switch_blk, default_lbl) = (
        ctx.module.fresh_id(),
        ctx.module.fresh_id(),
        ctx.module.fresh_id(),
    );
    let (switch_merge, loop_cont, loop_merge) = (
        ctx.module.fresh_id(),
        ctx.module.fresh_id(),
        ctx.module.fresh_id(),
    );
    let case_lbls: Vec<Id> = blocks.iter().map(|_| ctx.module.fresh_id()).collect();

    ctx.module.emit_code(Op::Store, &[state_var.0, entry_const.0]);
    ctx.module.emit_code(Op::Branch, &[loop_hdr.0]);

    ctx.module.emit_code(Op::Label, &[loop_hdr.0]);
    ctx.module
        .emit_code(Op::LoopMerge, &[loop_merge.0, loop_cont.0, 0]);
    ctx.module.emit_code(Op::Branch, &[switch_blk.0]);

    emit_switch_header(
        ctx,
        state_var,
        (switch_blk, switch_merge, default_lbl),
        (blocks, &case_lbls),
    );
    for (block, &lbl) in blocks.iter().zip(&case_lbls) {
        emit_case_block(ctx, state_var, block, (lbl, switch_merge, loop_merge));
    }

    ctx.module.emit_code(Op::Label, &[default_lbl.0]);
    ctx.module.emit_code(Op::Branch, &[loop_merge.0]);
    ctx.module.emit_code(Op::Label, &[switch_merge.0]);
    ctx.module.emit_code(Op::Branch, &[loop_cont.0]);
    ctx.module.emit_code(Op::Label, &[loop_cont.0]);
    ctx.module.emit_code(Op::Branch, &[loop_hdr.0]);
    ctx.module.emit_code(Op::Label, &[loop_merge.0]);
}

fn emit_switch_header(
    ctx: &mut LowerCtx,
    state_var: Id,
    lbls: (Id, Id, Id),
    cases: (&[DispatchBlock], &[Id]),
) {
    let (switch_blk, switch_merge, default_lbl) = lbls;
    let (blocks, case_lbls) = cases;
    let cur = ctx.module.fresh_id();
    ctx.module.emit_code(Op::Label, &[switch_blk.0]);
    ctx.module
        .emit_code(Op::Load, &[ctx.u32_ty.0, cur.0, state_var.0]);
    ctx.module
        .emit_code(Op::SelectionMerge, &[switch_merge.0, 0]);
    let mut ops = Vec::with_capacity(2 + blocks.len() * 2);
    ops.push(cur.0);
    ops.push(default_lbl.0);
    for (block, &lbl) in blocks.iter().zip(case_lbls) {
        ops.push(block.id);
        ops.push(lbl.0);
    }
    ctx.module.emit_code(Op::Switch, &ops);
}

fn emit_case_block(
    ctx: &mut LowerCtx,
    state_var: Id,
    block: &DispatchBlock,
    lbls: (Id, Id, Id),
) {
    let (lbl, switch_merge, loop_merge) = lbls;
    ctx.ids.clear();
    ctx.module.emit_code(Op::Label, &[lbl.0]);
    for &op in &block.body {
        ctx.emit_op(op);
    }
    match block.next {
        DispatchNext::Jump(next_id) => {
            let c = emit_u32_const(ctx, next_id);
            ctx.module.emit_code(Op::Store, &[state_var.0, c.0]);
            ctx.module.emit_code(Op::Branch, &[switch_merge.0]);
        }
        DispatchNext::Branch {
            cond_nonzero,
            taken,
            fallthrough,
        } => {
            let cond_bool = ctx.module.fresh_id();
            let cond_val = ctx.val(cond_nonzero);
            ctx.module.emit_code(
                Op::INotEqual,
                &[ctx.bool_ty.0, cond_bool.0, cond_val, ctx.const_u32_zero.0],
            );
            let t_const = emit_u32_const(ctx, taken);
            let f_const = emit_u32_const(ctx, fallthrough);
            let next = ctx.module.fresh_id();
            ctx.module.emit_code(
                Op::Select,
                &[ctx.u32_ty.0, next.0, cond_bool.0, t_const.0, f_const.0],
            );
            ctx.module.emit_code(Op::Store, &[state_var.0, next.0]);
            ctx.module.emit_code(Op::Branch, &[switch_merge.0]);
        }
        DispatchNext::Exit => {
            ctx.module.emit_code(Op::Branch, &[loop_merge.0]);
        }
    }
}

fn emit_u32_const(ctx: &mut LowerCtx, val: u32) -> Id {
    let id = ctx.module.fresh_id();
    ctx.module.emit_type(Op::Constant, &[ctx.u32_ty.0, id.0, val]);
    id
}
