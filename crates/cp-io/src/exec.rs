//! W^X executable memory pages (`mmap` + `mprotect`) and Win64 ABI invocation.

use crate::IoToken;
use core::ffi::c_void;
use core::fmt;

pub(crate) const PAGE_SIZE: usize = 4096;
pub(crate) const PROT_NONE: i32 = 0x0;
pub(crate) const PROT_READ: i32 = 0x1;
pub(crate) const PROT_RW: i32 = 0x3;
pub(crate) const PROT_RX: i32 = 0x5;
pub(crate) const PROT_RWX: i32 = 0x7;
pub(crate) const MAP_PRIV_ANON: i32 = 0x22;
pub(crate) const ANON_FD: i32 = 0xFFFF_FFFF_u32.cast_signed();
pub(crate) const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

unsafe extern "C" {
    pub(crate) fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: isize,
    ) -> *mut c_void;
    pub(crate) fn mprotect(addr: *mut c_void, length: usize, prot: i32) -> i32;
    pub(crate) fn munmap(addr: *mut c_void, length: usize) -> i32;
}

/// Errors returned by the `cp-io` OS execution boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoError {
    /// Attempted to map an empty machine-code buffer.
    EmptyCode,
    /// Mapping length overflowed page alignment.
    SizeOverflow,
    /// OS `mmap` call failed.
    MmapFailed,
    /// OS `mprotect` transition to target permissions failed.
    MprotectFailed,
    /// PE64 image could not be mapped into virtual memory.
    InvalidImage,
    /// Requested RVA or offset is out of bounds for the mapped image.
    OutOfBounds,
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCode => f.write_str("cannot map empty machine-code buffer"),
            Self::SizeOverflow => f.write_str("executable page size overflow"),
            Self::MmapFailed => f.write_str("OS mmap(RW) failed"),
            Self::MprotectFailed => f.write_str("OS mprotect failed"),
            Self::InvalidImage => f.write_str("PE64 image layout is invalid"),
            Self::OutOfBounds => f.write_str("offset out of mapped image bounds"),
        }
    }
}

impl std::error::Error for IoError {}

/// RAII W^X executable memory region backed by anonymous OS pages.
#[derive(Debug)]
pub struct ExecPage {
    ptr: *mut u8,
    mapped_len: usize,
    code_len: usize,
}

impl ExecPage {
    /// Maps `code` into private RW pages, copies bytes, and flips permissions to RX (W^X).
    ///
    /// # Errors
    /// Returns [`IoError`] if `code` is empty, overflows page alignment, or OS calls fail.
    pub fn from_code(_io: &IoToken, code: &[u8]) -> Result<Self, IoError> {
        if code.is_empty() {
            return Err(IoError::EmptyCode);
        }
        let mapped_len = align_up_page(code.len()).ok_or(IoError::SizeOverflow)?;

        // SAFETY: Anonymous private RW mapping with valid page-aligned length; fd=-1, offset=0.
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

        let ptr = raw.cast::<u8>();
        // SAFETY: `ptr` points to `mapped_len >= code.len()` freshly mapped writable bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(code.as_ptr(), ptr, code.len());
        }

        // SAFETY: `ptr` is page-aligned and `mapped_len` matches the prior `mmap` call.
        let rc = unsafe { mprotect(raw, mapped_len, PROT_RX) };
        if rc != 0 {
            // SAFETY: Roll back the mapping on `mprotect` failure.
            let _ = unsafe { munmap(raw, mapped_len) };
            return Err(IoError::MprotectFailed);
        }

        Ok(Self {
            ptr,
            mapped_len,
            code_len: code.len(),
        })
    }

    /// Returns the number of machine-code bytes copied into the page.
    #[must_use]
    pub const fn code_len(&self) -> usize {
        self.code_len
    }

    /// Returns the total OS-mapped page length in bytes.
    #[must_use]
    pub const fn mapped_len(&self) -> usize {
        self.mapped_len
    }

    /// Invokes the mapped entry point using the x86-64 `win64` ABI (`rcx -> rax`).
    #[cfg(target_arch = "x86_64")]
    #[must_use]
    pub fn call_win64_u64(&self, _io: &IoToken, arg0: u64) -> u64 {
        // SAFETY: `self.ptr` points to valid RX-protected x86-64 machine code owned by `self`.
        let entry: extern "win64" fn(u64) -> u64 = unsafe { core::mem::transmute(self.ptr) };
        entry(arg0)
    }
}

impl Drop for ExecPage {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` and `self.mapped_len` originate from a successful `mmap` in `from_code`.
        let _ = unsafe { munmap(self.ptr.cast::<c_void>(), self.mapped_len) };
    }
}

const fn align_up_page(len: usize) -> Option<usize> {
    let rem = len % PAGE_SIZE;
    if rem == 0 {
        Some(len)
    } else {
        len.checked_add(PAGE_SIZE - rem)
    }
}
