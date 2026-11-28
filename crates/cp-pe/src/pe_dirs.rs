//! PE64 Data Directory parsers: Exports (0), SEH `.pdata` (3), Base Relocs (5),
//! TLS (9), Load Config (10), and Delay-Load Imports (13).

use crate::section::{PeSection, read_cstr_rva, rva_to_file_offset};
use cp_core::bytes::{read_u16, read_u32, read_u64, slice_at};

/// Single `(rva, size)` entry from the PE32+ Optional Header Data Directory array.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DataDirectory {
    /// Relative virtual address of the directory table (`0` if absent).
    pub rva: u32,
    /// Size of the directory table in bytes.
    pub size: u32,
}

/// Selected PE64 Optional Header Data Directories required for OS loading.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeDirectories {
    /// Directory 0: Export Table.
    pub exports: DataDirectory,
    /// Directory 1: Import Table.
    pub imports: DataDirectory,
    /// Directory 3: Exception Table (`.pdata` `RUNTIME_FUNCTION`s).
    pub exceptions: DataDirectory,
    /// Directory 5: Base Relocation Table.
    pub relocs: DataDirectory,
    /// Directory 9: Thread Local Storage (`IMAGE_TLS_DIRECTORY64`).
    pub tls: DataDirectory,
    /// Directory 10: Load Configuration (`IMAGE_LOAD_CONFIG_DIRECTORY64`).
    pub load_config: DataDirectory,
    /// Directory 13: Delay-Load Import Table.
    pub delay_imports: DataDirectory,
}

/// Parsed `IMAGE_TLS_DIRECTORY64` (Data Directory 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlsDirectory {
    /// Start VA of TLS raw data template.
    pub start_raw_va: u64,
    /// End VA of TLS raw data template.
    pub end_raw_va: u64,
    /// VA of the module's `_tls_index` `u32` slot.
    pub index_va: u64,
    /// VA of the null-terminated array of `PIMAGE_TLS_CALLBACK` pointers.
    pub callbacks_va: u64,
    /// Additional zero-initialized bytes appended after raw template.
    pub size_of_zero_fill: u32,
}

/// Parsed x86-64 `RUNTIME_FUNCTION` entry from `.pdata` (Data Directory 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeFunction {
    /// Start RVA of the function.
    pub begin_rva: u32,
    /// End RVA of the function.
    pub end_rva: u32,
    /// RVA of the associated `UNWIND_INFO` structure.
    pub unwind_info_rva: u32,
}

/// Single exported symbol parsed from Data Directory 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSymbol {
    /// Exported symbol name.
    pub name: String,
    /// Export ordinal (`ordinal_base + biased_ordinal`).
    pub ordinal: u16,
    /// Function RVA within the image.
    pub rva: u32,
}

/// Selected fields from `IMAGE_LOAD_CONFIG_DIRECTORY64` (Data Directory 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadConfig {
    /// VA of the `/GS` stack security cookie.
    pub security_cookie_va: u64,
}

/// Delay-loaded DLL descriptor parsed from Data Directory 13.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayImportDll {
    /// Delay-loaded library name.
    pub name: String,
    /// RVA of the delay-load Import Address Table.
    pub iat_rva: u32,
}

pub(crate) fn parse_data_directories(opt_slice: &[u8]) -> PeDirectories {
    let num_dirs = read_u32(opt_slice, 108).unwrap_or(0) as usize;
    let read_dir = |index: usize| -> DataDirectory {
        if index >= num_dirs {
            return DataDirectory::default();
        }
        let off = 112 + index * 8;
        match (read_u32(opt_slice, off), read_u32(opt_slice, off + 4)) {
            (Ok(rva), Ok(size)) => DataDirectory { rva, size },
            _ => DataDirectory::default(),
        }
    };
    PeDirectories {
        exports: read_dir(0),
        imports: read_dir(1),
        exceptions: read_dir(3),
        relocs: read_dir(5),
        tls: read_dir(9),
        load_config: read_dir(10),
        delay_imports: read_dir(13),
    }
}

