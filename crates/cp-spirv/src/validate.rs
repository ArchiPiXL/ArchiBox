//! External `spirv-val` validator wrapper for Vulkan 1.3 SPIR-V verification.

use std::io::Write;
use std::process::{Command, Stdio};

/// Validates a SPIR-V word stream against `vulkan1.3` using `spirv-val`.
///
/// # Errors
/// Returns an error string if `spirv-val` cannot be executed or reports
/// validation errors.
pub fn validate_vulkan13(words: &[u32]) -> Result<(), String> {
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut child = Command::new("spirv-val")
        .args(["--target-env", "vulkan1.3"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("failed to spawn spirv-val: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&bytes)
            .map_err(|err| format!("failed to write SPIR-V to spirv-val: {err}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("failed to wait on spirv-val: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}
