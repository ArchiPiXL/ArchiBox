//! Edge-case & mutation-grade specs for `cp-pe` (`pe64`, `mapper`, `sgd5`).

use cp_pe::sgd5::scan_records;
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

fn write_reloc_section(img: &mut [u8]) {
    // .reloc: RVA 0x3000, raw 0x600, size 0x200 (empty 8B block + 2 real blocks = 32 bytes)
    img[0x178..0x17E].copy_from_slice(b".reloc");
    write_u32(img, 0x180, 32);
    write_u32(img, 0x184, 0x3000);
    write_u32(img, 0x188, 0x200);
    write_u32(img, 0x18C, 0x600);
    write_u32(img, 0x600, 0x1000);
    write_u32(img, 0x604, 8);
    write_u32(img, 0x608, 0x1000);
    write_u32(img, 0x60C, 12);
    write_u16(img, 0x610, (10 << 12) | 0x008);
    write_u16(img, 0x612, (10 << 12) | 0x018);
    write_u32(img, 0x614, 0x1000);
    write_u32(img, 0x618, 12);
    write_u16(img, 0x61C, (10 << 12) | 0x028);
    write_u16(img, 0x61E, 0);
}

fn build_multi_import_reloc_pe64() -> Vec<u8> {
    let mut img = vec![0u8; 0x900];
    write_u16(&mut img, 0, 0x5A4D);
    write_u32(&mut img, 0x3C, 0x80);
    write_u32(&mut img, 0x80, 0x0000_4550);
    write_u16(&mut img, 0x84, 0x8664);
    write_u16(&mut img, 0x86, 3);
    write_u16(&mut img, 0x94, 0x90);
    write_u16(&mut img, 0x98, 0x020B);
    write_u32(&mut img, 0xA8, 0x1000);
    write_u64(&mut img, 0xB0, 0x0001_4000_0000);
    write_u32(&mut img, 0x104, 2);
    write_u32(&mut img, 0x110, 0x2000);

    img[0x128..0x12D].copy_from_slice(b".text");
    write_u32(&mut img, 0x130, 0x300);
    write_u32(&mut img, 0x134, 0x1000);
    write_u32(&mut img, 0x138, 0x200);
    write_u32(&mut img, 0x13C, 0x200);
    write_u64(&mut img, 0x208, 0x0001_4000_1111);
    write_u64(&mut img, 0x218, 0x0001_4000_2222);
    write_u64(&mut img, 0x228, 0x0001_4000_3333);

    img[0x150..0x156].copy_from_slice(b".idata");
    write_u32(&mut img, 0x158, 0x200);
    write_u32(&mut img, 0x15C, 0x2000);
    write_u32(&mut img, 0x160, 0x200);
    write_u32(&mut img, 0x164, 0x400);
    write_u32(&mut img, 0x400, 0x2050);
    write_u32(&mut img, 0x40C, 0x2070);
    write_u32(&mut img, 0x410, 0x20A0);
    write_u32(&mut img, 0x414, 0x2060);
    write_u32(&mut img, 0x420, 0x2080);
    write_u32(&mut img, 0x424, 0x20B0);
    write_u64(&mut img, 0x450, (1_u64 << 63) | 7);
    write_u64(&mut img, 0x460, 0x2090);
    img[0x470..0x476].copy_from_slice(b"a.dll\0");
    img[0x480..0x486].copy_from_slice(b"b.dll\0");
    img[0x492..0x496].copy_from_slice(b"Foo\0");

    write_reloc_section(&mut img);
    img
}

#[test]
fn handles_multi_dll_ordinals_bss_bounds_and_multi_block_relocs() -> Result<(), String> {
    let raw = build_multi_import_reloc_pe64();
    let pe = Pe64Image::parse(&raw).map_err(|e| e.to_string())?;
    assert_eq!(pe.imports.len(), 2);
    assert_eq!(pe.imports[0].symbols, vec!["#7"]);
    assert_eq!(pe.imports[1].symbols, vec!["Foo"]);
    // Exact raw_size boundary (0x1000 + 0x200 = 0x1200) is BSS -> None!
    assert_eq!(pe.rva_to_offset(0x11FF), Some(0x3FF));
    assert_eq!(pe.rva_to_offset(0x1200), None);

    let mapped = MappedPe64::map(&raw, &pe, 0x0002_0000_0000).map_err(|e| e.to_string())?;
    assert_eq!(mapped.relocs_applied, 3);
    assert_eq!(&mapped.memory[0..2], b"MZ");

    // Truncated reloc block (block_size = 4 < 8) stops cleanly without panicking.
    let mut trunc_reloc = raw.clone();
    write_u32(&mut trunc_reloc, 0x604, 4);
    let pe_tr = Pe64Image::parse(&trunc_reloc).map_err(|e| e.to_string())?;
    let mapped_tr = MappedPe64::map(&trunc_reloc, &pe_tr, 0x0002_0000_0000).map_err(|e| e.to_string())?;
    assert_eq!(mapped_tr.relocs_applied, 0);

    // NumberOfRvaAndSizes < 2 -> no imports even if slot 120 is nonzero.
    let mut no_imp = raw;
    write_u32(&mut no_imp, 0x104, 1);
    let pe_no_imp = Pe64Image::parse(&no_imp).map_err(|e| e.to_string())?;
    assert_eq!(pe_no_imp.imports, Vec::new());
    Ok(())
}

#[test]
fn validates_sgd5_record_boundaries_and_name_extraction() {
    // Byte 4 = 5 (matches nul-4=5) and byte 5 = 4 (matches nul-5=4);
    // rposition finds byte 5 (non-graphic), so run_start = 6 -> searches 5..9 -> "abc".
    let mut buf = vec![0x01_u8, 0x01, 0x01, 0x01, 5, 4, b'a', b'b', b'c', 0, 0x55];
    buf.extend_from_slice(&12_u32.to_le_bytes());
    buf.extend_from_slice(&0x000D_DCE7_u32.to_le_bytes());
    buf.extend_from_slice(&12_u32.to_le_bytes());
    buf.extend_from_slice(&(64_u32 << 20).to_le_bytes()); // exact MAX_UNPACKED_BYTES
    let recs = scan_records(&buf);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].name, Some("abc"));
    assert_eq!(recs[0].kind, 0x55);

    // n < 12 rejected; mismatched repeated size rejected; oversized unpacked rejected.
    let mut bad = buf.clone();
    bad[11..15].copy_from_slice(&11_u32.to_le_bytes());
    bad[19..23].copy_from_slice(&11_u32.to_le_bytes());
    assert_eq!(scan_records(&bad), Vec::new());

    let mut mismatch = buf.clone();
    mismatch[19..23].copy_from_slice(&16_u32.to_le_bytes());
    assert_eq!(scan_records(&mismatch), Vec::new());

    let mut huge = buf;
    huge[23..27].copy_from_slice(&((64_u32 << 20) + 1).to_le_bytes());
    assert_eq!(scan_records(&huge), Vec::new());
}
