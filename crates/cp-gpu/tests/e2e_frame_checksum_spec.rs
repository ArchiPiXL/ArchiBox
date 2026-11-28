//! End-to-end live Vulkan frame generation with deterministic BLAKE3 checksums,
//! PNG integrity verification, and shader cache-key isolation checks.

use cp_cache::{BadCache, CacheKey, SpirvCache};
use cp_config::RuntimeConfig;
use cp_core::{content_hash, hash_hex};
use cp_gfx10::decode_program;
use cp_gpu::GpuEngine;
use cp_gpu::png::encode_rgba8_png;
use cp_gpu::screenshot::{RenderFrameRequest, ScreenshotRecorder};
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, ShaderStage, ValueId, emit_stage_spirv, lift_gfx10};
use cp_spirv::gradient::{emit_gradient_triangle_vs, emit_passthrough_color_ps};
use cp_spirv::graphics::{emit_fullscreen_triangle_vs, emit_solid_color_ps};
use cp_spirv::validate_vulkan13;
use std::env;
use std::fs;
use std::path::PathBuf;

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let dir = env::temp_dir().join(format!("cp-e2e-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn compile_gfx10_ps(words: &[u32]) -> Result<Vec<u32>, String> {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let insts = decode_program(&bytes).map_err(|e| e.to_string())?;
    let ir = lift_gfx10(&insts, [64, 1, 1]).map_err(|e| e.to_string())?;
    let spv = emit_stage_spirv(&ir, ShaderStage::Fragment);
    validate_vulkan13(&spv)?;
    Ok(spv)
}

fn hash_pixels(pixels: &[[u8; 4]]) -> String {
    let raw: Vec<u8> = pixels.iter().flat_map(|px| *px).collect();
    hash_hex(&content_hash(&raw))
}

#[test]
fn e2e_gfx10_frames_produce_deterministic_checksums_and_valid_png() -> Result<(), String> {
    let tmp = TempDir::new("frames");
    let engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(tmp.0.join("cache")),
    )
    .map_err(|e| e.to_string())?;

    // Frame A: GFX10 EXP MRT0 = (0.5, 0.5, 1.0, 1.0)
    let ps_a = compile_gfx10_ps(&[
        (0x3F_u32 << 25) | (0x01 << 9) | 0xF0,             // v_mov_b32 v0, 0.5
        (0x3F_u32 << 25) | (1 << 17) | (0x01 << 9) | 0xF0, // v_mov_b32 v1, 0.5
        (0x3F_u32 << 25) | (2 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v2, 1.0
        (0x3F_u32 << 25) | (3 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v3, 1.0
        (0x3E_u32 << 26) | (1 << 11) | 0x0F,               // exp mrt0 v0..v3 done
        (3 << 24) | (2 << 16) | (1 << 8),
        (0x17F_u32 << 23) | (0x01 << 16),                  // s_endpgm
    ])?;

    // Frame B: GFX10 ALU v_add_f32 v0 = 0.5 + 0.5 = 1.0 -> (1.0, 0.5, 1.0, 1.0)
    let ps_b = compile_gfx10_ps(&[
        (0x3F_u32 << 25) | (0x01 << 9) | 0xF0,             // v_mov_b32 v0, 0.5
        (0x03_u32 << 25) | 0xF0,                           // v_add_f32 v0, 0.5, v0
        (0x3F_u32 << 25) | (1 << 17) | (0x01 << 9) | 0xF0, // v_mov_b32 v1, 0.5
        (0x3F_u32 << 25) | (2 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v2, 1.0
        (0x3F_u32 << 25) | (3 << 17) | (0x01 << 9) | 0xF2, // v_mov_b32 v3, 1.0
        (0x3E_u32 << 26) | (1 << 11) | 0x0F,               // exp mrt0 v0..v3 done
        (3 << 24) | (2 << 16) | (1 << 8),
        (0x17F_u32 << 23) | (0x01 << 16),                  // s_endpgm
    ])?;

    let vs = emit_fullscreen_triangle_vs();
    let frame_a1 = engine.render_triangle(&vs, &ps_a, [32, 32]).map_err(|e| e.to_string())?;
    let frame_a2 = engine.render_triangle(&vs, &ps_a, [32, 32]).map_err(|e| e.to_string())?;
    let frame_b = engine.render_triangle(&vs, &ps_b, [32, 32]).map_err(|e| e.to_string())?;

    // Exact pixel color verification + determinism + mutation sensitivity.
    assert!((i16::from(frame_a1[512][0]) - 128).abs() <= 1);
    assert_eq!(frame_a1[512][2], 255);
    assert_eq!(frame_b[512][0], 255);
    assert_eq!(hash_pixels(&frame_a1), hash_pixels(&frame_a2));
    assert_ne!(hash_pixels(&frame_a1), hash_pixels(&frame_b));

    // Verify PNG encoding rejects short buffers and emits valid IHDR/IDAT/IEND chunks.
    assert!(encode_rgba8_png([32, 32], &frame_a1[..10]).is_err());
    let png = encode_rgba8_png([32, 32], &frame_a1)?;
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(&png[12..16], b"IHDR");
    assert!(png.windows(4).any(|w| w == b"IDAT"));
    assert!(png.windows(4).any(|w| w == b"IEND"));

    assert_gradient_snapshot(&engine, &tmp.0)
}

fn assert_gradient_snapshot(engine: &GpuEngine, root: &std::path::Path) -> Result<(), String> {
    let recorder = ScreenshotRecorder::new(root.join("shots"), 1);
    let vertex_spv = emit_gradient_triangle_vs();
    let frag_spv = emit_passthrough_color_ps();
    let s1 = recorder
        .capture_frame(
            engine,
            &RenderFrameRequest {
                frame_index: 0,
                shader_tag: "e2e-grad",
                vs_spirv: &vertex_spv,
                ps_spirv: &frag_spv,
                dims: [64, 64],
            },
        )
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("missing snapshot 1"))?;
    let s2 = recorder
        .capture_frame(
            engine,
            &RenderFrameRequest {
                frame_index: 1,
                shader_tag: "e2e-grad",
                vs_spirv: &vertex_spv,
                ps_spirv: &frag_spv,
                dims: [64, 64],
            },
        )
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("missing snapshot 2"))?;
    assert_eq!(s1.blake3_hex, s2.blake3_hex);
    assert!(s1.non_black_pixels > 500);
    Ok(())
}

fn add_const_wave64(k: u32) -> IrProgram {
    IrProgram {
        ops: vec![
            IrOp::LaneId,
            IrOp::LoadU32(ValueId(0)),
            IrOp::ConstU32(k),
            IrOp::IAdd(ValueId(1), ValueId(2)),
            IrOp::StoreU32(ValueId(0), ValueId(3)),
            IrOp::Return,
        ],
        local_size: [64, 1, 1],
    }
}

fn ir_cache_key(program: &IrProgram) -> CacheKey {
    let mut bytes = Vec::new();
    for dim in program.local_size {
        bytes.extend_from_slice(&dim.to_le_bytes());
    }
    for op in &program.ops {
        let t = format!("{op:?}");
        bytes.extend_from_slice(&u32::try_from(t.len()).unwrap_or(u32::MAX).to_le_bytes());
        bytes.extend_from_slice(t.as_bytes());
    }
    CacheKey::compute(&bytes, "wave32-paired", "cp-ir-0.2")
}

#[test]
fn cache_key_hashes_ir_contents_not_pipeline_id() -> Result<(), String> {
    let tmp = TempDir::new("cache-key");
    let mut engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(tmp.0.join("cache")),
    )
    .map_err(|e| e.to_string())?;

    let add_ten = add_const_wave64(10);
    let input: Vec<u32> = (0..64).collect();
    let cmds = [GpuCmd::SetPipeline(7), GpuCmd::Dispatch([1, 1, 1])];

    engine.register_pipeline(7, add_const_wave64(1));
    let r1 = engine.execute_compute(&cmds, &input).map_err(|e| e.to_string())?;
    assert_eq!(r1.output[0], 1);

    engine.register_pipeline(7, add_ten.clone());
    let r2 = engine.execute_compute(&cmds, &input).map_err(|e| e.to_string())?;
    assert!(!r2.cache_hit);
    assert_eq!(r2.output[0], 10);

    let mut bad = BadCache::load(tmp.0.join("bad.txt"), "rev-test");
    bad.mark_bad(ir_cache_key(&add_ten));
    engine.attach_bad_cache(bad);
    assert!(engine.execute_compute(&cmds, &input).is_err());
    Ok(())
}

