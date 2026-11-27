//! Pure GFX10 control-flow graph (CFG) basic-block builder.

pub use crate::cfg_dom::is_irreducible;

use cp_gfx10::{Encoding, Instruction};
use std::collections::{BTreeMap, BTreeSet};

const SOPP_ENDPGM_OPS: [u16; 4] = [0x01, 0x1B, 0x1E, 0x1F];
const SOPP_BRANCH: u16 = 0x02;
const SOPK_CALL_B64: u16 = 0x16;
const SOP1_SETPC_B64: u16 = 0x20;

/// Index of a [`BasicBlock`] inside a [`ControlFlowGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub usize);

/// Pure control-flow terminator of a [`BasicBlock`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminator {
    /// Unconditional fallthrough to the next block.
    Fallthrough(BlockId),
    /// Unconditional jump (`s_branch` or resolved far jump).
    Jump(BlockId),
    /// Conditional branch (`s_cbranch_*` / `s_call_b64`).
    Branch {
        /// Branch opcode.
        opcode: u16,
        /// Target block when branch is taken.
        taken: BlockId,
        /// Next block when branch is not taken.
        fallthrough: BlockId,
    },
    /// Program exit (`s_endpgm` or unresolved indirect jump).
    Return,
}

/// Maximal straight-line sequence of GFX10 instructions ending in a [`Terminator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    /// Block index in offset order.
    pub id: BlockId,
    /// Byte offset of the first instruction in this block.
    pub start_offset: usize,
    /// Decoded GFX10 instructions belonging to this block.
    pub instructions: Vec<Instruction>,
    /// Outgoing control-flow edge(s).
    pub terminator: Terminator,
}

/// Complete, offset-ordered CFG of a decoded GFX10 shader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowGraph {
    /// Basic blocks sorted by `start_offset`.
    pub blocks: Vec<BasicBlock>,
    /// Number of backward edges (loop back-edges) detected.
    pub back_edges: usize,
}

/// Partitions decoded GFX10 instructions into a [`ControlFlowGraph`].
#[must_use]
pub fn build_cfg(insts: &[Instruction]) -> ControlFlowGraph {
    if insts.is_empty() {
        return ControlFlowGraph {
            blocks: Vec::new(),
            back_edges: 0,
        };
    }
    let leaders = collect_leaders(insts);
    let offset_to_block: BTreeMap<usize, BlockId> = leaders
        .iter()
        .enumerate()
        .map(|(idx, &off)| (off, BlockId(idx)))
        .collect();
    let mut blocks = partition_blocks(insts, &leaders);
    let back_edges = wire_terminators(&mut blocks, &offset_to_block);
    ControlFlowGraph { blocks, back_edges }
}

fn collect_leaders(insts: &[Instruction]) -> BTreeSet<usize> {
    let valid_offsets: BTreeSet<usize> = insts.iter().map(|i| i.offset).collect();
    let mut leaders = BTreeSet::new();
    leaders.insert(insts[0].offset);
    for (idx, inst) in insts.iter().enumerate() {
        if let Some(target) = branch_target(inst)
            && valid_offsets.contains(&target)
        {
            leaders.insert(target);
        }
        if is_terminator(inst)
            && let Some(next) = insts.get(idx + 1)
        {
            leaders.insert(next.offset);
        }
    }
    leaders
}

fn partition_blocks(insts: &[Instruction], leaders: &BTreeSet<usize>) -> Vec<BasicBlock> {
    let mut blocks: Vec<BasicBlock> = Vec::with_capacity(leaders.len());
    for &inst in insts {
        if leaders.contains(&inst.offset) {
            blocks.push(BasicBlock {
                id: BlockId(blocks.len()),
                start_offset: inst.offset,
                instructions: vec![inst],
                terminator: Terminator::Return,
            });
        } else if let Some(cur) = blocks.last_mut() {
            cur.instructions.push(inst);
        }
    }
    blocks
}

fn wire_terminators(
    blocks: &mut [BasicBlock],
    offset_to_block: &BTreeMap<usize, BlockId>,
) -> usize {
    let mut back_edges = 0usize;
    let total = blocks.len();
    for idx in 0..total {
        let Some(&last) = blocks[idx].instructions.last() else {
            continue;
        };
        let fallthrough = blocks.get(idx + 1).map(|b| b.id);
        let term = classify_terminator(&last, offset_to_block, fallthrough);
        back_edges += count_back_edges(blocks[idx].id, term);
        blocks[idx].terminator = term;
    }
    back_edges
}

fn classify_terminator(
    last: &Instruction,
    offset_to_block: &BTreeMap<usize, BlockId>,
    fallthrough: Option<BlockId>,
) -> Terminator {
    if is_stop(last) {
        return Terminator::Return;
    }
    if let Some(target_off) = branch_target(last)
        && let Some(&target_id) = offset_to_block.get(&target_off)
    {
        if last.encoding == Encoding::Sopp && last.opcode == SOPP_BRANCH {
            return Terminator::Jump(target_id);
        }
        if let Some(fall) = fallthrough {
            return Terminator::Branch {
                opcode: last.opcode,
                taken: target_id,
                fallthrough: fall,
            };
        }
        return Terminator::Jump(target_id);
    }
    fallthrough.map_or(Terminator::Return, Terminator::Fallthrough)
}

fn count_back_edges(from: BlockId, term: Terminator) -> usize {
    match term {
        Terminator::Jump(to) => usize::from(to <= from),
        Terminator::Branch {
            taken, fallthrough, ..
        } => usize::from(taken <= from) + usize::from(fallthrough <= from),
        Terminator::Fallthrough(_) | Terminator::Return => 0,
    }
}

fn is_terminator(inst: &Instruction) -> bool {
    is_stop(inst) || branch_target(inst).is_some()
}

fn is_stop(inst: &Instruction) -> bool {
    (inst.encoding == Encoding::Sopp && SOPP_ENDPGM_OPS.contains(&inst.opcode))
        || (inst.encoding == Encoding::Sop1 && inst.opcode == SOP1_SETPC_B64)
}

fn branch_target(inst: &Instruction) -> Option<usize> {
    let is_rel = match inst.encoding {
        Encoding::Sopp => {
            inst.opcode == SOPP_BRANCH || matches!(inst.opcode, 0x04..=0x09 | 0x17..=0x1A)
        }
        Encoding::Sopk => inst.opcode == SOPK_CALL_B64,
        _ => false,
    };
    if !is_rel {
        return None;
    }
    let simm16 = (inst.words()[0] & 0xFFFF) as u16;
    let delta = 4 * i64::from(simm16.cast_signed());
    let next = i64::try_from(inst.offset + inst.byte_len()).ok()?;
    usize::try_from(next + delta).ok()
}
