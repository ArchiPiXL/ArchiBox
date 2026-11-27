//! TDD spec: raw GFX10 `EXP` vertex/pixel shaders -> `cp-ir` -> `spirv-val` (`VS` + `PS`).

use cp_gfx10::decode_program;
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use cp_spirv::validate_vulkan13;

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn vop1_mov_f(vdst: u32, src0: u32) -> u32 {
    (0x3F_u32 << 25) | (vdst << 17) | (0x01 << 9) | src0
}

const fn exp_inst(target: u32, srcs: [u32; 4]) -> [u32; 2] {
    [
        (0x3E_u32 << 26) | (1 << 11) | (target << 4) | 0xF,
        srcs[0] | (srcs[1] << 8) | (srcs[2] << 16) | (srcs[3] << 24),
    ]
}

const fn s_endpgm() -> u32 {
    (0x17F_u32 << 23) | (0x01 << 16)
}

#[test]
fn lifts_gfx10_exp_pos0_and_mrt0_to_valid_vs_and_ps_spirv() -> Result<(), String> {
    // Vertex shader: v0..v3 = (0.5, -0.5, 0.0, 1.0), exp pos0 (target=12)
    let exp_pos = exp_inst(12, [0, 1, 2, 3]);
    let vs_code = to_bytes(&[
        vop1_mov_f(0, 240), // 0.5
        vop1_mov_f(1, 241), // -0.5
        vop1_mov_f(2, 128), // 0
        vop1_mov_f(3, 242), // 1.0
        exp_pos[0],
        exp_pos[1],
        s_endpgm(),
    ]);
    let vs_ir = lift_gfx10(&decode_program(&vs_code).map_err(|e| e.to_string())?, [1, 1, 1])
        .map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_stage_spirv(&vs_ir, ShaderStage::Vertex))?;

    // Pixel shader: v0..v3 = (0.5, 1.0, 0.5, 1.0), exp mrt0 (target=0)
    let exp_mrt = exp_inst(0, [0, 1, 2, 3]);
    let ps_code = to_bytes(&[
        vop1_mov_f(0, 240), // 0.5
        vop1_mov_f(1, 242), // 1.0
        vop1_mov_f(2, 240), // 0.5
        vop1_mov_f(3, 242), // 1.0
        exp_mrt[0],
        exp_mrt[1],
        s_endpgm(),
    ]);
    let ps_ir = lift_gfx10(&decode_program(&ps_code).map_err(|e| e.to_string())?, [1, 1, 1])
        .map_err(|e| e.to_string())?;
    validate_vulkan13(&emit_stage_spirv(&ps_ir, ShaderStage::Fragment))
}
