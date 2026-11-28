//! Live OS-mapped PE64 virtual image with per-section W^X `mprotect` protections.

use crate::IoToken;
use crate::exec::{
    ANON_FD, IoError, MAP_FAILED, MAP_PRIV_ANON, PAGE_SIZE, PROT_NONE, PROT_READ, PROT_RW, PROT_RWX,
    PROT_RX, mmap, mprotect, munmap,
};
use core::ffi::c_void;
use cp_pe::{MappedPe64, Pe64Image, PeSection};

const ALIGN_64K: usize = 65_536;

/// Live OS-mapped PE64 image backed by anonymous `mmap` pages with per-section W^X permissions.
#[derive(Debug)]
pub struct LiveImage {
    base: *mut u8,
    mapped_len: usize,
    entry_rva: usize,
    relocs_applied: usize,
}

impl LiveImage {
    /// Maps a parsed PE64 image into live OS RW pages, applying all base relocations against
    /// the real OS base address. Call [`Self::patch_iat`] and [`Self::protect_sections`] before
    /// executing guest code.
    ///
    /// # Errors
    /// Returns [`IoError`] if the image layout is invalid or OS `mmap` fails.
    pub fn map_rw(_io: &IoToken, raw: &[u8], pe: &Pe64Image) -> Result<Self, IoError> {
        let mapped_len = compute_image_span(&pe.sections);
        // SAFETY: Anonymous private RW mapping of page-aligned `mapped_len` bytes.
        let raw_ptr = unsafe {
            mmap(
                core::ptr::null_mut(),
                mapped_len,
                PROT_RW,
                MAP_PRIV_ANON,
                ANON_FD,
                0,
            )
        };
        if raw_ptr == MAP_FAILED {
            return Err(IoError::MmapFailed);
        }

        let base = raw_ptr.cast::<u8>();
        let base_va = base as usize as u64;
        let Ok(staged) = MappedPe64::map(raw, pe, base_va) else {
            // SAFETY: Roll back the mapping if staging fails.
            let _ = unsafe { munmap(raw_ptr, mapped_len) };
            return Err(IoError::InvalidImage);
        };
        if staged.memory.len() > mapped_len {
            // SAFETY: Roll back the mapping if staged image exceeds allocation.
            let _ = unsafe { munmap(raw_ptr, mapped_len) };
            return Err(IoError::SizeOverflow);
        }

        // SAFETY: `base` owns `mapped_len >= staged.memory.len()` writable OS bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(staged.memory.as_ptr(), base, staged.memory.len());
        }

