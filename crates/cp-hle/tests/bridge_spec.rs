//! TDD spec for the zero-`unsafe` HLE host execution bridge (`cp-hle` + `cp-patches`).

use cp_hle::{
    GpuCmd, HleLibrary, HostBridge, ImportRoute, THUNK_BASE_VA, ThunkEntry, ThunkTable, VirtualFs,
    XMemArena, classify_dll_route,
};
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
    assert_eq!(boot.modules_bound, 10);
    assert_eq!(&image[4..6], &[0xEB, 0x00]);

    assert_eq!(
        bridge.resolve_asset(r"D:\shaders\pack.bin"),
        Some(PathBuf::from("/mnt/game/shaders/pack.bin"))
    );
    assert_eq!(bridge.dispatch_import(HleLibrary::XGameRuntime, "XGameRuntimeInitialize", 0)?, 0);
    assert_eq!(bridge.dispatch_import(HleLibrary::DStorage, "DStorageCreateQueue", 0)?, 1);
    assert_eq!(bridge.dispatch_import(HleLibrary::XgXs, "Compute64KbAlignedSize", 100)?, 65_536);
    assert_eq!(bridge.dispatch_import(HleLibrary::XMem, "XMemAlloc", 128 * 1024)?, cp_hle::XMEM_BASE_VA);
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

#[test]
fn dispatches_all_17_retail_console_hle_imports() -> Result<(), String> {
    let vfs = VirtualFs::new(
        PathBuf::from("/mnt/game"),
        PathBuf::from("/tmp/cp-temp"),
        PathBuf::from("/tmp/cp-user"),
    );
    let mut bridge = HostBridge::new(vfs, XMemArena::new(4 * 1024 * 1024), PatchRegistry::new());

    let xmem_syms = [
        "XMemAlloc",
        "XMemAllocDefault",
        "XMemAllocatePhysicalPages",
        "XMemFree",
        "XMemFreeDefault",
        "XMemFreePhysicalPages",
        "XMemGetWorkingSetStatistics",
        "XMemIsToolsMemAvailable",
        "XMemMapPhysicalPages",
        "XMemMapPhysicalPagesScatter",
        "XMemTransferMemory",
        "XMemVirtualAlloc",
    ];
    for sym in xmem_syms {
        bridge.dispatch_import(HleLibrary::XMem, sym, 65_536)?;
    }

    let d3d_dev = bridge.dispatch_import(HleLibrary::D3d12Xs, "D3D12XboxCreateDevice", 0)?;
    assert_ne!(d3d_dev, 0);
    assert_eq!(
        bridge.dispatch_import(HleLibrary::D3d12Xs, "D3D12ConfigureVirtualMemoryX", 0)?,
        0
    );
    assert_eq!(
        bridge.dispatch_import(HleLibrary::D3d12Xs, "D3D12SerializeVersionedRootSignature", 0)?,
        0
    );

    let xg_comp = bridge.dispatch_import(HleLibrary::XgXs, "XGCreateTextureComputer", 0)?;
    assert_ne!(xg_comp, 0);
    assert_eq!(
        bridge.dispatch_import(HleLibrary::XgXs, "XGSuggestSwizzleMode", 0)?,
        9
    );

    // Verify all 5 extended HLE stub libraries + create/open/alloc vs query semantics.
    assert_eq!(bridge.dispatch_import(HleLibrary::XboxBvh, "BvhCreate", 0)?, 0xB000_0001);
    assert_eq!(bridge.dispatch_import(HleLibrary::ConsoleAudio, "AudioOpen", 0)?, 0xA000_0001);
    assert_eq!(bridge.dispatch_import(HleLibrary::GdkHttp, "HttpAlloc", 0)?, 0xC000_0001);
    assert_eq!(bridge.dispatch_import(HleLibrary::Upscaler, "CreateCtx", 0)?, 0xF000_0001);
    assert_eq!(bridge.dispatch_import(HleLibrary::PlatformExt, "OpenExt", 0)?, 0xE000_0001);
    assert_eq!(bridge.dispatch_import(HleLibrary::XboxBvh, "BvhQuery", 0)?, 0);
    Ok(())
}

