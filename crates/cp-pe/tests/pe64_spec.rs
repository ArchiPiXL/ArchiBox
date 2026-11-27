//! TDD spec for pure PE64 (`PE32+` AMD64) header, section, and import-table parsing.

use cp_pe::{MappedPe64, Pe64Image};

fn write_u16(buf: &mut [u8], off: usize, val: u16) {
    buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
}

fn write_u32(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn write_u64(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

fn write_cstr(buf: &mut [u8], off: usize, text: &str) {
    let bytes = text.as_bytes();
    buf[off..off + bytes.len()].copy_from_slice(bytes);
    buf[off + bytes.len()] = 0;
}

fn build_synthetic_pe64() -> Vec<u8> {
    let mut img = vec![0u8; 0x600];
    // DOS header + PE signature at 0x80
    write_u16(&mut img, 0, 0x5A4D);
    write_u32(&mut img, 0x3C, 0x80);
    write_u32(&mut img, 0x80, 0x0000_4550);
    // COFF header at 0x84: AMD64, 2 sections, optional header size = 0x90 (144)
    write_u16(&mut img, 0x84, 0x8664);
    write_u16(&mut img, 0x86, 2);
    write_u16(&mut img, 0x94, 0x90);
    // PE32+ Optional header at 0x98
    write_u16(&mut img, 0x98, 0x020B);
    write_u32(&mut img, 0x98 + 16, 0x1000); // AddressOfEntryPoint
    write_u64(&mut img, 0x98 + 24, 0x0001_4000_0000); // ImageBase
    write_u32(&mut img, 0x98 + 108, 2); // NumberOfRvaAndSizes
    write_u32(&mut img, 0x98 + 120, 0x2000); // Import Table RVA
    // Section 0 (.text) at 0x128: RVA 0x1000, raw 0x200, size 0x200
    write_cstr(&mut img, 0x128, ".text");
    write_u32(&mut img, 0x128 + 8, 0x200);
    write_u32(&mut img, 0x128 + 12, 0x1000);
    write_u32(&mut img, 0x128 + 16, 0x200);
    write_u32(&mut img, 0x128 + 20, 0x200);
    // Section 1 (.idata) at 0x150: RVA 0x2000, raw 0x400, size 0x200
    write_cstr(&mut img, 0x150, ".idata");
    write_u32(&mut img, 0x150 + 8, 0x200);
    write_u32(&mut img, 0x150 + 12, 0x2000);
    write_u32(&mut img, 0x150 + 16, 0x200);
    write_u32(&mut img, 0x150 + 20, 0x400);
    // Import descriptor at file 0x400 (RVA 0x2000): orig_thunk=0x2040, name=0x2060, first_thunk=0x20A0
    write_u32(&mut img, 0x400, 0x2040);
    write_u32(&mut img, 0x400 + 12, 0x2060);
    write_u32(&mut img, 0x400 + 16, 0x20A0);
    write_u64(&mut img, 0x440, 0x2080); // thunk[0] -> hint+name at RVA 0x2080
    write_cstr(&mut img, 0x460, "d3d12_xs.dll");
    write_cstr(&mut img, 0x482, "DispatchMesh");
    img
}

#[test]
fn parses_pe64_headers_sections_and_dll_imports() -> Result<(), String> {
    let raw = build_synthetic_pe64();
    let pe = Pe64Image::parse(&raw).map_err(|e| e.to_string())?;
    assert_eq!(pe.entry_point_rva, 0x1000);
    assert_eq!(pe.image_base, 0x0001_4000_0000);
    assert_eq!(pe.sections.len(), 2);
    assert_eq!(pe.sections[0].name, ".text");
    assert_eq!(pe.sections[1].name, ".idata");
    assert_eq!(pe.rva_to_offset(0x1004), Some(0x204));
    assert_eq!(pe.imports.len(), 1);
    assert_eq!(pe.imports[0].name, "d3d12_xs.dll");
    assert_eq!(pe.imports[0].symbols, vec!["DispatchMesh"]);
    Ok(())
}

#[test]
fn maps_pe64_sections_and_applies_dir64_base_relocations() -> Result<(), String> {
    let mut raw = build_synthetic_pe64();
    // Convert section 1 (.idata) into a 3rd section or add .reloc at 0x178 (3 sections total)
    raw.resize(0x800, 0);
    write_u16(&mut raw, 0x86, 3); // 3 sections
    // Place a 64-bit pointer inside .text at file 0x208 (RVA 0x1008)
    write_u64(&mut raw, 0x208, 0x0001_4000_1234);
    // Section 2 (.reloc) at 0x178: RVA 0x3000, raw 0x600, size 0x200
    write_cstr(&mut raw, 0x178, ".reloc");
    write_u32(&mut raw, 0x178 + 8, 12);
    write_u32(&mut raw, 0x178 + 12, 0x3000);
    write_u32(&mut raw, 0x178 + 16, 0x200);
    write_u32(&mut raw, 0x178 + 20, 0x600);
    // Reloc block at 0x600: page_rva = 0x1000, block_size = 12, entry0 = DIR64(10) | 0x008
    write_u32(&mut raw, 0x600, 0x1000);
    write_u32(&mut raw, 0x604, 12);
    write_u16(&mut raw, 0x608, (10 << 12) | 0x008);

    let pe = Pe64Image::parse(&raw).map_err(|e| e.to_string())?;
    let mapped = MappedPe64::map(&raw, &pe, 0x0002_0000_0000).map_err(|e| e.to_string())?;
    assert_eq!(mapped.entry_va, 0x0002_0000_1000);
    assert_eq!(mapped.relocs_applied, 1);
    assert_eq!(mapped.memory.len() % 65_536, 0);
    let relocated = u64::from_le_bytes(
        mapped.memory[0x1008..0x1010]
            .try_into()
            .map_err(|_| String::from("slice len"))?,
    );
    assert_eq!(relocated, 0x0002_0000_1234);
    Ok(())
}

#[test]
fn patches_pe64_iat_slots_with_resolved_hle_thunk_addresses() -> Result<(), String> {
    let raw = build_synthetic_pe64();
    let pe = Pe64Image::parse(&raw).map_err(|e| e.to_string())?;
    let mut mapped = MappedPe64::map(&raw, &pe, pe.image_base).map_err(|e| e.to_string())?;
    let count = mapped.patch_iat(&pe, |dll, sym| {
        if dll == "d3d12_xs.dll" && sym == "DispatchMesh" {
            0xFFFF_8000_0000_1001
        } else {
            0
        }
    });
    assert_eq!(count, 1);
    let thunk = u64::from_le_bytes(
        mapped.memory[0x20A0..0x20A8]
            .try_into()
            .map_err(|_| String::from("slice len"))?,
    );
    assert_eq!(thunk, 0xFFFF_8000_0000_1001);
    Ok(())
}
