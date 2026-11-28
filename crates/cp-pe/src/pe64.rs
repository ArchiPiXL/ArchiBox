//! Pure zero-panic PE64 (`PE32+` AMD64) executable header, section, and import parser.

use cp_core::ParseError;
use cp_core::bytes::{read_u16, read_u32, read_u64, slice_at};

const DOS_MAGIC: u16 = 0x5A4D; // "MZ"
const PE_SIG: u32 = 0x0000_4550; // "PE\0\0"
const MACHINE_AMD64: u16 = 0x8664;
const PE32_PLUS_MAGIC: u16 = 0x020B;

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
}

/// Imported DLL name and its resolved function symbol names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDll {
    /// Imported library name (e.g. `"d3d12_xs.dll"`).
    pub name: String,
    /// Relative virtual address of the Import Address Table (`FirstThunk`).
    pub iat_rva: u32,
    /// Imported symbol names (or `"#ordinal"` for ordinal-only imports).
    pub symbols: Vec<String>,
}

/// Parsed PE64 (`PE32+`) executable metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pe64Image {
    /// Entry-point RVA (`AddressOfEntryPoint`).
    pub entry_point_rva: u32,
    /// Preferred 64-bit load address (`ImageBase`).
    pub image_base: u64,
    /// Section headers in file order.
    pub sections: Vec<PeSection>,
    /// Parsed DLL import table entries.
    pub imports: Vec<ImportDll>,
}

impl Pe64Image {
    /// Parses a PE64 (`PE32+` AMD64) executable from raw file bytes.
    ///
    /// # Errors
    /// Returns [`ParseError`] if headers are truncated or invalid.
    pub fn parse(data: &[u8]) -> Result<Self, ParseError> {
        let pe_off = parse_dos_header(data)?;
        let (num_sections, opt_size, opt_off) = parse_coff_header(data, pe_off)?;
        let (entry_point_rva, image_base, import_rva) =
            parse_optional_header(data, opt_off, opt_size)?;
        let sec_off = opt_off + usize::from(opt_size);
        let sections = parse_sections(data, sec_off, num_sections)?;
        let imports = if import_rva != 0 {
            parse_imports(data, &sections, import_rva)
        } else {
            Vec::new()
        };
        Ok(Self {
            entry_point_rva,
            image_base,
            sections,
            imports,
        })
    }

    /// Translates a relative virtual address (`rva`) to a file byte offset.
    #[must_use]
    pub fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        rva_to_file_offset(&self.sections, rva)
    }
}

fn parse_dos_header(data: &[u8]) -> Result<usize, ParseError> {
    if read_u16(data, 0)? != DOS_MAGIC {
        return Err(ParseError::BadMagic { expected: "MZ" });
    }
    let pe_off = usize::try_from(read_u32(data, 0x3C)?).unwrap_or(0);
    if read_u32(data, pe_off)? != PE_SIG {
        return Err(ParseError::BadMagic { expected: "PE\\0\\0" });
    }
    Ok(pe_off)
}

fn parse_coff_header(data: &[u8], pe_off: usize) -> Result<(u16, u16, usize), ParseError> {
    let coff_off = pe_off + 4;
    let slice = slice_at(data, coff_off, 20)?;
    if read_u16(slice, 0)? != MACHINE_AMD64 {
        return Err(ParseError::BadMagic {
            expected: "AMD64 (0x8664)",
        });
    }
    let num_sections = read_u16(slice, 2)?;
    let opt_size = read_u16(slice, 16)?;
    Ok((num_sections, opt_size, coff_off + 20))
}

fn parse_optional_header(
    data: &[u8],
    opt_off: usize,
    opt_size: u16,
) -> Result<(u32, u64, u32), ParseError> {
    let slice = slice_at(data, opt_off, usize::from(opt_size))?;
    if read_u16(slice, 0)? != PE32_PLUS_MAGIC {
        return Err(ParseError::BadMagic {
            expected: "PE32+ (0x020B)",
        });
    }
    let entry_rva = read_u32(slice, 16)?;
    let image_base = read_u64(slice, 24)?;
    let num_dirs = read_u32(slice, 108).unwrap_or(0);
    let import_rva = if num_dirs >= 2 && slice.len() >= 124 {
        read_u32(slice, 120).unwrap_or(0)
    } else {
        0
    };
    Ok((entry_rva, image_base, import_rva))
}

fn parse_sections(data: &[u8], start: usize, count: u16) -> Result<Vec<PeSection>, ParseError> {
    let mut sections = Vec::with_capacity(usize::from(count));
    for i in 0..usize::from(count) {
        let s = slice_at(data, start + i * 40, 40)?;
        let name_end = s[..8].iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&s[..name_end]).into_owned();
        sections.push(PeSection {
            name,
            virtual_size: read_u32(s, 8)?,
            virtual_address: read_u32(s, 12)?,
            raw_size: read_u32(s, 16)?,
            raw_offset: read_u32(s, 20)?,
        });
    }
    Ok(sections)
}

fn parse_imports(data: &[u8], sections: &[PeSection], import_rva: u32) -> Vec<ImportDll> {
    let Some(mut desc_off) = rva_to_file_offset(sections, import_rva) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while let Ok(desc) = slice_at(data, desc_off, 20) {
        let orig_thunk = read_u32(desc, 0).unwrap_or(0);
        let name_rva = read_u32(desc, 12).unwrap_or(0);
        let first_thunk = read_u32(desc, 16).unwrap_or(0);
        if name_rva == 0 {
            break;
        }
        let name = read_cstr_rva(data, sections, name_rva).unwrap_or_default();
        let thunk_rva = if orig_thunk != 0 { orig_thunk } else { first_thunk };
        let symbols = parse_thunk_list(data, sections, thunk_rva);
        out.push(ImportDll {
            name,
            iat_rva: first_thunk,
            symbols,
        });
        desc_off += 20;
    }
    out
}

fn parse_thunk_list(data: &[u8], sections: &[PeSection], thunk_rva: u32) -> Vec<String> {
    let Some(mut off) = rva_to_file_offset(sections, thunk_rva) else {
        return Vec::new();
    };
    let mut syms = Vec::new();
    while let Ok(val) = read_u64(data, off) {
        if val == 0 {
            break;
        }
        if (val & (1u64 << 63)) != 0 {
            syms.push(format!("#{}", val & 0xFFFF));
        } else if let Ok(hint_rva) = u32::try_from(val & 0x7FFF_FFFF)
            && let Some(sym) = read_cstr_rva(data, sections, hint_rva.saturating_add(2))
        {
            syms.push(sym);
        } else {
            syms.push(format!("<unresolved:{val:#x}>"));
        }
        off = off.saturating_add(8);
    }
    syms
}

fn rva_to_file_offset(sections: &[PeSection], rva: u32) -> Option<usize> {
    for sec in sections {
        let rel = rva.checked_sub(sec.virtual_address)?;
        if rel < sec.raw_size {
            return usize::try_from(sec.raw_offset.checked_add(rel)?).ok();
        }
    }
    None
}

fn read_cstr_rva(data: &[u8], sections: &[PeSection], rva: u32) -> Option<String> {
    let start = rva_to_file_offset(sections, rva)?;
    let tail = data.get(start..)?;
    let len = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
    Some(String::from_utf8_lossy(&tail[..len]).into_owned())
}
