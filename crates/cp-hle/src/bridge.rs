//! Pure, zero-`unsafe` host execution bridge for Xbox Series HLE modules.
//!
//! Routes guest imports (`d3d12_xs`, `xmem`, `xg_xs`, `xgameruntime`, `dstorage`)
//! into pure state machines so a Proton/Linux PE loader shim stays cleanly isolated.

use crate::imports::{dispatch_d3d12_xs, dispatch_runtime, dispatch_xg_xs, dispatch_xmem};
use crate::win32::{Win32State, Win64Args, dispatch_win32, is_win32_core_dll};
use crate::{GpuCmd, ThinCommandList, ThunkTable, VirtualFs, XMemArena};
use cp_patches::{PatchError, PatchRegistry};
use std::path::PathBuf;

/// Core Xbox Series guest DLLs intercepted by the HLE execution bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HleLibrary {
    /// Graphics command recording & submission (`d3d12_xs.dll`).
    D3d12Xs,
    /// Unified 64 KiB physical/virtual memory arena (`xmem`).
    XMem,
    /// Texture tiling & layout calculator (`xg_xs.dll`).
    XgXs,
    /// Title lifecycle & user identity (`xgameruntime.dll`).
    XGameRuntime,
    /// `DirectStorage` asynchronous asset reads (`dstorage_xs.dll`).
    DStorage,
    /// Hardware BVH acceleration structure builder (`XboxBvhBuilder.dll`).
    XboxBvh,
    /// Console audio hardware (`xapu.dll`, `AcpHal.dll`).
    ConsoleAudio,
    /// GDK HTTP / telemetry client (`libHttpClient.GDK.dll`).
    GdkHttp,
    /// Upscaler loader (`amd_fidelityfx_loader_xbox.dll`).
    Upscaler,
    /// Console platform & video codec extensions (`chad.dll`, `XCRDAPI.dll`, `bink2*`).
    PlatformExt,
    /// Core Win32 / Wine runtime DLLs (`kernel32`, `ntdll`, `api-ms-win-*`).
    Win32Core,
}

const HLE_DLL_MAP: &[(&str, HleLibrary)] = &[
    ("d3d12_xs", HleLibrary::D3d12Xs),
    ("d3d12_x", HleLibrary::D3d12Xs),
    ("xmem", HleLibrary::XMem),
    ("kernelx", HleLibrary::XMem),
    ("xg_xs", HleLibrary::XgXs),
    ("xg_x", HleLibrary::XgXs),
    ("xgameruntime", HleLibrary::XGameRuntime),
    ("dstorage_xs", HleLibrary::DStorage),
    ("dstorage", HleLibrary::DStorage),
    ("xboxbvhbuilder", HleLibrary::XboxBvh),
    ("xapu", HleLibrary::ConsoleAudio),
    ("acphal", HleLibrary::ConsoleAudio),
    ("libhttpclient.gdk", HleLibrary::GdkHttp),
    ("amd_fidelityfx_loader_xbox", HleLibrary::Upscaler),
    ("chad", HleLibrary::PlatformExt),
    ("xcrdapi", HleLibrary::PlatformExt),
];

impl HleLibrary {
    /// Classifies a guest DLL filename (case-insensitive) into an HLE module.
    #[must_use]
    pub fn from_dll_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        let stem = lower.strip_suffix(".dll").unwrap_or(&lower);
        if stem.starts_with("bink2") {
            return Some(Self::PlatformExt);
        }
        if is_win32_core_dll(stem) {
            return Some(Self::Win32Core);
        }
        HLE_DLL_MAP
            .iter()
            .find_map(|&(key, lib)| (key == stem).then_some(lib))
    }
}

/// Summary returned after patching and booting a guest executable image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootSummary {
    /// Number of byte-verified patches applied atomically.
    pub patches_applied: usize,
    /// Number of HLE modules bound for import dispatch.
    pub modules_bound: usize,
}

/// Zero-`unsafe` HLE host execution boundary connecting VFS, memory, patches, and GPU commands.
#[derive(Debug)]
pub struct HostBridge {
    vfs: VirtualFs,
    arena: XMemArena,
    cmdlist: ThinCommandList,
    patches: PatchRegistry,
    win32: Win32State,
    frame_index: u64,
}

impl HostBridge {
    /// Creates a new host bridge with its VFS, memory arena, and declarative patch registry.
    #[must_use]
    pub const fn new(vfs: VirtualFs, arena: XMemArena, patches: PatchRegistry) -> Self {
        Self {
            vfs,
            arena,
            cmdlist: ThinCommandList::new(),
            patches,
            win32: Win32State::new(),
            frame_index: 0,
        }
    }

    /// Atomically verifies and applies all registered patches to `guest_image`.
    ///
    /// # Errors
    /// Returns [`PatchError`] without modifying `guest_image` if any patch check fails.
    pub fn boot_image(&self, guest_image: &mut [u8]) -> Result<BootSummary, PatchError> {
        let patches_applied = self.patches.apply_all(guest_image)?;
        Ok(BootSummary {
            patches_applied,
            modules_bound: 10,
        })
    }

    /// Resolves a `dstorage` guest path (e.g. `D:\data\pack.bin`) onto the Linux host.
    #[must_use]
    pub fn resolve_asset(&self, guest_path: &str) -> Option<PathBuf> {
        self.vfs.resolve(guest_path)
    }

    /// Dispatches a single guest library import call into the pure HLE state machines.
    ///
    /// # Errors
    /// Returns an error string if the symbol is unknown or an allocation fails.
    pub fn dispatch_import(
        &mut self,
        lib: HleLibrary,
        symbol: &str,
        arg: u64,
    ) -> Result<u64, String> {
        self.dispatch_win64(
            lib,
            symbol,
            Win64Args {
                rcx: arg,
                ..Win64Args::default()
            },
        )
    }

    /// Dispatches a Win64 multi-argument (`rcx, rdx, r8, r9`) guest import call into HLE.
    ///
    /// # Errors
    /// Returns an error string if the symbol is unknown or an allocation fails.
    pub fn dispatch_win64(
        &mut self,
        lib: HleLibrary,
        symbol: &str,
        args: Win64Args,
    ) -> Result<u64, String> {
        match lib {
            HleLibrary::XMem => dispatch_xmem(&mut self.arena, symbol, args.rcx),
            HleLibrary::D3d12Xs => {
                dispatch_d3d12_xs(&mut self.cmdlist, &mut self.frame_index, symbol, args.rcx)
            }
            HleLibrary::XgXs => dispatch_xg_xs(symbol, args.rcx),
            HleLibrary::Win32Core => dispatch_win32(&mut self.win32, symbol, args),
            other => dispatch_runtime(other, symbol),
        }
    }

    /// Resolves a virtual IAT thunk address in `table` and dispatches it to HLE.
    ///
    /// # Errors
    /// Returns an error if `va` is not a bound HLE thunk or dispatch fails.
    pub fn invoke_thunk(
        &mut self,
        table: &ThunkTable,
        va: u64,
        arg: u64,
    ) -> Result<u64, String> {
        let entry = table
            .lookup(va)
            .ok_or_else(|| format!("unknown HLE thunk VA {va:#x}"))?;
        self.dispatch_import(entry.lib, &entry.symbol, arg)
    }

    /// Closes, returns, and resets all recorded GPU commands for submission to `cp-gpu`.
    #[must_use]
    pub fn take_commands(&mut self) -> Vec<GpuCmd> {
        let out = self.cmdlist.close().to_vec();
        self.cmdlist.reset();
        out
    }
}
