//! End-to-end live RTX 4090M TDD spec: `PE64 -> PatchRegistry -> HostBridge -> GpuEngine`.

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_gpu::boot::{BootReport, BootRuntime, BootShaders, run_boot_session};
use cp_hle::{HostBridge, VirtualFs, XMemArena};
use cp_io::IoToken;
use cp_patches::{BytePatch, PatchRegistry};
use cp_spirv::graphics::{emit_fullscreen_triangle_vs, emit_solid_color_ps};
use std::env;
use std::path::PathBuf;

fn build_bootable_pe64() -> Vec<u8> {
    let mut img = vec![0u8; 0x600];
    img[0..2].copy_from_slice(&0x5A4D_u16.to_le_bytes());
    img[0x3C..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    img[0x80..0x84].copy_from_slice(&0x0000_4550_u32.to_le_bytes());
    img[0x84..0x86].copy_from_slice(&0x8664_u16.to_le_bytes());
    img[0x86..0x88].copy_from_slice(&2_u16.to_le_bytes());
    img[0x94..0x96].copy_from_slice(&0x90_u16.to_le_bytes());
    img[0x98..0x9A].copy_from_slice(&0x020B_u16.to_le_bytes());
    img[0xA8..0xAC].copy_from_slice(&0x1000_u32.to_le_bytes());
    img[0xB0..0xB8].copy_from_slice(&0x0001_4000_0000_u64.to_le_bytes());
    img[0x104..0x108].copy_from_slice(&2_u32.to_le_bytes());
    img[0x110..0x114].copy_from_slice(&0x2000_u32.to_le_bytes());

    img[0x128..0x12D].copy_from_slice(b".text");
    img[0x130..0x134].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x134..0x138].copy_from_slice(&0x1000_u32.to_le_bytes());
    img[0x138..0x13C].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x13C..0x140].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x200..0x202].copy_from_slice(&[0x90, 0x90]); // patch target in .text

    img[0x150..0x156].copy_from_slice(b".idata");
    img[0x158..0x15C].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x15C..0x160].copy_from_slice(&0x2000_u32.to_le_bytes());
    img[0x160..0x164].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x164..0x168].copy_from_slice(&0x400_u32.to_le_bytes());

    img[0x400..0x404].copy_from_slice(&0x2040_u32.to_le_bytes());
    img[0x40C..0x410].copy_from_slice(&0x2060_u32.to_le_bytes());
    img[0x410..0x414].copy_from_slice(&0x20A0_u32.to_le_bytes());
    img[0x440..0x448].copy_from_slice(&0x2080_u64.to_le_bytes());
    img[0x460..0x46C].copy_from_slice(b"d3d12_xs.dll");
    img[0x482..0x48E].copy_from_slice(b"DispatchMesh");
    img
}

#[test]
fn boots_pe64_through_host_bridge_and_renders_frame_on_gpu() -> Result<(), String> {
    let mut pe_bytes = build_bootable_pe64();
    let vfs = VirtualFs::new(
        PathBuf::from("/mnt/game"),
        PathBuf::from("/tmp/cp-temp"),
        PathBuf::from("/tmp/cp-user"),
    );
    let mut patches = PatchRegistry::new();
    patches.register(BytePatch {
        id: "port-entry-nop",
        offset: 0x200,
        expected: &[0x90, 0x90],
        replacement: &[0xEB, 0x00],
    });
    let mut bridge = HostBridge::new(vfs, XMemArena::new(4 * 1024 * 1024), patches);
    let cache = SpirvCache::new(env::temp_dir().join("cp-boot-loop-cache"));
    let gpu = GpuEngine::new(RuntimeConfig::linux_nvidia_ada_30g(), cache)
        .map_err(|e| e.to_string())?;

    let io = IoToken::root();
    let vs = emit_fullscreen_triangle_vs();
    let ps = emit_solid_color_ps([0.2, 0.8, 0.4, 1.0]);
    let mut runtime = BootRuntime {
        io: &io,
        bridge: &mut bridge,
        gpu: &gpu,
    };
    let report = run_boot_session(&mut pe_bytes, &mut runtime, BootShaders { vs: &vs, ps: &ps })?;

    assert_eq!(
        report,
        BootReport {
            entry_point_rva: 0x1000,
            sections: 2,
            matched_hle_dlls: 1,
            iat_patched: 1,
            patches_applied: 1,
            gpu_commands: 1,
            rendered_pixels: 32 * 32,
        }
    );
    assert_eq!(&pe_bytes[0x200..0x202], &[0xEB, 0x00]);
    Ok(())
}
