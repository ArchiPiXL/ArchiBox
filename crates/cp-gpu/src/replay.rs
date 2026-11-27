//! Deterministic offline GPU command-list replay harness for frame regression testing.

use crate::GpuEngine;
use cp_hle::GpuCmd;
use cp_vk_sys::VkError;

/// Captured GPU command stream paired with initial and expected SSBO state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameCapture {
    /// Recorded GPU commands to replay deterministically.
    pub commands: Vec<GpuCmd>,
    /// Initial storage buffer words uploaded before replay.
    pub initial_ssbo: Vec<u32>,
    /// Expected bit-exact storage buffer words after replay.
    pub expected_ssbo: Vec<u32>,
}

/// Result of replaying a [`FrameCapture`] on a live [`GpuEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    /// `true` when the replayed output matches `expected_ssbo` bit-for-bit.
    pub matched: bool,
    /// Number of lanes differing from `expected_ssbo` (including length delta).
    pub mismatched_lanes: usize,
    /// Actual storage buffer words read back from the GPU.
    pub output: Vec<u32>,
}

/// Replays `capture` on `engine` and compares the GPU readback against `expected_ssbo`.
///
/// # Errors
/// Returns [`VkError`] if pipeline lookup or Vulkan execution fails.
pub fn replay_compute_capture(
    engine: &GpuEngine,
    capture: &FrameCapture,
) -> Result<ReplayReport, VkError> {
    let exec = engine.execute_compute(&capture.commands, &capture.initial_ssbo)?;
    let shared_mismatches = exec
        .output
        .iter()
        .zip(&capture.expected_ssbo)
        .filter(|(a, b)| a != b)
        .count();
    let len_delta = exec.output.len().abs_diff(capture.expected_ssbo.len());
    let mismatched_lanes = shared_mismatches + len_delta;
    Ok(ReplayReport {
        matched: mismatched_lanes == 0,
        mismatched_lanes,
        output: exec.output,
    })
}
