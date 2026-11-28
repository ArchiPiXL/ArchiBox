//! Pure zero-panic PE64 (`PE32+` AMD64) executable header, section, and import parser.

use crate::pe_dirs::{
    DelayImportDll, ExportSymbol, LoadConfig, PeDirectories, RuntimeFunction, TlsDirectory,
    parse_data_directories, parse_delay_imports, parse_exports, parse_load_config, parse_pdata,
    parse_tls,
};
pub use crate::section::PeSection;
use crate::section::{read_cstr_rva, rva_to_file_offset};
use cp_core::ParseError;
use cp_core::bytes::{read_u16, read_u32, read_u64, slice_at};

const DOS_MAGIC: u16 = 0x5A4D; // "MZ"
const PE_SIG: u32 = 0x0000_4550; // "PE\0\0"
const MACHINE_AMD64: u16 = 0x8664;
const PE32_PLUS_MAGIC: u16 = 0x020B;

struct CoffHeader {
    num_sections: u16,
    opt_size: u16,
    opt_off: usize,
}

struct OptionalHeader {
    entry_point_rva: u32,
    image_base: u64,
    dirs: PeDirectories,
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
    /// Optional Header Data Directory locations.
    pub dirs: PeDirectories,
    /// Section headers in file order.
    pub sections: Vec<PeSection>,
    /// Parsed DLL import table entries.
    pub imports: Vec<ImportDll>,
    /// Exported symbols (Data Directory 0).
    pub exports: Vec<ExportSymbol>,
    /// SEH `.pdata` runtime functions (Data Directory 3).
    pub pdata: Vec<RuntimeFunction>,
    /// TLS directory (Data Directory 9), if present.
    pub tls: Option<TlsDirectory>,
    /// Load configuration / GS cookie (Data Directory 10), if present.
    pub load_config: Option<LoadConfig>,
    /// Delay-load DLL descriptors (Data Directory 13).
    pub delay_imports: Vec<DelayImportDll>,
}

impl Pe64Image {
    /// Parses a PE64 (`PE32+` AMD64) executable from raw file bytes.
    ///
    /// # Errors
    /// Returns [`ParseError`] if headers are truncated or invalid.
    pub fn parse(data: &[u8]) -> Result<Self, ParseError> {
        let pe_off = parse_dos_header(data)?;
        let coff = parse_coff_header(data, pe_off)?;
        let opt = parse_optional_header(data, coff.opt_off, coff.opt_size)?;
        let sec_off = coff.opt_off + usize::from(coff.opt_size);
        let sections = parse_sections(data, sec_off, coff.num_sections)?;
        let imports = if opt.dirs.imports.rva != 0 {
            parse_imports(data, &sections, opt.dirs.imports.rva)
        } else {
            Vec::new()
        };
        Ok(Self {
            entry_point_rva: opt.entry_point_rva,
            image_base: opt.image_base,
            dirs: opt.dirs,
            exports: parse_exports(data, &sections, opt.dirs.exports),
            pdata: parse_pdata(data, &sections, opt.dirs.exceptions),
            tls: parse_tls(data, &sections, opt.dirs.tls),
            load_config: parse_load_config(data, &sections, opt.dirs.load_config),
            delay_imports: parse_delay_imports(data, &sections, opt.dirs.delay_imports),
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

fn parse_coff_header(data: &[u8], pe_off: usize) -> Result<CoffHeader, ParseError> {
    let coff_off = pe_off + 4;
    let slice = slice_at(data, coff_off, 20)?;
    if read_u16(slice, 0)? != MACHINE_AMD64 {
        return Err(ParseError::BadMagic {
            expected: "AMD64 (0x8664)",
        });
    }
    Ok(CoffHeader {
        num_sections: read_u16(slice, 2)?,
        opt_size: read_u16(slice, 16)?,
        opt_off: coff_off + 20,
    })
}

fn parse_optional_header(
    data: &[u8],
    opt_off: usize,
    opt_size: u16,
) -> Result<OptionalHeader, ParseError> {
    let slice = slice_at(data, opt_off, usize::from(opt_size))?;
    if read_u16(slice, 0)? != PE32_PLUS_MAGIC {
        return Err(ParseError::BadMagic { expected: "PE32+ (0x020B)" });
    }
    Ok(OptionalHeader {
        entry_point_rva: read_u32(slice, 16)?,
        image_base: read_u64(slice, 24)?,
        dirs: parse_data_directories(slice),
    })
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
            characteristics: read_u32(s, 36)?,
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
