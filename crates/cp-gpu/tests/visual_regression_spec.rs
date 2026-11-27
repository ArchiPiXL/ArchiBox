//! Headless GPU visual regression & periodic PNG screenshot spec (no X11/Wayland needed).
//!
//! Renders real SPIR-V and GFX10-compiled shaders offscreen on the RTX 4090M,
//! writes AI-inspectable PNG frames to `target/screenshots/`, and enforces
//! deterministic pixel-exact BLAKE3 hashes across runs.

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gfx10::decode_program;
use cp_gpu::GpuEngine;
use cp_gpu::screenshot::{FrameSnapshot, RenderFrameRequest, ScreenshotRecorder};
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use std::env;
use std::fs;
use std::path::PathBuf;

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn compile_gfx10_exp_ps() -> Result<Vec<u32>, String> {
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
    let decoded = decode_program(&bytes).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&decoded, [1, 1, 1]).map_err(|e| e.to_string())?;
    Ok(emit_stage_spirv(&ir, ShaderStage::Fragment))
}

fn capture_req(
    recorder: &ScreenshotRecorder,
    engine: &GpuEngine,
    req: &RenderFrameRequest<'_>,
) -> Result<Option<FrameSnapshot>, String> {
    recorder.capture_frame(engine, req).map_err(|e| e.to_string())
}

#[test]
fn captures_periodic_headless_png_screenshots_and_detects_shader_regressions() -> Result<(), String>
{
    let cache_dir = env::temp_dir().join(format!("cp-gpu-vis-cache-{}", std::process::id()));
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/screenshots/visual_regression");
    let _ = fs::remove_dir_all(&out_dir);

    let engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(cache_dir.clone()),
    )
    .map_err(|e| e.to_string())?;

    let vs = cp_spirv::gradient::emit_gradient_triangle_vs();
    let ps_grad = cp_spirv::gradient::emit_passthrough_color_ps();
    let ps_gfx10 = compile_gfx10_exp_ps()?;
    let dims = [128, 128];

    // Periodic cadence = every 2 frames: captures 0, 2, 4 and skips 1.
    let rec = ScreenshotRecorder::new(out_dir.clone(), 2);
    let f0 = RenderFrameRequest { frame_index: 0, shader_tag: "rgb-gradient", vs_spirv: &vs, ps_spirv: &ps_grad, dims };
    let f1 = RenderFrameRequest { frame_index: 1, shader_tag: "skipped", vs_spirv: &vs, ps_spirv: &ps_grad, dims };
    let f2 = RenderFrameRequest { frame_index: 2, shader_tag: "gfx10-exp-ps", vs_spirv: &vs, ps_spirv: &ps_gfx10, dims };
    let f4 = RenderFrameRequest { frame_index: 4, shader_tag: "rgb-gradient-verify", vs_spirv: &vs, ps_spirv: &ps_grad, dims };

    let snap0 = capture_req(&rec, &engine, &f0)?.ok_or_else(|| String::from("frame 0 missing"))?;
    assert!(capture_req(&rec, &engine, &f1)?.is_none());
    let snap2 = capture_req(&rec, &engine, &f2)?.ok_or_else(|| String::from("frame 2 missing"))?;
    let snap4 = capture_req(&rec, &engine, &f4)?.ok_or_else(|| String::from("frame 4 missing"))?;

    assert_eq!(&fs::read(&snap0.png_path).map_err(|e| e.to_string())?[..8], &PNG_MAGIC);
    assert_eq!(&fs::read(&snap2.png_path).map_err(|e| e.to_string())?[..8], &PNG_MAGIC);
    assert!(snap0.non_black_pixels > 1000 && snap2.non_black_pixels > 1000);
    assert_ne!(snap0.blake3_hex, snap2.blake3_hex);
    assert_eq!(snap0.blake3_hex, snap4.blake3_hex);

    let manifest = fs::read_to_string(out_dir.join("manifest.jsonl")).map_err(|e| e.to_string())?;
    assert!(manifest.contains("rgb-gradient") && manifest.contains("gfx10-exp-ps"));

    let _ = fs::remove_dir_all(&cache_dir);
    Ok(())
}
