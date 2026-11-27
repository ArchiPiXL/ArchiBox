//! TDD specs for `SMEM`, `MUBUF`, `MIMG`, `SOPC`, `VOPC`, and `EXEC` predication lifting.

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

const fn sopc(op: u16, ssrc1: u32, ssrc0: u32) -> u32 {
    (0x17E_u32 << 23) | ((op as u32) << 16) | (ssrc1 << 8) | ssrc0
}

const fn vopc(op: u16, vsrc1: u32, src0: u32) -> u32 {
    (0x3E_u32 << 25) | ((op as u32) << 17) | (vsrc1 << 9) | src0
}

#[test]
fn lifts_smem_mubuf_mimg_cmp_and_exec_mask_to_valid_spirv() -> Result<(), String> {
    let smem_load = [(0x3D_u32 << 26) | (2 << 6), 0]; // s_load_dword s2, ...
    let mubuf_load = [(0x38_u32 << 26) | (0x14 << 18), 3 << 8]; // buffer_load_dword v3, ...
    let mubuf_store = [(0x38_u32 << 26) | (0x1C << 18), 3 << 8]; // buffer_store_dword v3, ...
    let mimg_sample = [(0x3C_u32 << 26) | (0x20 << 18), 4 << 8]; // image_sample v4, ...
    let code = to_bytes(&[
        smem_load[0],
        smem_load[1],
        sopc(0x06, 128 + 1, 2),  // s_cmp_eq_u32 s2, 1
        vopc(0x11, 0, 242),      // v_cmp_lt_f32 vcc, 1.0, v0
        sop1(0x24, 4, 0x6A),     // s_and_saveexec_b64 s[4:5], vcc
        mubuf_load[0],
        mubuf_load[1],
        mimg_sample[0],
        mimg_sample[1],
        mubuf_store[0],
        mubuf_store[1],
        sopp(0x01),              // s_endpgm
    ]);
    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [32, 1, 1]).map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_spirv(&ir))
}

#[test]
fn lifts_gfx10_shared_and_private_base_special_operands() -> Result<(), String> {
    // s_add_u32 s2, SRC_SHARED_BASE (0xEB), SRC_PRIVATE_BASE (0xED)
    let sop2 = (0x02_u32 << 30) | (2 << 16) | (0xED << 8) | 0xEB;
    let code = to_bytes(&[sop2, sopp(0x01)]);
    let decoded = decode_program(&code).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [32, 1, 1]).map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_spirv(&ir))
}
