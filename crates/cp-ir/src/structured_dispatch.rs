//! SPIR-V 1.6 structured `OpLoopMerge` + `OpSwitch` block-dispatcher lowering.

use crate::lower_spirv::LowerCtx;
use crate::structured::{DispatchBlock, DispatchNext};
use cp_spirv::{Id, Op, StorageClass};

struct SwitchLabels {
    switch_blk: Id,
    switch_merge: Id,
    default_lbl: Id,
}

struct CaseLabels {
    case_lbl: Id,
    switch_merge: Id,
    loop_merge: Id,
}

struct SwitchCases<'a> {
    blocks: &'a [DispatchBlock],
    case_lbls: &'a [Id],
}

pub(crate) fn alloc_state_var(ctx: &mut LowerCtx) -> Id {
    let ptr_ty = ctx.module.fresh_id();
    let var = ctx.module.fresh_id();
    let fn_sc = StorageClass::Function as u32;
    ctx.module
        .emit_type(Op::TypePointer, &[ptr_ty.0, fn_sc, ctx.u32_ty.0]);
    ctx.module.emit_code(Op::Variable, &[ptr_ty.0, var.0, fn_sc]);
    var
}

pub(crate) fn emit_dispatch(
    ctx: &mut LowerCtx,
    state_var: Id,
    entry: u32,
    blocks: &[DispatchBlock],
) {
    let entry_const = emit_u32_const(ctx, entry);
    let lbls = alloc_dispatch_labels(ctx);
    let case_lbls: Vec<Id> = blocks.iter().map(|_| ctx.module.fresh_id()).collect();

    ctx.module.emit_code(Op::Store, &[state_var.0, entry_const.0]);
    ctx.module.emit_code(Op::Branch, &[lbls.loop_hdr.0]);
    ctx.module.emit_code(Op::Label, &[lbls.loop_hdr.0]);
    ctx.module
        .emit_code(Op::LoopMerge, &[lbls.loop_merge.0, lbls.loop_cont.0, 0]);
    ctx.module.emit_code(Op::Branch, &[lbls.switch_blk.0]);

    emit_switch_header(
        ctx,
        state_var,
        &SwitchLabels {
            switch_blk: lbls.switch_blk,
            switch_merge: lbls.switch_merge,
            default_lbl: lbls.default_lbl,
        },
        &SwitchCases {
            blocks,
            case_lbls: &case_lbls,
        },
    );
    for (block, &case_lbl) in blocks.iter().zip(&case_lbls) {
        emit_case_block(
            ctx,
            state_var,
            block,
            &CaseLabels {
                case_lbl,
                switch_merge: lbls.switch_merge,
                loop_merge: lbls.loop_merge,
            },
        );
    }
    emit_dispatch_epilogue(ctx, &lbls);
}

struct LoopLabels {
    loop_hdr: Id,
    switch_blk: Id,
    default_lbl: Id,
    switch_merge: Id,
    loop_cont: Id,
    loop_merge: Id,
}

fn alloc_dispatch_labels(ctx: &mut LowerCtx) -> LoopLabels {
    LoopLabels {
        loop_hdr: ctx.module.fresh_id(),
        switch_blk: ctx.module.fresh_id(),
        default_lbl: ctx.module.fresh_id(),
        switch_merge: ctx.module.fresh_id(),
        loop_cont: ctx.module.fresh_id(),
        loop_merge: ctx.module.fresh_id(),
    }
}

fn emit_dispatch_epilogue(ctx: &mut LowerCtx, lbls: &LoopLabels) {
    ctx.module.emit_code(Op::Label, &[lbls.default_lbl.0]);
    ctx.module.emit_code(Op::Branch, &[lbls.loop_merge.0]);
    ctx.module.emit_code(Op::Label, &[lbls.switch_merge.0]);
    ctx.module.emit_code(Op::Branch, &[lbls.loop_cont.0]);
    ctx.module.emit_code(Op::Label, &[lbls.loop_cont.0]);
    ctx.module.emit_code(Op::Branch, &[lbls.loop_hdr.0]);
    ctx.module.emit_code(Op::Label, &[lbls.loop_merge.0]);
}

fn emit_switch_header(
    ctx: &mut LowerCtx,
    state_var: Id,
    lbls: &SwitchLabels,
    cases: &SwitchCases<'_>,
) {
    let cur = ctx.module.fresh_id();
    ctx.module.emit_code(Op::Label, &[lbls.switch_blk.0]);
    ctx.module
        .emit_code(Op::Load, &[ctx.u32_ty.0, cur.0, state_var.0]);
    ctx.module
        .emit_code(Op::SelectionMerge, &[lbls.switch_merge.0, 0]);
    let mut ops = Vec::with_capacity(2 + cases.blocks.len() * 2);
    ops.push(cur.0);
    ops.push(lbls.default_lbl.0);
    for (block, &lbl) in cases.blocks.iter().zip(cases.case_lbls) {
        ops.push(block.id);
        ops.push(lbl.0);
    }
    ctx.module.emit_code(Op::Switch, &ops);
}

fn emit_case_block(
    ctx: &mut LowerCtx,
    state_var: Id,
    block: &DispatchBlock,
    lbls: &CaseLabels,
) {
    ctx.ids.clear();
    ctx.module.emit_code(Op::Label, &[lbls.case_lbl.0]);
    for &op in &block.body {
        ctx.emit_op(op);
    }
    match block.next {
        DispatchNext::Jump(next_id) => {
            let c = emit_u32_const(ctx, next_id);
            ctx.module.emit_code(Op::Store, &[state_var.0, c.0]);
            ctx.module.emit_code(Op::Branch, &[lbls.switch_merge.0]);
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
            ctx.module.emit_code(Op::Branch, &[lbls.switch_merge.0]);
        }
        DispatchNext::Exit => {
            ctx.module.emit_code(Op::Branch, &[lbls.loop_merge.0]);
        }
    }
}

fn emit_u32_const(ctx: &mut LowerCtx, val: u32) -> Id {
    let id = ctx.module.fresh_id();
    ctx.module.emit_type(Op::Constant, &[ctx.u32_ty.0, id.0, val]);
    id
}