#[test]
fn screenshot_recorder_counts_pure_rgb_and_black_channels_accurately() -> Result<(), String> {
    let tmp = TempDir::new("rgb-count");
    let engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(tmp.0.join("cache")),
    )
    .map_err(|e| e.to_string())?;
    let recorder = ScreenshotRecorder::new(tmp.0.join("shots"), 1);
    let vs = emit_fullscreen_triangle_vs();

    let cases: [(&str, [f32; 4], usize); 4] = [
        ("pure-r", [1.0, 0.0, 0.0, 1.0], 16 * 16),
        ("pure-g", [0.0, 1.0, 0.0, 1.0], 16 * 16),
        ("pure-b", [0.0, 0.0, 1.0, 1.0], 16 * 16),
        ("pure-k", [0.0, 0.0, 0.0, 1.0], 0),
    ];
    for (idx, (tag, rgba, expected_non_black)) in cases.into_iter().enumerate() {
        let ps = emit_solid_color_ps(rgba);
        let snap = recorder
            .capture_frame(
                &engine,
                &RenderFrameRequest {
                    frame_index: u32::try_from(idx).unwrap_or(0),
                    shader_tag: tag,
                    vs_spirv: &vs,
                    ps_spirv: &ps,
                    dims: [16, 16],
                },
            )
            .map_err(|e| e.to_string())?
            .ok_or_else(|| String::from("expected snapshot"))?;
        assert_eq!(snap.non_black_pixels, expected_non_black);
    }
    Ok(())
}
