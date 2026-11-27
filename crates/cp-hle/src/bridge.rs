//! Pure, zero-`unsafe` host execution bridge for Xbox Series HLE modules.
//!
//! Routes guest imports (`d3d12_xs`, `xmem`, `xg_xs`, `xgameruntime`, `dstorage`)
//! into pure state machines so a Proton/Linux PE loader shim stays cleanly isolated.

use crate::imports::{dispatch_d3d12_xs, dispatch_runtime, dispatch_xg_xs, dispatch_xmem};
use crate::{GpuCmd, ThinCommandList, VirtualFs, XMemArena};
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
}

impl HleLibrary {
    /// Classifies a guest DLL filename (case-insensitive) into an HLE module.
    #[must_use]
    pub fn from_dll_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        let stem = lower.strip_suffix(".dll").unwrap_or(&lower);
        match stem {
            "d3d12_xs" | "d3d12_x" => Some(Self::D3d12Xs),
            "xmem" | "kernelx" => Some(Self::XMem),
            "xg_xs" | "xg_x" => Some(Self::XgXs),
            "xgameruntime" => Some(Self::XGameRuntime),
            "dstorage_xs" | "dstorage" => Some(Self::DStorage),
            _ => None,
        }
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
            modules_bound: 5,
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
        match lib {
            HleLibrary::XMem => dispatch_xmem(&mut self.arena, symbol, arg),
            HleLibrary::D3d12Xs => {
                dispatch_d3d12_xs(&mut self.cmdlist, &mut self.frame_index, symbol, arg)
            }
            HleLibrary::XgXs => dispatch_xg_xs(symbol, arg),
            HleLibrary::XGameRuntime | HleLibrary::DStorage => dispatch_runtime(lib, symbol),
        }
    }

    /// Closes, returns, and resets all recorded GPU commands for submission to `cp-gpu`.
    #[must_use]
    pub fn take_commands(&mut self) -> Vec<GpuCmd> {
        let out = self.cmdlist.close().to_vec();
        self.cmdlist.reset();
        out
    }
}
