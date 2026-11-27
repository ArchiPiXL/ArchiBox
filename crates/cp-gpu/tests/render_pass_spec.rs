//! Live RTX 4090 Laptop graphics render-pass TDD spec (`VS` + `PS` SPIR-V 1.6 -> RGBA8).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gfx10::decode_program;
use cp_gpu::GpuEngine;
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use cp_spirv::graphics::{emit_fullscreen_triangle_vs, emit_solid_color_ps};
use cp_spirv::validate_vulkan13;
use std::env;

#[test]
fn renders_fullscreen_triangle_with_exact_rgba_pixels_on_gpu() -> Result<(), String> {
    let vs = emit_fullscreen_triangle_vs();
    let ps = emit_solid_color_ps([0.25, 0.5, 1.0, 1.0]);
    validate_vulkan13(&vs)?;
    validate_vulkan13(&ps)?;

    let cache = SpirvCache::new(env::temp_dir().join("cp-gpu-render-cache"));
    let engine = GpuEngine::new(RuntimeConfig::linux_nvidia_ada_30g(), cache)
        .map_err(|e| e.to_string())?;
    let pixels = engine
        .render_triangle(&vs, &ps, [64, 64])
        .map_err(|e| e.to_string())?;

    assert_eq!(pixels.len(), 64 * 64);
    // 0.25*255 ≈ 64, 0.5*255 ≈ 128, 1.0*255 = 255
    for (idx, px) in pixels.iter().enumerate() {
        assert!(
            px[0].abs_diff(64) <= 1
                && px[1].abs_diff(128) <= 1
                && px[2] == 255
                && px[3] == 255,
            "pixel {idx}: unexpected RGBA {px:?}"
        );
    }
    Ok(())
}

#[test]
fn renders_raw_gfx10_exp_pixel_shader_on_gpu() -> Result<(), String> {
    // Raw RDNA 2 (GFX10) pixel shader: R=0.5, G=1.0, B=0.5*0.5=0.25, A=1.0 -> exp mrt0
    let words: [u32; 7] = [
        (0x3F_u32 << 25) | (0x01 << 9) | 0xF0,             // v_mov_b32 v0, 0.5
        (0x3F_u32 << 25) | (1 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v1, 1.0
        (0x08_u32 << 25) | (2 << 17) | 0xF0,               // v_mul_f32 v2, 0.5, v0
        (0x3F_u32 << 25) | (3 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v3, 1.0
        (0x3E_u32 << 26) | (1 << 11) | 0xF,                // exp mrt0 (target=0)
        (1 << 8) | (2 << 16) | (3 << 24),                  // v0, v1, v2, v3
        (0x17F_u32 << 23) | (0x01 << 16),                  // s_endpgm
    ];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let decoded = decode_program(&bytes).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [1, 1, 1]).map_err(|e| e.to_string())?;
    let ps = emit_stage_spirv(&ir, ShaderStage::Fragment);
    let vs = emit_fullscreen_triangle_vs();
    validate_vulkan13(&ps)?;

    let cache = SpirvCache::new(env::temp_dir().join("cp-gpu-gfx10-ps-cache"));
    let engine = GpuEngine::new(RuntimeConfig::linux_nvidia_ada_30g(), cache)
        .map_err(|e| e.to_string())?;
    let pixels = engine
        .render_triangle(&vs, &ps, [64, 64])
        .map_err(|e| e.to_string())?;

    assert_eq!(pixels.len(), 64 * 64);
    for (idx, px) in pixels.iter().enumerate() {
        assert!(
            px[0].abs_diff(128) <= 1
                && px[1] == 255
                && px[2].abs_diff(64) <= 1
                && px[3] == 255,
            "pixel {idx}: unexpected GFX10-compiled RGBA {px:?}"
        );
    }
    Ok(())
}
