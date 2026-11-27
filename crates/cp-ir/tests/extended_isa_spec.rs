//! TDD specs for extended GFX10 ISA lifting: SOP1, SOP2, SOPK, shifts, VOP3.

use cp_gfx10::decode_program;
use cp_ir::{emit_spirv, lift_gfx10};
use cp_spirv::validate_vulkan13;

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16)
}

const fn sop1(op: u16, sdst: u32, ssrc0: u32) -> u32 {
    (0x17D_u32 << 23) | (sdst << 16) | ((op as u32) << 8) | ssrc0
}

const fn sop2(op: u16, sdst: u32, ssrc1: u32, ssrc0: u32) -> u32 {
    (0b10_u32 << 30) | ((op as u32) << 23) | (sdst << 16) | (ssrc1 << 8) | ssrc0
}

const fn sopk(op: u16, sdst: u32, simm16: i16) -> u32 {
    (0b1011_u32 << 28) | ((op as u32) << 23) | (sdst << 16) | (simm16.cast_unsigned() as u32)
}

const fn vop2(op: u16, vdst: u32, vsrc1: u32, src0: u32) -> u32 {
    ((op as u32) << 25) | (vdst << 17) | (vsrc1 << 9) | src0
}

const fn vop3(op: u16, vdst: u32, srcs: [u32; 3]) -> [u32; 2] {
    [
        (0x35_u32 << 26) | ((op as u32) << 16) | vdst,
        srcs[0] | (srcs[1] << 9) | (srcs[2] << 18),
    ]
}

#[test]
fn lifts_scalar_alu_shifts_and_waitcnt_to_valid_spirv() -> Result<(), String> {
    let code = to_bytes(&[
        sopk(0x00, 0, 42),        // s_movk_i32 s0, 42
        sop1(0x03, 1, 0),         // s_mov_b32 s1, s0
        sop2(0x00, 2, 128 + 3, 1),// s_add_u32 s2, s1, 3
        sop2(0x1E, 3, 128 + 2, 2),// s_lshl_b32 s3, s2, 2
        vop2(0x1A, 0, 0, 128 + 1),// v_lshlrev_b32 v0, 1, v0
        vop2(0x16, 1, 0, 128 + 1),// v_lshrrev_b32 v1, 1, v0
        sopp(0x0C),               // s_waitcnt
        sopp(0x01),               // s_endpgm
    ]);
    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [32, 1, 1]).map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_spirv(&ir))
}

#[test]
fn lifts_vop3_e64_and_fma_to_valid_spirv() -> Result<(), String> {
    let add = vop3(0x103, 1, [242, 244, 0]); // v_add_f32_e64 v1, 1.0, 2.0
    let fma = vop3(0x14B, 2, [257, 244, 242]); // v_fma_f32 v2, v1, 2.0, 1.0
    let code = to_bytes(&[add[0], add[1], fma[0], fma[1], sopp(0x01)]);
    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [32, 1, 1]).map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_spirv(&ir))
}
