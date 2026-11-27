//! End-to-end TDD spec: raw GFX10 diamond CFG -> `build_cfg` -> `structurize_cfg` -> `spirv-val`.

use cp_gfx10::decode_program;
use cp_ir::cfg::{build_cfg, is_irreducible};
use cp_ir::structured::{StructuredStmt, emit_structured_spirv};
use cp_ir::structurize::structurize_cfg;
use cp_spirv::validate_vulkan13;

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16, simm16: i16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16) | (simm16.cast_unsigned() as u32)
}

const fn vop1(op: u16, vdst: u32, src0: u32) -> u32 {
    (0x3F_u32 << 25) | (vdst << 17) | ((op as u32) << 9) | src0
}

const fn vop2(op: u16, vdst: u32, vsrc1: u32, src0: u32) -> u32 {
    ((op as u32) << 25) | (vdst << 17) | (vsrc1 << 9) | src0
}

#[test]
fn structurizes_gfx10_diamond_cfg_into_valid_spirv() -> Result<(), String> {
    // 0: v_mov_b32 v0, 1.0
    // 4: s_cbranch_execz +2 -> target = 8 + 8 = 16 (else block)
    // 8: v_add_f32 v1, 2.0, v0 (then block)
    // 12: s_branch +1 -> target = 16 + 4 = 20 (merge block)
    // 16: v_mul_f32 v1, 4.0, v0 (else block)
    // 20: s_endpgm (merge block)
    let code = to_bytes(&[
        vop1(0x01, 0, 242),
        sopp(0x08, 2),
        vop2(0x03, 1, 0, 244),
        sopp(0x02, 1),
        vop2(0x08, 1, 0, 246),
        sopp(0x01, 0),
    ]);
    let insts = decode_program(&code).map_err(|e| e.to_string())?;
    let cfg = build_cfg(&insts);
    assert!(!is_irreducible(&cfg));
    let structured = structurize_cfg(&cfg, [32, 1, 1]).map_err(|e| e.to_string())?;
    let spirv = emit_structured_spirv(&structured);
    validate_vulkan13(&spirv)
}

#[test]
fn structurizes_irreducible_two_entry_loop_via_block_dispatcher() -> Result<(), String> {
    // Irreducible 2-entry loop (B0 -> B1 | B2; B1 -> B2; B2 -> B1 | B3; B3 -> endpgm):
    // 0:  v_mov_b32 v0, 1.0            (B0)
    // 4:  s_cbranch_execz +2 -> 16     (B0 -> B2 or fallthrough B1 @ 8)
    // 8:  v_add_f32 v1, 2.0, v0        (B1)
    // 12: s_branch +0 -> 16            (B1 -> B2)
    // 16: v_mul_f32 v1, 4.0, v0        (B2)
    // 20: s_cbranch_scc0 -4 -> 8       (B2 -> B1 back-edge! or fallthrough B3 @ 24)
    // 24: s_endpgm                     (B3)
    let code = to_bytes(&[
        vop1(0x01, 0, 242),
        sopp(0x08, 2),
        vop2(0x03, 1, 0, 244),
        sopp(0x02, 0),
        vop2(0x08, 1, 0, 246),
        sopp(0x04, -4),
        sopp(0x01, 0),
    ]);
    let insts = decode_program(&code).map_err(|e| e.to_string())?;
    let cfg = build_cfg(&insts);
    assert!(is_irreducible(&cfg));
    let structured = structurize_cfg(&cfg, [32, 1, 1]).map_err(|e| e.to_string())?;
    assert!(
        structured
            .stmts
            .iter()
            .any(|s| matches!(s, StructuredStmt::Dispatch { .. }))
    );
    let spirv = emit_structured_spirv(&structured);
    validate_vulkan13(&spirv)
}
