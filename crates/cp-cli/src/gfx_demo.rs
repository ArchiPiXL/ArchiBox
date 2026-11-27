//! Live Vulkan window demo executing a raw GFX10 pixel shader compiled on the fly.

use cp_gfx10::decode_program;
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use cp_spirv::graphics::emit_fullscreen_triangle_vs;
use cp_spirv::validate_vulkan13;
use cp_vk_sys::window::{WindowConfig, run_triangle_window};
use std::process::ExitCode;

pub(crate) fn demo_gfx10_ps() -> Result<Vec<u32>, String> {
    let words: [u32; 7] = [
        (0x3F_u32 << 25) | (0x01 << 9) | 0xF0,             // v_mov_b32 v0, 0.5
        (0x3F_u32 << 25) | (1 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v1, 1.0
        (0x08_u32 << 25) | (2 << 17) | 0xF0,               // v_mul_f32 v2, 0.5, v0
        (0x3F_u32 << 25) | (3 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v3, 1.0
        (0x3E_u32 << 26) | (1 << 11) | 0xF,                // exp mrt0
        (1 << 8) | (2 << 16) | (3 << 24),                  // v0, v1, v2, v3
        (0x17F_u32 << 23) | (0x01 << 16),                  // s_endpgm
    ];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    compile_gfx10_ps(&bytes)
}

pub(crate) fn run_gfx10_window() -> ExitCode {
    let ps = match demo_gfx10_ps() {
        Ok(spirv) => spirv,
        Err(err) => {
            eprintln!("GFX10 compile failed: {err}");
            return ExitCode::FAILURE;
        }
    };
    let vs = emit_fullscreen_triangle_vs();
    let cfg = WindowConfig {
        title: String::from("ArchiBox — Live GFX10->SPIR-V 1.6 Pixel Shader"),
        ..WindowConfig::default()
    };
    match run_triangle_window(cfg, &vs, &ps) {
        Ok(frames) => {
            println!("Presented {frames} GFX10-compiled Vulkan frame(s)");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("window-gfx10 failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn compile_gfx10_ps(bytes: &[u8]) -> Result<Vec<u32>, String> {
    let decoded = decode_program(bytes).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [1, 1, 1]).map_err(|e| e.to_string())?;
    let ps = emit_stage_spirv(&ir, ShaderStage::Fragment);
    validate_vulkan13(&ps)?;
    Ok(ps)
}
