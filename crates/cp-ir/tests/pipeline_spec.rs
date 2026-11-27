//! End-to-end TDD spec: raw GFX10 bytes -> `cp-gfx10` -> `cp-ir` -> `cp-spirv` -> `spirv-val`.

use cp_gfx10::decode_program;
use cp_ir::{IrOp, emit_spirv, lift_gfx10};
use cp_spirv::validate_vulkan13;

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16)
}

const fn vop1(op: u16, vdst: u32, src0: u32) -> u32 {
    (0x3F_u32 << 25) | (vdst << 17) | ((op as u32) << 9) | src0
}

const fn vop2(op: u16, vdst: u32, vsrc1: u32, src0: u32) -> u32 {
    ((op as u32) << 25) | (vdst << 17) | (vsrc1 << 9) | src0
}

#[test]
fn compiles_gfx10_alu_shader_to_valid_spirv() -> Result<(), String> {
    // 0: v_mov_b32 v0, 1.0 (inline const 242 = 1.0f)
    // 4: v_add_f32 v1, 2.0, v0 (inline const 244 = 2.0f)
    // 8: v_mul_f32 v2, literal(3.5f), v1
    // 16: v_fmamk_f32 v3, v2, literal(0.5f), v0
    // 24: s_endpgm
    let code = to_bytes(&[
        vop1(0x01, 0, 242),
        vop2(0x03, 1, 0, 244),
        vop2(0x08, 2, 1, 0xFF),
        3.5_f32.to_bits(),
        vop2(0x2C, 3, 0, 256 + 2),
        0.5_f32.to_bits(),
        sopp(0x01),
    ]);

    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [32, 1, 1]).map_err(|e| e.to_string())?;
    assert!(ir.ops.iter().any(|op| matches!(op, IrOp::FAdd(_, _))));
    assert!(ir.ops.iter().any(|op| matches!(op, IrOp::FMul(_, _))));
    assert_eq!(ir.ops.last(), Some(&IrOp::Return));

    let spirv = emit_spirv(&ir);
    validate_vulkan13(&spirv)
}

#[test]
fn compiles_gfx10_bitwise_and_integer_ops_to_valid_spirv() -> Result<(), String> {
    // v_mov_b32 v0, 7 (inline const 128 + 7 = 135)
    // v_add_nc_u32 v1, 5 (128+5=133), v0
    // v_and_b32 v2, v1, v0 (src0 = 256 + 1)
    // v_xor_b32 v3, v2, v0 (src0 = 256 + 2)
    // s_endpgm
    let code = to_bytes(&[
        vop1(0x01, 0, 135),
        vop2(0x25, 1, 0, 133),
        vop2(0x1B, 2, 0, 257),
        vop2(0x1D, 3, 0, 258),
        sopp(0x01),
    ]);

    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [64, 1, 1]).map_err(|e| e.to_string())?;
    let spirv = emit_spirv(&ir);
    validate_vulkan13(&spirv)
}
