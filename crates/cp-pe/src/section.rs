//! PE64 section header descriptor and RVA-to-file-offset translation helpers.

const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

/// Single section entry from a PE64 section table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeSection {
    /// UTF-8 section name (up to 8 bytes, NUL-trimmed).
    pub name: String,
    /// Relative virtual address when mapped in memory.
    pub virtual_address: u32,
    /// Size in memory.
    pub virtual_size: u32,
    /// Byte offset inside the raw file.
    pub raw_offset: u32,
    /// Byte size inside the raw file.
    pub raw_size: u32,
    /// Section `Characteristics` bitmask (read/write/execute flags).
    pub characteristics: u32,
}

impl PeSection {
    /// Returns `true` if `IMAGE_SCN_MEM_READ` is set.
    #[must_use]
    pub const fn is_readable(&self) -> bool {
        (self.characteristics & IMAGE_SCN_MEM_READ) != 0
    }

    /// Returns `true` if `IMAGE_SCN_MEM_WRITE` is set.
    #[must_use]
    pub const fn is_writable(&self) -> bool {
        (self.characteristics & IMAGE_SCN_MEM_WRITE) != 0
    }

    /// Returns `true` if `IMAGE_SCN_MEM_EXECUTE` is set.
    #[must_use]
    pub const fn is_executable(&self) -> bool {
        (self.characteristics & IMAGE_SCN_MEM_EXECUTE) != 0
    }
}

/// Translates a relative virtual address (`rva`) to a file byte offset across `sections`.
#[must_use]
pub fn rva_to_file_offset(sections: &[PeSection], rva: u32) -> Option<usize> {
    for sec in sections {
        if let Some(rel) = rva.checked_sub(sec.virtual_address)
            && rel < sec.raw_size
        {
            return usize::try_from(sec.raw_offset.checked_add(rel)?).ok();
        }
    }
    None
}

/// Reads a NUL-terminated UTF-8 string located at `rva` inside raw PE bytes.
#[must_use]
pub fn read_cstr_rva(data: &[u8], sections: &[PeSection], rva: u32) -> Option<String> {
    let start = rva_to_file_offset(sections, rva)?;
    let tail = data.get(start..)?;
    let len = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
    Some(String::from_utf8_lossy(&tail[..len]).into_owned())
}
