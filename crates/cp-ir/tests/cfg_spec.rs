//! TDD specs for `cp_ir::cfg` (GFX10 basic-block partitioning & loop detection).

use cp_gfx10::decode_program;
use cp_ir::cfg::{BasicBlock, BlockId, ControlFlowGraph, Terminator, build_cfg};

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16, simm16: i16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16) | (simm16.cast_unsigned() as u32)
}

#[test]
fn partitions_diamond_if_else_into_four_blocks() -> Result<(), String> {
    // 0: s_cbranch_execz +2 -> target = 4 + 8 = 12 (block 2)
    // 4: s_nop (then arm, block 1)
    // 8: s_branch +1 -> target = 12 + 4 = 16 (block 3)
    // 12: s_nop (else arm, block 2)
    // 16: s_endpgm (merge, block 3)
    let code = to_bytes(&[
        sopp(0x08, 2),
        sopp(0x00, 0),
        sopp(0x02, 1),
        sopp(0x00, 0),
        sopp(0x01, 0),
    ]);
    let insts = decode_program(&code).map_err(|e| e.to_string())?;
    let cfg: ControlFlowGraph = build_cfg(&insts);
    let entry: &BasicBlock = &cfg.blocks[0];
    assert_eq!(entry.start_offset, 0);
    assert_eq!(cfg.blocks.len(), 4);
    assert_eq!(cfg.back_edges, 0);
    assert_eq!(
        cfg.blocks[0].terminator,
        Terminator::Branch {
            opcode: 0x08,
            taken: BlockId(2),
            fallthrough: BlockId(1),
        }
    );
    assert_eq!(cfg.blocks[1].terminator, Terminator::Jump(BlockId(3)));
    assert_eq!(cfg.blocks[2].terminator, Terminator::Fallthrough(BlockId(3)));
    assert_eq!(cfg.blocks[3].terminator, Terminator::Return);
    Ok(())
}

#[test]
fn detects_backward_loop_edge() -> Result<(), String> {
    // 0: s_nop (loop header, block 0)
    // 4: s_cbranch_scc1 -2 -> target = 8 - 8 = 0 (back-edge to block 0!)
    // 8: s_endpgm (exit, block 1)
    let code = to_bytes(&[sopp(0x00, 0), sopp(0x05, -2), sopp(0x01, 0)]);
    let insts = decode_program(&code).map_err(|e| e.to_string())?;
    let cfg = build_cfg(&insts);
    assert_eq!(cfg.blocks.len(), 2);
    assert_eq!(cfg.back_edges, 1);
    assert_eq!(
        cfg.blocks[0].terminator,
        Terminator::Branch {
            opcode: 0x05,
            taken: BlockId(0),
            fallthrough: BlockId(1),
        }
    );
    Ok(())
}