pub(crate) fn parse_tls(data: &[u8], sections: &[PeSection], dir: DataDirectory) -> Option<TlsDirectory> {
    let off = (dir.rva != 0).then(|| rva_to_file_offset(sections, dir.rva)).flatten()?;
    let s = slice_at(data, off, 40).ok()?;
    Some(TlsDirectory {
        start_raw_va: read_u64(s, 0).ok()?,
        end_raw_va: read_u64(s, 8).ok()?,
        index_va: read_u64(s, 16).ok()?,
        callbacks_va: read_u64(s, 24).ok()?,
        size_of_zero_fill: read_u32(s, 32).ok()?,
    })
}

pub(crate) fn parse_pdata(data: &[u8], sections: &[PeSection], dir: DataDirectory) -> Vec<RuntimeFunction> {
    if dir.rva == 0 || dir.size < 12 {
        return Vec::new();
    }
    let Some(off) = rva_to_file_offset(sections, dir.rva) else {
        return Vec::new();
    };
    let count = (dir.size / 12) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let Ok(entry) = slice_at(data, off + i * 12, 12) else {
            break;
        };
        let Ok(begin_rva) = read_u32(entry, 0) else {
            break;
        };
        let Ok(end_rva) = read_u32(entry, 4) else {
            break;
        };
        let Ok(unwind_info_rva) = read_u32(entry, 8) else {
            break;
        };
        if begin_rva == 0 && end_rva == 0 {
            break;
        }
        out.push(RuntimeFunction {
            begin_rva,
            end_rva,
            unwind_info_rva,
        });
    }
    out
}

pub(crate) fn parse_exports(
    data: &[u8],
    sections: &[PeSection],
    dir: DataDirectory,
) -> Vec<ExportSymbol> {
    if dir.rva == 0 {
        return Vec::new();
    }
    let Some(off) = rva_to_file_offset(sections, dir.rva) else {
        return Vec::new();
    };
    let Ok(hdr) = slice_at(data, off, 40) else {
        return Vec::new();
    };
    let ord_base = u16::try_from(read_u32(hdr, 16).unwrap_or(1)).unwrap_or(1);
    let num_names = read_u32(hdr, 24).unwrap_or(0) as usize;
    let addr_table_rva = read_u32(hdr, 28).unwrap_or(0);
    let sym_table_rva = read_u32(hdr, 32).unwrap_or(0);
    let ords_rva = read_u32(hdr, 36).unwrap_or(0);
    let Some(funcs_off) = rva_to_file_offset(sections, addr_table_rva) else {
        return Vec::new();
    };
    let Some(names_off) = rva_to_file_offset(sections, sym_table_rva) else {
        return Vec::new();
    };
    let Some(ords_off) = rva_to_file_offset(sections, ords_rva) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(num_names);
    for i in 0..num_names {
        let Ok(name_rva) = read_u32(data, names_off + i * 4) else {
            break;
        };
        let Ok(ord_idx) = read_u16(data, ords_off + i * 2) else {
            break;
        };
        let Ok(func_rva) = read_u32(data, funcs_off + usize::from(ord_idx) * 4) else {
            break;
        };
        let name = read_cstr_rva(data, sections, name_rva).unwrap_or_default();
        out.push(ExportSymbol {
            name,
            ordinal: ord_base.saturating_add(ord_idx),
            rva: func_rva,
        });
    }
    out
}

pub(crate) fn parse_load_config(data: &[u8], sections: &[PeSection], dir: DataDirectory) -> Option<LoadConfig> {
    let off = (dir.rva != 0).then(|| rva_to_file_offset(sections, dir.rva)).flatten()?;
    Some(LoadConfig { security_cookie_va: read_u64(data, off + 88).ok()? })
}

pub(crate) fn parse_delay_imports(data: &[u8], sections: &[PeSection], dir: DataDirectory) -> Vec<DelayImportDll> {
    let Some(start) = (dir.rva != 0)
        .then(|| rva_to_file_offset(sections, dir.rva))
        .flatten()
    else {
        return Vec::new();
    };
    let Some(tail) = data.get(start..) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for desc in tail.as_chunks::<32>().0 {
        let name_rva = read_u32(desc, 4).unwrap_or(0);
        if name_rva == 0 {
            break;
        }
        let iat_rva = read_u32(desc, 12).unwrap_or(0);
        let name = read_cstr_rva(data, sections, name_rva).unwrap_or_default();
        out.push(DelayImportDll { name, iat_rva });
    }
    out
}
