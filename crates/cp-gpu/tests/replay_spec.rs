//! Live GPU TDD spec for deterministic offline `FrameCapture` replay (`cp_gpu::replay`).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_gpu::replay::{FrameCapture, ReplayReport, replay_compute_capture};
use cp_hle::GpuCmd;
use cp_ir::{IrOp, IrProgram, ValueId};
use std::env;
use std::fs;

fn add_ten_wave64() -> IrProgram {
    IrProgram {
        local_size: [64, 1, 1],
        ops: vec![
            IrOp::LaneId,
            IrOp::LoadU32(ValueId(0)),
            IrOp::ConstU32(10),
            IrOp::IAdd(ValueId(1), ValueId(2)),
            IrOp::StoreU32(ValueId(0), ValueId(3)),
            IrOp::Return,
        ],
    }
}

#[test]
fn replays_captured_frame_bit_exact_and_detects_regressions_on_gpu() -> Result<(), String> {
    let dir = env::temp_dir().join(format!("cp-gpu-replay-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);

    let mut engine = GpuEngine::new(
        RuntimeConfig::linux_nvidia_ada_30g(),
        SpirvCache::new(dir.clone()),
    )
    .map_err(|e| e.to_string())?;
    engine.register_pipeline(99, add_ten_wave64());

    let initial: Vec<u32> = (0_u32..64).collect();
    let expected: Vec<u32> = (0_u32..64).map(|x| x + 10).collect();
    let capture = FrameCapture {
        commands: vec![GpuCmd::SetPipeline(99), GpuCmd::Dispatch([1, 1, 1])],
        initial_ssbo: initial.clone(),
        expected_ssbo: expected.clone(),
    };

    let ok_report: ReplayReport =
        replay_compute_capture(&engine, &capture).map_err(|e| e.to_string())?;
    assert!(ok_report.matched);
    assert_eq!(ok_report.mismatched_lanes, 0);
    assert_eq!(ok_report.output, expected);

    let mut mutated_expected = expected[..60].to_vec();
    mutated_expected[7] ^= 1;
    let bad_capture = FrameCapture {
        commands: capture.commands,
        initial_ssbo: initial,
        expected_ssbo: mutated_expected,
    };
    let bad_report = replay_compute_capture(&engine, &bad_capture).map_err(|e| e.to_string())?;
    assert!(!bad_report.matched);
    assert_eq!(bad_report.mismatched_lanes, 5);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
