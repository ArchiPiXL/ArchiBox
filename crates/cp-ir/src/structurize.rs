//! Pure CFG -> [`StructuredProgram`] structurizer.

use crate::cfg::{BasicBlock, BlockId, ControlFlowGraph, Terminator, is_irreducible};
use crate::lift::{LiftState, lift_one};
use crate::structured::{DispatchBlock, DispatchNext, StructuredProgram, StructuredStmt};
use crate::{IrError, IrOp, ValueId};
use cp_gfx10::{Encoding, Instruction};

/// Structurizes a GFX10 [`ControlFlowGraph`] into a [`StructuredProgram`]
/// suitable for direct SPIR-V 1.6 emission.
///
/// Falls back to a single-loop `OpSwitch` block dispatcher for irreducible CFGs.
///
/// # Errors
/// Returns [`IrError`] if any non-control-flow instruction cannot be lifted.
pub fn structurize_cfg(
    cfg: &ControlFlowGraph,
    local_size: [u32; 3],
) -> Result<StructuredProgram, IrError> {
    if cfg.blocks.is_empty() {
        return Ok(StructuredProgram {
            stmts: Vec::new(),
            local_size,
        });
    }
    if is_irreducible(cfg) {
        let dispatch = build_dispatch(cfg)?;
        return Ok(StructuredProgram {
            stmts: vec![dispatch],
            local_size,
        });
    }
    let mut ctx = Structurizer {
        cfg,
        state: LiftState::default(),
    };
    let mut stmts = Vec::new();
    ctx.emit_region(BlockId(0), None, &mut stmts)?;
    Ok(StructuredProgram { stmts, local_size })
}

fn build_dispatch(cfg: &ControlFlowGraph) -> Result<StructuredStmt, IrError> {
    let mut blocks = Vec::with_capacity(cfg.blocks.len());
    for block in &cfg.blocks {
        let mut state = LiftState::default();
        for inst in &block.instructions {
            if !is_branch_or_end(inst) {
                lift_one(&mut state, inst)?;
            }
        }
        let next = match block.terminator {
            Terminator::Fallthrough(id) | Terminator::Jump(id) => {
                DispatchNext::Jump(u32::try_from(id.0).unwrap_or(0))
            }
            Terminator::Branch {
                taken, fallthrough, ..
            } => {
                let cond = state
                    .scc
                    .or(state.vcc)
                    .unwrap_or_else(|| state.push(IrOp::ConstU32(1)));
                DispatchNext::Branch {
                    cond_nonzero: cond,
                    taken: u32::try_from(taken.0).unwrap_or(0),
                    fallthrough: u32::try_from(fallthrough.0).unwrap_or(0),
                }
            }
            Terminator::Return => DispatchNext::Exit,
        };
        blocks.push(DispatchBlock {
            id: u32::try_from(block.id.0).unwrap_or(0),
            body: state.ops,
            next,
        });
    }
    Ok(StructuredStmt::Dispatch { entry: 0, blocks })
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
            let body_start = out.len();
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
                    body_start,
                    out,
                )?,
            };
        }
        Ok(())
    }

    fn emit_branch(
        &mut self,
        site: BranchSite,
        body_start: usize,
        out: &mut Vec<StructuredStmt>,
    ) -> Result<Option<BlockId>, IrError> {
        let cond = self
            .state
            .scc
            .or(self.state.vcc)
            .unwrap_or_else(|| self.push_stmt(out, IrOp::ConstU32(1)));
        if site.taken <= site.block {
            let loop_body = out.split_off(body_start);
            out.push(StructuredStmt::Loop {
                cond_nonzero: cond,
                body: loop_body,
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
