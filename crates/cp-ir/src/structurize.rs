//! Pure CFG -> [`StructuredProgram`] structurizer.

use crate::cfg::{BasicBlock, BlockId, ControlFlowGraph, Terminator};
use crate::lift::{LiftState, lift_one};
use crate::structured::{StructuredProgram, StructuredStmt};
use crate::{IrError, IrOp, ValueId};
use cp_gfx10::{Encoding, Instruction};

/// Structurizes a GFX10 [`ControlFlowGraph`] into a [`StructuredProgram`]
/// suitable for direct SPIR-V 1.6 emission.
///
/// # Errors
/// Returns [`IrError`] if any non-control-flow instruction cannot be lifted.
pub fn structurize_cfg(
    cfg: &ControlFlowGraph,
    local_size: [u32; 3],
) -> Result<StructuredProgram, IrError> {
    let mut ctx = Structurizer {
        cfg,
        state: LiftState::default(),
    };
    let mut stmts = Vec::new();
    if !cfg.blocks.is_empty() {
        ctx.emit_region(BlockId(0), None, &mut stmts)?;
    }
    Ok(StructuredProgram { stmts, local_size })
}

#[derive(Clone, Copy)]
struct BranchSite {
    block: BlockId,
    taken: BlockId,
    fallthrough: BlockId,
    stop: Option<BlockId>,
}

struct Structurizer<'a> {
    cfg: &'a ControlFlowGraph,
    state: LiftState,
}

impl Structurizer<'_> {
    fn emit_region(
        &mut self,
        start: BlockId,
        stop: Option<BlockId>,
        out: &mut Vec<StructuredStmt>,
    ) -> Result<(), IrError> {
        let mut cur = Some(start);
        while let Some(id) = cur {
            if Some(id) == stop {
                break;
            }
            let Some(block) = self.cfg.blocks.get(id.0) else {
                break;
            };
            self.lift_block_body(block, out)?;
            cur = match block.terminator {
                Terminator::Fallthrough(next) | Terminator::Jump(next) => Some(next),
                Terminator::Return => None,
                Terminator::Branch {
                    taken, fallthrough, ..
                } => self.emit_branch(
                    BranchSite {
                        block: id,
                        taken,
                        fallthrough,
                        stop,
                    },
                    out,
                )?,
            };
        }
        Ok(())
    }

    fn emit_branch(
        &mut self,
        site: BranchSite,
        out: &mut Vec<StructuredStmt>,
    ) -> Result<Option<BlockId>, IrError> {
        let cond = self.push_stmt(out, IrOp::ConstU32(1));
        if site.taken <= site.block {
            out.push(StructuredStmt::Loop {
                cond_nonzero: cond,
                body: Vec::new(),
            });
            return Ok(Some(site.fallthrough));
        }
        let merge = find_merge(self.cfg, site.taken, site.fallthrough).or(site.stop);
        let mut then_body = Vec::new();
        let mut else_body = Vec::new();
        self.emit_region(site.fallthrough, merge, &mut then_body)?;
        self.emit_region(site.taken, merge, &mut else_body)?;
        out.push(StructuredStmt::If {
            cond_nonzero: cond,
            then_body,
            else_body,
        });
        Ok(merge)
    }

    fn lift_block_body(
        &mut self,
        block: &BasicBlock,
        out: &mut Vec<StructuredStmt>,
    ) -> Result<(), IrError> {
        for inst in &block.instructions {
            if is_branch_or_end(inst) {
                continue;
            }
            let before = self.state.ops.len();
            lift_one(&mut self.state, inst)?;
            for &op in &self.state.ops[before..] {
                out.push(StructuredStmt::Op(op));
            }
        }
        Ok(())
    }

    fn push_stmt(&mut self, out: &mut Vec<StructuredStmt>, op: IrOp) -> ValueId {
        let id = self.state.push(op);
        out.push(StructuredStmt::Op(op));
        id
    }
}

fn find_merge(cfg: &ControlFlowGraph, a: BlockId, b: BlockId) -> Option<BlockId> {
    let next_a = single_successor(cfg.blocks.get(a.0)?);
    let next_b = single_successor(cfg.blocks.get(b.0)?);
    if next_a.is_some() && next_a == next_b {
        return next_a;
    }
    if next_b == Some(a) {
        return Some(a);
    }
    if next_a == Some(b) {
        return Some(b);
    }
    None
}

const fn single_successor(block: &BasicBlock) -> Option<BlockId> {
    match block.terminator {
        Terminator::Fallthrough(next) | Terminator::Jump(next) => Some(next),
        Terminator::Branch { .. } | Terminator::Return => None,
    }
}

const fn is_branch_or_end(inst: &Instruction) -> bool {
    matches!(inst.encoding, Encoding::Sopp)
        && matches!(
            inst.opcode,
            0x01 | 0x02 | 0x04..=0x09 | 0x17..=0x1B | 0x1E | 0x1F
        )
}
