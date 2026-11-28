//! Pure zero-`unsafe` PE64 virtual section mapper and `.reloc` (`DIR64`) engine.

use crate::pe64::{Pe64Image, PeSection};
use cp_core::ParseError;
use cp_core::bytes::{read_u16, read_u32, read_u64, slice_at};

const PAGE_ALIGN_64K: usize = 65_536;
const REL_BASED_HIGHLOW: u16 = 3;
const REL_BASED_DIR64: u16 = 10;

/// Byte range of a single PE base-relocation block inside mapped image memory.
#[derive(Debug, Clone, Copy)]
struct RelocSpan {
    start: usize,
    end: usize,
}

/// Virtual-memory image of a mapped and relocated PE64 executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedPe64 {
    /// Actual base virtual address where the image was mapped.
    pub base_va: u64,
    /// Relocated entry-point virtual address (`base_va + entry_point_rva`).
    pub entry_va: u64,
    /// Flat 64 KiB-aligned mapped image bytes starting at RVA 0.
    pub memory: Vec<u8>,
    /// Number of `IMAGE_REL_BASED_DIR64` base relocations applied.
    pub relocs_applied: usize,
}

impl MappedPe64 {
    /// Maps all PE64 sections into a 64 KiB-aligned virtual buffer at `load_base`
    /// and applies `.reloc` `DIR64` base relocations when `load_base != pe.image_base`.
    ///
    /// # Errors
    /// Returns [`ParseError`] if any section raw range exceeds `raw`.
    pub fn map(raw: &[u8], pe: &Pe64Image, load_base: u64) -> Result<Self, ParseError> {
        let image_len = compute_image_span(&pe.sections);
        let mut memory = vec![0u8; image_len];
        let header_end = pe
            .sections
            .iter()
            .filter_map(|s| usize::try_from(s.raw_offset).ok().filter(|&o| o != 0))
            .min()
            .unwrap_or(0)
            .min(raw.len())
            .min(memory.len());
        memory[..header_end].copy_from_slice(&raw[..header_end]);
        for sec in &pe.sections {
            copy_section(raw, sec, &mut memory)?;
        }
        let delta = load_base.wrapping_sub(pe.image_base);
        let relocs_applied = if delta != 0 {
            apply_relocations(pe, &mut memory, delta)
        } else {
            0
        };
        Ok(Self {
            base_va: load_base,
            entry_va: load_base.wrapping_add(u64::from(pe.entry_point_rva)),
            memory,
            relocs_applied,
        })
    }

    /// Patches every Import Address Table (`FirstThunk`) 64-bit slot in virtual memory
    /// using `resolve(dll_name, symbol_name) -> thunk_va`, returning patched slot count.
    pub fn patch_iat<F>(&mut self, pe: &Pe64Image, mut resolve: F) -> usize
    where
        F: FnMut(&str, &str) -> u64,
    {
        let mut patched = 0usize;
        for dll in &pe.imports {
            if dll.iat_rva == 0 {
                continue;
            }
            let base = usize::try_from(dll.iat_rva).unwrap_or(0);
            for (idx, sym) in dll.symbols.iter().enumerate() {
                let slot = base.saturating_add(idx.saturating_mul(8));
                if let Some(bytes) = self.memory.get_mut(slot..slot + 8) {
                    let addr = resolve(&dll.name, sym);
                    bytes.copy_from_slice(&addr.to_le_bytes());
                    patched += 1;
                }
            }
        }
        patched
    }
}

fn compute_image_span(sections: &[PeSection]) -> usize {
    let mut max_end = PAGE_ALIGN_64K;
    for sec in sections {
        let va = usize::try_from(sec.virtual_address).unwrap_or(0);
        let sz = usize::try_from(sec.virtual_size.max(sec.raw_size)).unwrap_or(0);
        max_end = max_end.max(va.saturating_add(sz));
    }
    max_end.div_ceil(PAGE_ALIGN_64K) * PAGE_ALIGN_64K
}

fn copy_section(raw: &[u8], sec: &PeSection, memory: &mut [u8]) -> Result<(), ParseError> {
    let raw_off = usize::try_from(sec.raw_offset).unwrap_or(0);
    let raw_len = usize::try_from(sec.raw_size).unwrap_or(0);
    let dst_off = usize::try_from(sec.virtual_address).unwrap_or(0);
    if raw_len == 0 {
        return Ok(());
    }
    let src = slice_at(raw, raw_off, raw_len)?;
    let dst = memory
        .get_mut(dst_off..dst_off.saturating_add(raw_len))
        .ok_or(ParseError::Malformed("section exceeds mapped image span"))?;
    dst.copy_from_slice(src);
    Ok(())
}

fn resolve_reloc_span(pe: &Pe64Image, mem_len: usize) -> Option<RelocSpan> {
    if pe.dirs.relocs.rva != 0 && pe.dirs.relocs.size != 0 {
        let start = usize::try_from(pe.dirs.relocs.rva).ok()?;
        let len = usize::try_from(pe.dirs.relocs.size).ok()?;
        return Some(RelocSpan {
            start,
            end: start.saturating_add(len).min(mem_len),
        });
    }
    let reloc = pe.sections.iter().find(|s| s.name == ".reloc")?;
    let start = usize::try_from(reloc.virtual_address).ok()?;
    let len = usize::try_from(reloc.virtual_size.min(reloc.raw_size)).ok()?;
    Some(RelocSpan {
        start,
        end: start.saturating_add(len).min(mem_len),
    })
}

fn apply_relocations(pe: &Pe64Image, memory: &mut [u8], delta: u64) -> usize {
    let Some(span) = resolve_reloc_span(pe, memory.len()) else {
        return 0;
    };
    let mut cursor = span.start;
    let mut applied = 0usize;
    while cursor + 8 <= span.end {
        let page_rva = read_u32(memory, cursor).unwrap_or(0);
        let block_size = usize::try_from(read_u32(memory, cursor + 4).unwrap_or(0)).unwrap_or(0);
        if block_size < 8 || cursor + block_size > span.end {
            break;
        }
        let block = RelocSpan {
            start: cursor + 8,
            end: cursor + block_size,
        };
        applied += apply_reloc_block(memory, block, page_rva, delta);
        cursor += block_size;
    }
    applied
}

fn apply_reloc_block(memory: &mut [u8], span: RelocSpan, page_rva: u32, delta: u64) -> usize {
    let mut pos = span.start;
    let mut count = 0usize;
    while pos + 2 <= span.end {
        let entry = read_u16(memory, pos).unwrap_or(0);
        let target = usize::try_from(page_rva).unwrap_or(0) + usize::from(entry & 0x0FFF);
        match entry >> 12 {
            REL_BASED_DIR64 => {
                if let Ok(orig) = read_u64(memory, target) {
                    let patched = orig.wrapping_add(delta);
                    memory[target..target + 8].copy_from_slice(&patched.to_le_bytes());
                    count += 1;
                }
            }
            REL_BASED_HIGHLOW => {
                if let Ok(orig) = read_u32(memory, target) {
                    let delta32 = u32::try_from(delta & 0xFFFF_FFFF).unwrap_or(0);
                    let patched = orig.wrapping_add(delta32);
                    memory[target..target + 4].copy_from_slice(&patched.to_le_bytes());
                    count += 1;
                }
            }
            _ => {}
        }
        pos += 2;
    }
    count
}
