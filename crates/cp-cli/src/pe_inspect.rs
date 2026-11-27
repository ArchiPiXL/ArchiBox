//! CLI `inspect-pe` handler: parses PE64 headers, sections, and HLE/Proton import audit.

use cp_hle::{ImportRoute, classify_dll_route};
use cp_pe::Pe64Image;
use std::fs;

pub(crate) fn inspect_file(path: &str) -> Result<Pe64Image, String> {
    let raw = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    Pe64Image::parse(&raw).map_err(|err| format!("PE64 parse failed: {err}"))
}

pub(crate) fn print_report(path: &str, pe: &Pe64Image) {
    println!("PE64 Image:     {path}");
    println!("ImageBase:      {:#018x}", pe.image_base);
    println!("EntryPoint RVA: {:#010x}", pe.entry_point_rva);
    println!("Sections ({}):", pe.sections.len());
    for sec in &pe.sections {
        println!(
            "  {:<8} rva={:#010x} vsize={:#010x} raw={:#010x} rsize={:#010x}",
            sec.name, sec.virtual_address, sec.virtual_size, sec.raw_offset, sec.raw_size
        );
    }
    print_import_audit(pe);
}

fn print_import_audit(pe: &Pe64Image) {
    let total_syms: usize = pe.imports.iter().map(|d| d.symbols.len()).sum();
    let mut hle = Vec::new();
    let mut proton_count = 0usize;
    let mut missing = Vec::new();
    for dll in &pe.imports {
        match classify_dll_route(&dll.name) {
            ImportRoute::Hle(lib) => hle.push((dll, lib)),
            ImportRoute::ProtonWin32 => proton_count += 1,
            ImportRoute::MissingXbox => missing.push(dll),
        }
    }
    println!(
        "Imports:        {} DLLs ({} symbols) -> {} HLE, {} Proton/Win32, {} MissingXbox",
        pe.imports.len(),
        total_syms,
        hle.len(),
        proton_count,
        missing.len()
    );
    for (dll, lib) in hle {
        println!("  [HLE:{lib:?}] {} ({} imports)", dll.name, dll.symbols.len());
        for sym in &dll.symbols {
            println!("    - {sym}");
        }
    }
    for dll in missing {
        println!("  [MISSING] {} ({} imports)", dll.name, dll.symbols.len());
    }
}