#[test]
fn classifies_hle_proton_and_missing_dll_routes() {
    assert_eq!(
        classify_dll_route("d3d12_xs.dll"),
        ImportRoute::Hle(HleLibrary::D3d12Xs)
    );
    assert_eq!(
        classify_dll_route("api-ms-win-core-heap-l1-1-0.dll"),
        ImportRoute::Hle(HleLibrary::Win32Core)
    );
    assert_eq!(
        classify_dll_route("ext-ms-win-ntuser-window-l1-1-0.dll"),
        ImportRoute::Hle(HleLibrary::Win32Core)
    );
    assert_eq!(
        classify_dll_route("vcruntime140.dll"),
        ImportRoute::Hle(HleLibrary::Win32Core)
    );
    assert_eq!(
        classify_dll_route("msvcp140.dll"),
        ImportRoute::Hle(HleLibrary::Win32Core)
    );
    assert_eq!(
        classify_dll_route("xaudio2_9.dll"),
        ImportRoute::ProtonWin32
    );
    assert_eq!(
        classify_dll_route("MFPlat.DLL"),
        ImportRoute::ProtonWin32
    );
    assert_eq!(
        classify_dll_route("XboxBvhBuilder.dll"),
        ImportRoute::Hle(HleLibrary::XboxBvh)
    );
    assert_eq!(
        classify_dll_route("xapu.dll"),
        ImportRoute::Hle(HleLibrary::ConsoleAudio)
    );
    assert_eq!(
        classify_dll_route("libHttpClient.GDK.dll"),
        ImportRoute::Hle(HleLibrary::GdkHttp)
    );
    assert_eq!(
        classify_dll_route("xsapi_xs.dll"),
        ImportRoute::MissingXbox
    );
}

#[test]
fn thunk_table_binds_and_invokes_hle_imports_in_o1() -> Result<(), String> {
    let mut table = ThunkTable::new();
    let va_alloc = table.bind("xmem.dll", "XMemAlloc");
    let va_dev = table.bind("d3d12_xs.dll", "D3D12XboxCreateDevice");
    let va_xg = table.bind("xg_xs.dll", "XGSuggestSwizzleMode");
    let va_win32 = table.bind("kernel32.dll", "GetLastError");
    let va_skip = table.bind("unknown_vendor.dll", "MissingFn");
    assert_eq!(va_alloc, THUNK_BASE_VA);
    assert_eq!(va_dev, THUNK_BASE_VA + 16);
    assert_eq!(va_xg, THUNK_BASE_VA + 32);
    assert_eq!(va_win32, THUNK_BASE_VA + 48);
    assert_eq!(va_skip, 0);
    assert_eq!(table.entries().len(), 4);
    assert_eq!(
        table.lookup(va_alloc),
        Some(&ThunkEntry {
            va: THUNK_BASE_VA,
            lib: HleLibrary::XMem,
            symbol: String::from("XMemAlloc"),
        })
    );
    assert_eq!(table.lookup(va_dev).map(|e| e.symbol.as_str()), Some("D3D12XboxCreateDevice"));
    assert_eq!(table.lookup(va_xg).map(|e| e.symbol.as_str()), Some("XGSuggestSwizzleMode"));

    let vfs = VirtualFs::new(
        PathBuf::from("/mnt/game"),
        PathBuf::from("/tmp/cp-temp"),
        PathBuf::from("/tmp/cp-user"),
    );
    let mut bridge = HostBridge::new(vfs, XMemArena::new(4 * 1024 * 1024), PatchRegistry::new());
    assert_eq!(bridge.invoke_thunk(&table, va_alloc, 65_536)?, cp_hle::XMEM_BASE_VA);
    Ok(())
}
