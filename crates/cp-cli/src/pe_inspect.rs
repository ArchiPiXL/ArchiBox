//! CLI `inspect-pe` handler: parses PE64 headers, sections, and HLE DLL imports.

use cp_hle::HleLibrary;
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
    let total_syms: usize = pe.imports.iter().map(|d| d.symbols.len()).sum();
    let hle_hits: Vec<(&str, HleLibrary, &[String])> = pe
        .imports
        .iter()
        .filter_map(|d| {
            HleLibrary::from_dll_name(&d.name)
                .map(|lib| (d.name.as_str(), lib, d.symbols.as_slice()))
        })
        .collect();
    println!(
        "Imports:        {} DLLs ({} symbols), {} matched HLE modules",
        pe.imports.len(),
        total_syms,
        hle_hits.len()
    );
    for (dll, lib, syms) in hle_hits {
        println!("  [HLE:{lib:?}] {dll} ({} imports)", syms.len());
        for sym in syms {
            println!("    - {sym}");
        }
    }
}
