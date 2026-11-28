//! AMD Zen 2 `clzero` (`0F 01 FC`) decoder and Linux x86-64 `SIGILL` trap emulator.

use crate::IoToken;
use crate::exec::IoError;
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering};

const CACHE_LINE_BYTES: usize = 64;
static CLZERO_TRAPS: AtomicU64 = AtomicU64::new(0);

/// Decodes an AMD `clzero` instruction (`[67] [40..4F] 0F 01 FC`) at `code[0..]`
/// and returns its byte length (`3..=5`), or `None` if not `clzero`.
#[must_use]
pub fn decode_clzero_len(code: &[u8]) -> Option<usize> {
    let mut i = 0usize;
    if code.get(i).copied() == Some(0x67) {
        i += 1;
    }
    if let Some(&b) = code.get(i)
        && (0x40..=0x4F).contains(&b)
    {
        i += 1;
    }
    if code.get(i..i + 3) == Some(&[0x0F, 0x01, 0xFC]) {
        Some(i + 3)
    } else {
        None
    }
}

/// Returns the number of `clzero` instructions emulated via `SIGILL` since startup.
#[must_use]
pub fn clzero_trap_count() -> u64 {
    CLZERO_TRAPS.load(Ordering::Relaxed)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux_sigill {
    use super::{CACHE_LINE_BYTES, CLZERO_TRAPS, IoError, IoToken, c_void, decode_clzero_len};
    use core::sync::atomic::Ordering;

    const SIGILL: i32 = 4;
    const SA_SIGINFO: u64 = 0x0000_0004;
    const SA_RESTORER: u64 = 0x0400_0000;
    const REG_RAX: usize = 13;
    const REG_RIP: usize = 16;

    #[repr(C)]
    struct SigAction {
        handler: usize,
        flags: u64,
        restorer: usize,
        mask: [u64; 16],
    }

    #[repr(C)]
    struct MContext {
        gregs: [u64; 23],
    }

    #[repr(C)]
    struct UContext {
        flags: u64,
        link: *mut c_void,
        stack: [u64; 3],
        mcontext: MContext,
    }

    unsafe extern "C" {
        fn sigaction(signum: i32, act: *const SigAction, oldact: *mut SigAction) -> i32;
    }

    extern "C" fn sigill_handler(_sig: i32, _info: *mut c_void, uctx: *mut c_void) {
        if uctx.is_null() {
            return;
        }
        // SAFETY: Kernel passes a valid `ucontext_t` pointer for `SA_SIGINFO` handlers.
        let ctx = unsafe { &mut *uctx.cast::<UContext>() };
        let Ok(rip) = usize::try_from(ctx.mcontext.gregs[REG_RIP]) else {
            return;
        };
        // SAFETY: `rip` points to the faulting executable instruction bytes.
        let insn = unsafe { core::slice::from_raw_parts(rip as *const u8, 5) };
        if let Some(len) = decode_clzero_len(insn) {
            let Ok(rax) = usize::try_from(ctx.mcontext.gregs[REG_RAX]) else {
                return;
            };
            let line_addr = rax & !(CACHE_LINE_BYTES - 1);
            // SAFETY: Guest executed `clzero` targeting a writable 64-byte aligned cache line.
            unsafe {
                core::ptr::write_bytes(line_addr as *mut u8, 0, CACHE_LINE_BYTES);
            }
            ctx.mcontext.gregs[REG_RIP] = (rip + len) as u64;
            CLZERO_TRAPS.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Installs the `SIGILL` trap handler that emulates AMD `clzero` on non-AMD x86-64 CPUs.
    ///
    /// # Errors
    /// Returns [`IoError::MprotectFailed`] if `sigaction(SIGILL)` fails.
    pub fn install_clzero_handler(_io: &IoToken) -> Result<(), IoError> {
        let act = SigAction {
            handler: sigill_handler as *const () as usize,
            flags: SA_SIGINFO & !SA_RESTORER,
            restorer: 0,
            mask: [0u64; 16],
        };
        // SAFETY: Valid `SigAction` struct passed to POSIX `sigaction`.
        if unsafe { sigaction(SIGILL, &raw const act, core::ptr::null_mut()) } != 0 {
            return Err(IoError::MprotectFailed);
        }
        Ok(())
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use linux_sigill::install_clzero_handler;
