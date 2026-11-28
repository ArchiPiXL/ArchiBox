//! Tests for `Win32Core` DLL resolution and Win64 multi-arg HLE dispatch (`HLE-01`, `HLE-02`).

use cp_hle::{HleLibrary, HostBridge, VirtualFs, Win64Args, XMemArena};
use cp_patches::PatchRegistry;
use std::path::PathBuf;

#[test]
fn classifies_win32_and_api_set_dlls_as_win32_core() {
    assert_eq!(
        HleLibrary::from_dll_name("KERNEL32.dll"),
        Some(HleLibrary::Win32Core)
    );
    assert_eq!(
        HleLibrary::from_dll_name("ntdll.dll"),
        Some(HleLibrary::Win32Core)
    );
    assert_eq!(
        HleLibrary::from_dll_name("api-ms-win-core-synch-l1-2-0.dll"),
        Some(HleLibrary::Win32Core)
    );
    assert_eq!(
        HleLibrary::from_dll_name("ext-ms-win-gaming-tcui-l1-1-0.dll"),
        Some(HleLibrary::Win32Core)
    );
    assert_eq!(HleLibrary::from_dll_name("unknown_vendor.dll"), None);
}

fn make_bridge() -> HostBridge {
    HostBridge::new(
        VirtualFs::new(
            PathBuf::from("/tmp"),
            PathBuf::from("/tmp"),
            PathBuf::from("/tmp"),
        ),
        XMemArena::new(64 * 1024 * 1024),
        PatchRegistry::new(),
    )
}

#[test]
fn dispatches_win64_last_error_and_qpc() -> Result<(), Box<dyn std::error::Error>> {
    let mut bridge = make_bridge();
    let set_args = Win64Args {
        rcx: 0x0000_0057,
        ..Win64Args::default()
    };
    assert_eq!(
        bridge.dispatch_win64(HleLibrary::Win32Core, "SetLastError", set_args)?,
        0
    );
    assert_eq!(
        bridge.dispatch_win64(HleLibrary::Win32Core, "GetLastError", Win64Args::default())?,
        0x57
    );
    assert_eq!(
        bridge.dispatch_win64(
            HleLibrary::Win32Core,
            "GetCurrentThreadId",
            Win64Args::default()
        )?,
        1
    );
    let t1 = bridge.dispatch_win64(
        HleLibrary::Win32Core,
        "QueryPerformanceCounter",
        Win64Args::default(),
    )?;
    let t2 = bridge.dispatch_win64(
        HleLibrary::Win32Core,
        "QueryPerformanceCounter",
        Win64Args::default(),
    )?;
    assert!(t2 > t1);
    assert!(
        bridge
            .dispatch_win64(
                HleLibrary::Win32Core,
                "NonExistentWin32Api",
                Win64Args::default()
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn dispatches_win64_tls_slots() -> Result<(), Box<dyn std::error::Error>> {
    let mut bridge = make_bridge();
    let slot = bridge.dispatch_win64(HleLibrary::Win32Core, "TlsAlloc", Win64Args::default())?;
    assert_eq!(slot, 0);
    let tls_set = Win64Args {
        rcx: slot,
        rdx: 0x1234_5678_9ABC_DEF0,
        ..Win64Args::default()
    };
    assert_eq!(
        bridge.dispatch_win64(HleLibrary::Win32Core, "TlsSetValue", tls_set)?,
        1
    );
    let tls_get = Win64Args {
        rcx: slot,
        ..Win64Args::default()
    };
    assert_eq!(
        bridge.dispatch_win64(HleLibrary::Win32Core, "TlsGetValue", tls_get)?,
        0x1234_5678_9ABC_DEF0
    );
    assert_eq!(
        bridge.dispatch_win64(HleLibrary::Win32Core, "TlsFree", tls_get)?,
        1
    );
    Ok(())
}
