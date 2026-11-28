//! Win64 x86-64 `TEB` / `PEB` layout and RAII `GS` segment register guard (`arch_prctl`).

use crate::IoToken;
use crate::exec::IoError;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const SYS_ARCH_PRCTL: i64 = 158;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ARCH_SET_GS: i64 = 0x1001;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ARCH_GET_GS: i64 = 0x1004;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe extern "C" {
    fn syscall(num: i64, ...) -> i64;
}

/// Minimal 64-bit Windows Process Environment Block (`PEB`) layout.
#[repr(C, align(64))]
#[derive(Debug, Default)]
pub struct Win64Peb {
    /// Reserved flags (`BeingDebugged` at `+0x02`).
    pub reserved: [u8; 16],
    /// Base virtual address of the primary executable image (`+0x10`).
    pub image_base_address: u64,
    /// Padding to 64 bytes.
    pub pad: [u64; 5],
}

/// Minimal 64-bit Windows Thread Environment Block (`TEB`) with exact x86-64 offsets:
/// `gs:[0x30]` = self pointer, `gs:[0x58]` = TLS pointer array, `gs:[0x60]` = `PEB`,
/// `gs:[0x68]` = `LastErrorValue`.
#[repr(C, align(64))]
#[derive(Debug, Default)]
pub struct Win64Teb {
    /// `+0x00`: SEH exception registration list head.
    pub seh_frame: u64,
    /// `+0x08`: Stack base (high address).
    pub stack_base: u64,
    /// `+0x10`: Stack limit (low address).
    pub stack_limit: u64,
    /// `+0x18..+0x30`: `SubSystemTib` / `FiberData` / `ArbitraryUserPointer`.
    pub reserved0: [u64; 3],
    /// `+0x30`: Linear self-pointer (`NtCurrentTeb()`).
    pub self_ptr: u64,
    /// `+0x38`: Environment pointer.
    pub env_ptr: u64,
    /// `+0x40`: Process ID.
    pub process_id: u64,
    /// `+0x48`: Thread ID.
    pub thread_id: u64,
    /// `+0x50`: Active RPC handle.
    pub active_rpc: u64,
    /// `+0x58`: Pointer to array of static TLS slot pointers (`gs:[0x58]`).
    pub tls_array_ptr: u64,
    /// `+0x60`: Pointer to [`Win64Peb`] (`NtCurrentPeb()`).
    pub peb_ptr: u64,
    /// `+0x68`: Win32 `LastErrorValue`.
    pub last_error: u32,
    /// `+0x6C`: Padding to 128 bytes.
    pub pad: [u32; 5],
}

impl Win64Teb {
    /// Initializes self-pointer, `PEB` pointer, and static TLS array pointer in place.
    pub fn bind_pointers(&mut self, peb: &Win64Peb, tls_slots: &[u64]) {
        self.self_ptr = core::ptr::from_ref(self) as usize as u64;
        self.peb_ptr = core::ptr::from_ref(peb) as usize as u64;
        self.tls_array_ptr = tls_slots.as_ptr() as usize as u64;
    }
}

/// RAII guard that sets the thread's x86-64 `GS` base to a [`Win64Teb`] and restores the
/// previous host `GS` base on [`Drop`].
#[derive(Debug)]
pub struct GsGuard {
    previous_gs: u64,
}

impl GsGuard {
    /// Installs `teb` as the active x86-64 `GS` segment base on the current thread.
    ///
    /// # Errors
    /// Returns [`IoError::MprotectFailed`] if `arch_prctl` fails.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub fn install(_io: &IoToken, teb: &Win64Teb) -> Result<Self, IoError> {
        let mut previous_gs: u64 = 0;
        // SAFETY: `ARCH_GET_GS` writes the current thread's GS base into `&mut previous_gs`.
        let get_rc = unsafe { syscall(SYS_ARCH_PRCTL, ARCH_GET_GS, &raw mut previous_gs) };
        if get_rc != 0 {
            return Err(IoError::MprotectFailed);
        }
        let teb_addr = core::ptr::from_ref(teb) as usize as u64;
        // SAFETY: `teb` is valid for the lifetime of the guard and `ARCH_SET_GS` sets GS base.
        let set_rc = unsafe { syscall(SYS_ARCH_PRCTL, ARCH_SET_GS, teb_addr) };
        if set_rc != 0 {
            return Err(IoError::MprotectFailed);
        }
        Ok(Self { previous_gs })
    }
}

impl Drop for GsGuard {
    fn drop(&mut self) {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        // SAFETY: Restores the exact `GS` base saved during `GsGuard::install`.
        let _ = unsafe { syscall(SYS_ARCH_PRCTL, ARCH_SET_GS, self.previous_gs) };
    }
}
