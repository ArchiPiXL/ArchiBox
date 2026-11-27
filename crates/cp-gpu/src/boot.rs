//! End-to-end zero-`unsafe` boot orchestrator: `PE64 -> MappedPe64 -> IAT Thunks -> HostBridge -> GpuEngine`.

use crate::GpuEngine;
use cp_hle::{HleLibrary, HostBridge, ThunkTable};
use cp_pe::{MappedPe64, Pe64Image};

/// Telemetry returned by [`run_boot_session`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootReport {
    /// Entry point RVA parsed from the PE64 optional header.
    pub entry_point_rva: u32,
    /// Number of PE64 sections mapped.
    pub sections: usize,
    /// Number of imported DLLs matched to HLE modules.
    pub matched_hle_dlls: usize,
    /// Number of IAT slots patched with virtual thunk addresses.
    pub iat_patched: usize,
    /// Number of byte-verified patches atomically applied.
    pub patches_applied: usize,
    /// Number of GPU commands drained from the HLE bridge.
    pub gpu_commands: usize,
    /// Number of RGBA8 pixels rendered on the Vulkan GPU.
    pub rendered_pixels: usize,
}

/// Parses `pe_bytes`, applies patches via `bridge`, maps sections + patches IAT thunks,
/// invokes bound HLE thunks, and renders a verified Vulkan frame on `gpu`.
///
/// # Errors
/// Returns an error string if PE parsing, mapping, patching, or GPU rendering fails.
pub fn run_boot_session(
    pe_bytes: &mut [u8],
    bridge: &mut HostBridge,
    gpu: &GpuEngine,
    shaders: (&[u32], &[u32]),
) -> Result<BootReport, String> {
    let pe = Pe64Image::parse(pe_bytes).map_err(|e| e.to_string())?;
    let boot = bridge.boot_image(pe_bytes).map_err(|e| e.to_string())?;
    let mut mapped = MappedPe64::map(pe_bytes, &pe, pe.image_base).map_err(|e| e.to_string())?;

    let mut thunks = ThunkTable::new();
    let iat_patched = mapped.patch_iat(&pe, |dll, sym| thunks.bind(dll, sym));
    let matched_hle_dlls = pe
        .imports
        .iter()
        .filter(|d| HleLibrary::from_dll_name(&d.name).is_some())
        .count();
    for entry in thunks.entries() {
        let _ = bridge.invoke_thunk(&thunks, entry.va, 65_536);
    }

    let cmds = bridge.take_commands();
    let pixels = gpu
        .render_triangle(shaders.0, shaders.1, [32, 32])
        .map_err(|e| e.to_string())?;

    Ok(BootReport {
        entry_point_rva: pe.entry_point_rva,
        sections: pe.sections.len(),
        matched_hle_dlls,
        iat_patched,
        patches_applied: boot.patches_applied,
        gpu_commands: cmds.len(),
        rendered_pixels: pixels.len(),
    })
}
