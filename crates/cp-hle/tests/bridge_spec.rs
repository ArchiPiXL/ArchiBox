//! TDD spec for the zero-`unsafe` HLE host execution bridge (`cp-hle` + `cp-patches`).

use cp_hle::{GpuCmd, HleLibrary, HostBridge, VirtualFs, XMemArena};
use cp_patches::{BytePatch, PatchRegistry};
use std::path::PathBuf;

#[test]
fn host_bridge_boots_patched_image_and_dispatches_all_five_hle_modules() -> Result<(), String> {
    let vfs = VirtualFs::new(
        PathBuf::from("/mnt/game"),
        PathBuf::from("/tmp/cp-temp"),
        PathBuf::from("/tmp/cp-user"),
    );
    let arena = XMemArena::new(4 * 1024 * 1024);
    let mut patches = PatchRegistry::new();
    patches.register(BytePatch {
        id: "port-present-hook",
        offset: 4,
        expected: &[0x90, 0x90],
        replacement: &[0xEB, 0x00],
    });

    let mut bridge = HostBridge::new(vfs, arena, patches);
    let mut image = vec![0x00, 0x01, 0x02, 0x03, 0x90, 0x90, 0xCC];
    let boot = bridge.boot_image(&mut image).map_err(|e| e.to_string())?;
    assert_eq!(boot.patches_applied, 1);
    assert_eq!(boot.modules_bound, 5);
    assert_eq!(&image[4..6], &[0xEB, 0x00]);

    assert_eq!(
        bridge.resolve_asset(r"D:\shaders\pack.bin"),
        Some(PathBuf::from("/mnt/game/shaders/pack.bin"))
    );
    assert_eq!(bridge.dispatch_import(HleLibrary::XGameRuntime, "XGameRuntimeInitialize", 0)?, 0);
    assert_eq!(bridge.dispatch_import(HleLibrary::DStorage, "DStorageCreateQueue", 0)?, 1);
    assert_eq!(bridge.dispatch_import(HleLibrary::XgXs, "Compute64KbAlignedSize", 100)?, 65_536);
    assert_eq!(bridge.dispatch_import(HleLibrary::XMem, "XMemAlloc", 128 * 1024)?, 0);
    assert_eq!(bridge.dispatch_import(HleLibrary::D3d12Xs, "DispatchMesh", 4)?, 1);

    assert_eq!(
        bridge.take_commands(),
        vec![GpuCmd::DispatchMesh([4, 1, 1])]
    );
    assert_eq!(HleLibrary::from_dll_name("D3D12_XS.DLL"), Some(HleLibrary::D3d12Xs));
    assert_eq!(HleLibrary::from_dll_name("xgameruntime.dll"), Some(HleLibrary::XGameRuntime));
    assert_eq!(HleLibrary::from_dll_name("unknown.dll"), None);
    Ok(())
}
