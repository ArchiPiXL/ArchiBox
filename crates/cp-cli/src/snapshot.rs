//! Headless GPU PNG snapshot runner for AI visual inspection & shader anomaly tracking.

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gfx10::decode_program;
use cp_gpu::GpuEngine;
use cp_gpu::screenshot::{FrameSnapshot, RenderFrameRequest, ScreenshotRecorder};
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use cp_pe::{Container, FourCC, HwStage, extract_native_programs};
use cp_spirv::gradient::{emit_gradient_triangle_vs, emit_passthrough_color_ps};
use cp_spirv::validate_vulkan13;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const SNAPSHOT_DIMS: [u32; 2] = [128, 128];
const MAX_CORPUS_PS: usize = 8;

struct SnapCtx {
    recorder: ScreenshotRecorder,
    engine: GpuEngine,
    vs: Vec<u32>,
    next_idx: u32,
    snaps: Vec<FrameSnapshot>,
}

impl SnapCtx {
    fn render_ps(&mut self, shader_tag: &str, ps_spirv: &[u32]) -> Result<(), String> {
        let req = RenderFrameRequest {
            frame_index: self.next_idx,
            shader_tag,
            vs_spirv: &self.vs,
            ps_spirv,
            dims: SNAPSHOT_DIMS,
        };
        let snap = self
            .recorder
            .capture_frame(&self.engine, &req)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| String::from("expected snapshot to be captured"))?;
        self.next_idx += 1;
        self.snaps.push(snap);
        Ok(())
    }
}

pub(crate) fn run_snapshot(archive_path: Option<&str>) -> ExitCode {
    match run_inner(archive_path) {
        Ok(snaps) => {
            print_summary(&snaps);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("snapshot failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_inner(archive_path: Option<&str>) -> Result<Vec<FrameSnapshot>, String> {
    let started = Instant::now();
    let out_dir = PathBuf::from("target/screenshots/snapshot");
    let _ = fs::remove_dir_all(&out_dir);
    let cache_dir = env::temp_dir().join(format!("cp-cli-snap-{}", std::process::id()));

    let engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(cache_dir.clone()),
    )
    .map_err(|e| e.to_string())?;

    let mut ctx = SnapCtx {
        recorder: ScreenshotRecorder::new(out_dir.clone(), 1),
        engine,
        vs: emit_gradient_triangle_vs(),
        next_idx: 0,
        snaps: Vec::new(),
    };

    ctx.render_ps("ref-rgb-gradient", &emit_passthrough_color_ps())?;
    let demo_ps = crate::gfx_demo::demo_gfx10_ps()?;
    ctx.render_ps("ref-gfx10-exp", &demo_ps)?;

    if let Some(path) = archive_path {
        if !Path::new(path).exists() {
            return Err(format!("archive path does not exist: {path}"));
        }
        render_corpus_ps(&mut ctx, path)?;
    }

    println!(
        "Snapshot dir:     {} ({:.2?})",
        out_dir.display(),
        started.elapsed()
    );
    let _ = fs::remove_dir_all(&cache_dir);
    Ok(ctx.snaps)
}

fn render_corpus_ps(ctx: &mut SnapCtx, archive_path: &str) -> Result<(), String> {
    let data = fs::read(archive_path).map_err(|e| format!("read {archive_path}: {e}"))?;
    let mut rendered = 0_usize;
    for (rec_idx, rec) in cp_pe::sgd5::scan_records(&data).iter().enumerate() {
        if rendered >= MAX_CORPUS_PS {
            break;
        }
        let Some(ps) = compile_first_ps(rec) else {
            continue;
        };
        let tag = format!("corpus-ps-{rec_idx:05}");
        ctx.render_ps(&tag, &ps)?;
        rendered += 1;
    }
    Ok(())
}

fn compile_first_ps(record: &cp_pe::Sgd5Record<'_>) -> Option<Vec<u32>> {
    let bytes = record.unpack().ok()?;
    let container = Container::parse(&bytes).ok()?;
    let dxil = container
        .part(FourCC::DXIL)
        .or_else(|| container.part(FourCC::STAT))?;
    let progs = extract_native_programs(dxil.data).ok()?;
    for prog in progs {
        if prog.stage != HwStage::Ps {
            continue;
        }
        let Ok(insts) = decode_program(&prog.code) else {
            continue;
        };
        let Ok(ir) = lift_gfx10(&insts, [64, 1, 1]) else {
            continue;
        };
        let spirv = emit_stage_spirv(&ir, ShaderStage::Fragment);
        if validate_vulkan13(&spirv).is_ok() {
            return Some(spirv);
        }
    }
    None
}

fn print_summary(snaps: &[FrameSnapshot]) {
    let suspect = snaps.iter().filter(|s| s.non_black_pixels == 0).count();
    println!("Captured frames:  {}", snaps.len());
    println!("Suspect (black):  {suspect}");
    for snap in snaps {
        let status = if snap.non_black_pixels == 0 {
            "SUSPECT-BLACK"
        } else {
            "OK"
        };
        println!(
            "  [{status}] #{:04} {:<20} non_black={:<5} blake3={}.. -> {}",
            snap.frame_index,
            snap.shader_tag,
            snap.non_black_pixels,
            &snap.blake3_hex[..12],
            snap.png_path.display()
        );
    }
}
