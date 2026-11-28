//! Userspace W^X Win64-to-SysV ABI trampoline table (`ThunkTable`).
//!
//! Each slot emits a 39-byte x86-64 stub inside a 64-byte aligned executable slot that
//! preserves Win64 callee-saved registers (`rdi`, `rsi`), keeps 16-byte stack alignment,
//! and forwards `(thunk_id, rcx, rdx, r8, r9)` to a Rust `extern "sysv64"` dispatcher.

use crate::IoToken;
use crate::exec::{
    ANON_FD, IoError, MAP_FAILED, MAP_PRIV_ANON, PAGE_SIZE, PROT_RW, PROT_RX, mmap, mprotect,
    munmap,
};
use core::ffi::c_void;

const SLOT_SIZE: usize = 64;

/// Host callback signature invoked by every userspace Win64 trampoline slot.
#[cfg(target_arch = "x86_64")]
pub type Win64DispatchFn = extern "sysv64" fn(u64, u64, u64, u64, u64) -> u64;

/// W^X executable page holding `count` Win64 ABI trampoline stubs in userspace.
#[derive(Debug)]
pub struct ThunkTable {
    base: *mut u8,
    mapped_len: usize,
    count: usize,
}

impl ThunkTable {
    /// Allocates and protects `count` Win64 ABI trampoline stubs targeting `dispatch`.
    ///
    /// # Errors
    /// Returns [`IoError`] if `count == 0`, overflows page alignment, or OS calls fail.
    #[cfg(target_arch = "x86_64")]
    pub fn build(
        _io: &IoToken,
        count: usize,
        dispatch: Win64DispatchFn,
    ) -> Result<Self, IoError> {
        if count == 0 {
            return Err(IoError::EmptyCode);
        }
        let raw_bytes = count.checked_mul(SLOT_SIZE).ok_or(IoError::SizeOverflow)?;
        let mapped_len = align_up_page(raw_bytes).ok_or(IoError::SizeOverflow)?;

        // SAFETY: Anonymous private RW mapping of page-aligned `mapped_len` bytes.
        let raw = unsafe {
            mmap(
                core::ptr::null_mut(),
                mapped_len,
                PROT_RW,
                MAP_PRIV_ANON,
                ANON_FD,
                0,
            )
        };
        if raw == MAP_FAILED {
            return Err(IoError::MmapFailed);
        }

        let base = raw.cast::<u8>();
        let dispatch_addr = dispatch as usize as u64;
        for id in 0..count {
            let id_u32 = u32::try_from(id).map_err(|_| IoError::SizeOverflow)?;
            let stub = encode_win64_stub(id_u32, dispatch_addr);
            // SAFETY: `id * SLOT_SIZE + SLOT_SIZE <= mapped_len` within freshly mapped RW pages.
            unsafe {
                let dst = base.add(id * SLOT_SIZE);
                core::ptr::write_bytes(dst, 0xCC, SLOT_SIZE);
                core::ptr::copy_nonoverlapping(stub.as_ptr(), dst, stub.len());
            }
        }

        // SAFETY: `raw` is page-aligned and `mapped_len` matches the prior `mmap`.
        if unsafe { mprotect(raw, mapped_len, PROT_RX) } != 0 {
            // SAFETY: Roll back the mapping on `mprotect` failure.
            let _ = unsafe { munmap(raw, mapped_len) };
            return Err(IoError::MprotectFailed);
        }

        Ok(Self {
            base,
            mapped_len,
            count,
        })
    }

    /// Returns the live userspace virtual address of thunk slot `id`, or `None` if out of range.
    #[must_use]
    pub fn slot_va(&self, id: usize) -> Option<u64> {
        if id >= self.count {
            return None;
        }
        // SAFETY: `id < self.count`, so `id * SLOT_SIZE < self.mapped_len`.
        let ptr = unsafe { self.base.add(id * SLOT_SIZE) };
        Some(ptr as usize as u64)
    }

    /// Returns the total number of allocated trampoline slots.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Returns `true` if the table has zero slots.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Drop for ThunkTable {
    fn drop(&mut self) {
        // SAFETY: `self.base` and `self.mapped_len` come from a successful `mmap` in `build`.
        let _ = unsafe { munmap(self.base.cast::<c_void>(), self.mapped_len) };
    }
}

/// Encodes a 39-byte Win64-to-SysV ABI trampoline stub for `thunk_id` -> `dispatch_addr`.
#[cfg(target_arch = "x86_64")]
fn encode_win64_stub(thunk_id: u32, dispatch_addr: u64) -> [u8; 39] {
    let mut s = [0u8; 39];
    // push rdi; push rsi; sub rsp, 8 (restores 16-byte stack alignment before `call`)
    s[0..6].copy_from_slice(&[0x57, 0x56, 0x48, 0x83, 0xEC, 0x08]);
    // mov rsi, rcx; mov rcx, r8; mov r8, r9 (rdx stays in place as SysV arg2)
    s[6..15].copy_from_slice(&[0x48, 0x89, 0xCE, 0x4C, 0x89, 0xC1, 0x4D, 0x89, 0xC8]);
    // mov edi, thunk_id (zero-extended to rdi = SysV arg0)
    s[15] = 0xBF;
    s[16..20].copy_from_slice(&thunk_id.to_le_bytes());
    // movabs rax, dispatch_addr
    s[20] = 0x48;
    s[21] = 0xB8;
    s[22..30].copy_from_slice(&dispatch_addr.to_le_bytes());
    // call rax; add rsp, 8; pop rsi; pop rdi; ret
    s[30..39].copy_from_slice(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x08, 0x5E, 0x5F, 0xC3]);
    s
}

const fn align_up_page(len: usize) -> Option<usize> {
    let rem = len % PAGE_SIZE;
    if rem == 0 {
        Some(len)
    } else {
        len.checked_add(PAGE_SIZE - rem)
    }
}