        let entry_rva = usize::try_from(pe.entry_point_rva).map_err(|_| IoError::OutOfBounds)?;
        Ok(Self {
            base,
            mapped_len,
            entry_rva,
            relocs_applied: staged.relocs_applied,
        })
    }

    /// Patches every Import Address Table (`FirstThunk`) 64-bit slot in live mapped memory
    /// while pages are writable, returning the number of patched slots.
    pub fn patch_iat<F>(&mut self, pe: &Pe64Image, mut resolve: F) -> usize
    where
        F: FnMut(&str, &str) -> u64,
    {
        let mut patched = 0usize;
        for dll in &pe.imports {
            if dll.iat_rva == 0 {
                continue;
            }
            let Ok(base_off) = usize::try_from(dll.iat_rva) else {
                continue;
            };
            for (idx, sym) in dll.symbols.iter().enumerate() {
                let slot = base_off.saturating_add(idx.saturating_mul(8));
                if slot.saturating_add(8) <= self.mapped_len {
                    let addr = resolve(&dll.name, sym).to_le_bytes();
                    // SAFETY: `slot..slot+8` is within the live RW mapping owned by `self`.
                    unsafe {
                        core::ptr::copy_nonoverlapping(addr.as_ptr(), self.base.add(slot), 8);
                    }
                    patched += 1;
                }
            }
        }
        patched
    }

    /// Applies per-section W^X OS page protections (`RX`, `R`, `RW`) from `pe.sections`.
    ///
    /// # Errors
    /// Returns [`IoError::MprotectFailed`] if any `mprotect` syscall fails.
    pub fn protect_sections(&mut self, pe: &Pe64Image) -> Result<(), IoError> {
        let header_len = PAGE_SIZE.min(self.mapped_len);
        // SAFETY: Page-aligned header page within `self.mapped_len`.
        if unsafe { mprotect(self.base.cast::<c_void>(), header_len, PROT_READ) } != 0 {
            return Err(IoError::MprotectFailed);
        }
        for sec in &pe.sections {
            let start = usize::try_from(sec.virtual_address).unwrap_or(0) & !(PAGE_SIZE - 1);
            let raw_span = usize::try_from(sec.virtual_size.max(sec.raw_size)).unwrap_or(0);
            if raw_span == 0 || start >= self.mapped_len {
                continue;
            }
            let len = align_up_page(raw_span).min(self.mapped_len - start);
            let prot = section_prot(sec);
            // SAFETY: `self.base.add(start)` is page-aligned and `start + len <= self.mapped_len`.
            let rc = unsafe { mprotect(self.base.add(start).cast::<c_void>(), len, prot) };
            if rc != 0 {
                return Err(IoError::MprotectFailed);
            }
        }
        Ok(())
    }

    /// Returns the real OS virtual base address where this PE64 image is mapped.
    #[must_use]
    pub fn base_va(&self) -> u64 {
        self.base as usize as u64
    }

    /// Returns the relocated entry-point virtual address.
    #[must_use]
    pub fn entry_va(&self) -> u64 {
        self.base_va().wrapping_add(self.entry_rva as u64)
    }

    /// Returns the number of base relocations applied during mapping.
    #[must_use]
    pub const fn relocs_applied(&self) -> usize {
        self.relocs_applied
    }

    /// Reads a little-endian `u64` from mapped image memory at `rva`.
    #[must_use]
    pub fn read_u64(&self, rva: usize) -> Option<u64> {
        if rva.checked_add(8)? > self.mapped_len {
            return None;
        }
        let mut bytes = [0u8; 8];
        // SAFETY: `rva..rva+8` is within the live readable mapping owned by `self`.
        unsafe {
            core::ptr::copy_nonoverlapping(self.base.add(rva), bytes.as_mut_ptr(), 8);
        }
        Some(u64::from_le_bytes(bytes))
    }

    /// Executes the mapped PE64 entry point natively on x86-64 using the Win64 ABI (`rcx -> rax`).
    ///
    /// # Errors
    /// Returns [`IoError::OutOfBounds`] if `entry_rva >= mapped_len`.
    #[cfg(target_arch = "x86_64")]
    pub fn call_entry_win64_u64(&self, _io: &IoToken, arg0: u64) -> Result<u64, IoError> {
        if self.entry_rva >= self.mapped_len {
            return Err(IoError::OutOfBounds);
        }
        // SAFETY: `entry_rva < mapped_len` and caller applied section RX protections.
        let entry_ptr = unsafe { self.base.add(self.entry_rva) };
        // SAFETY: `entry_ptr` points to valid RX-protected Win64 x86-64 machine code.
        let entry: extern "win64" fn(u64) -> u64 = unsafe { core::mem::transmute(entry_ptr) };
        Ok(entry(arg0))
    }
}

impl Drop for LiveImage {
    fn drop(&mut self) {
        // SAFETY: `self.base` and `self.mapped_len` come from a successful `mmap` in `map_rw`.
        let _ = unsafe { munmap(self.base.cast::<c_void>(), self.mapped_len) };
    }
}

const fn section_prot(sec: &PeSection) -> i32 {
    match (sec.is_readable(), sec.is_writable(), sec.is_executable()) {
        (_, true, true) => PROT_RWX,
        (_, false, true) => PROT_RX,
        (_, true, false) => PROT_RW,
        (true, false, false) => PROT_READ,
        (false, false, false) => PROT_NONE,
    }
}

fn compute_image_span(sections: &[PeSection]) -> usize {
    let mut max_end = ALIGN_64K;
    for sec in sections {
        let va = usize::try_from(sec.virtual_address).unwrap_or(0);
        let sz = usize::try_from(sec.virtual_size.max(sec.raw_size)).unwrap_or(0);
        max_end = max_end.max(va.saturating_add(sz));
    }
    max_end.div_ceil(ALIGN_64K) * ALIGN_64K
}

const fn align_up_page(len: usize) -> usize {
    len.div_ceil(PAGE_SIZE) * PAGE_SIZE
}
