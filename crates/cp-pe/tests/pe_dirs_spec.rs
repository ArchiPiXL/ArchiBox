//! Tests for PE64 Data Directories (Exports, SEH `.pdata`, Relocs, TLS, Load Config, Delay Imports)
//! and section permission flags.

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

const OPT_OFF: usize = 0x98;

fn write_dir(buf: &mut [u8], idx: usize, rva: u32, size: u32) {
    let pos = OPT_OFF + 112 + idx * 8;
    write_u32(buf, pos, rva);
    write_u32(buf, pos + 4, size);
}

fn build_rich_pe64() -> Vec<u8> {
    let mut pe = vec![0u8; 0x3000];
    write_u16(&mut pe, 0, 0x5A4D);
    write_u32(&mut pe, 0x3C, 0x80);
    write_u32(&mut pe, 0x80, 0x0000_4550);
    write_u16(&mut pe, 0x84, 0x8664);
    write_u16(&mut pe, 0x86, 2);
    write_u16(&mut pe, 0x94, 0xF0);
    write_u16(&mut pe, OPT_OFF, 0x020B);
    write_u32(&mut pe, OPT_OFF + 16, 0x1000);
    write_u64(&mut pe, OPT_OFF + 24, 0x0001_4000_0000);
    write_u32(&mut pe, OPT_OFF + 108, 16);

    write_dir(&mut pe, 0, 0x2000, 0x80);
    write_dir(&mut pe, 3, 0x2100, 24);
    write_dir(&mut pe, 5, 0x2200, 16);
    write_dir(&mut pe, 9, 0x2300, 40);
    write_dir(&mut pe, 10, 0x2400, 0x70);
    write_dir(&mut pe, 13, 0x2500, 64);

    let sec0 = OPT_OFF + 0xF0;
    pe[sec0..sec0 + 5].copy_from_slice(b".text");
    write_u32(&mut pe, sec0 + 8, 0x200);
    write_u32(&mut pe, sec0 + 12, 0x1000);
    write_u32(&mut pe, sec0 + 16, 0x200);
    write_u32(&mut pe, sec0 + 20, 0x400);
    write_u32(&mut pe, sec0 + 36, 0x6000_0020);
    write_u64(&mut pe, 0x410, 0x0001_4000_1234);
    write_u32(&mut pe, 0x420, 0x4000_5678);

    let sec1 = sec0 + 40;
    pe[sec1..sec1 + 6].copy_from_slice(b".rdata");
    write_u32(&mut pe, sec1 + 8, 0x1000);
    write_u32(&mut pe, sec1 + 12, 0x2000);
    write_u32(&mut pe, sec1 + 16, 0x1000);
    write_u32(&mut pe, sec1 + 20, 0x1000);
    write_u32(&mut pe, sec1 + 36, 0x4000_0040);

    populate_rich_pe64_dirs(&mut pe);
    pe
}

fn populate_rich_pe64_dirs(pe: &mut [u8]) {
    write_u32(pe, 0x1010, 1);
    write_u32(pe, 0x1014, 1);
    write_u32(pe, 0x1018, 1);
    write_u32(pe, 0x101C, 0x2040);
    write_u32(pe, 0x1020, 0x2044);
    write_u32(pe, 0x1024, 0x2048);
    write_u32(pe, 0x1040, 0x1000);
    write_u32(pe, 0x1044, 0x2050);
    write_u16(pe, 0x1048, 0);
    pe[0x1050..0x105A].copy_from_slice(b"GameEntry\0");

    write_u32(pe, 0x1100, 0x1000);
    write_u32(pe, 0x1104, 0x1080);
    write_u32(pe, 0x1108, 0x2080);
    write_u32(pe, 0x110C, 0x1080);
    write_u32(pe, 0x1110, 0x1100);
    write_u32(pe, 0x1114, 0x2090);

    write_u32(pe, 0x1200, 0x1000);
    write_u32(pe, 0x1204, 16);
    write_u16(pe, 0x1208, (10 << 12) | 0x010);
    write_u16(pe, 0x120A, (3 << 12) | 0x020);

    write_u64(pe, 0x1300, 0x0001_4000_3000);
    write_u64(pe, 0x1308, 0x0001_4000_3040);
    write_u64(pe, 0x1310, 0x0001_4000_3080);
    write_u64(pe, 0x1318, 0x0001_4000_2340);
    write_u32(pe, 0x1320, 16);
    write_u64(pe, 0x1340, 0x0001_4000_1050);

    write_u32(pe, 0x1400, 0x70);
    write_u64(pe, 0x1458, 0x0001_4000_4000);

    write_u32(pe, 0x1504, 0x2540);
    write_u32(pe, 0x150C, 0x2560);
    write_u32(pe, 0x1510, 0x2570);
    pe[0x1540..0x154F].copy_from_slice(b"xaudio2_9.dll\0\0");
}

#[test]
fn parses_all_data_directories_and_section_permissions() -> Result<(), Box<dyn std::error::Error>> {
    let raw = build_rich_pe64();
    let img = Pe64Image::parse(&raw)?;

    assert!(img.sections[0].is_readable() && img.sections[0].is_executable());
    assert!(!img.sections[0].is_writable());
    assert!(img.sections[1].is_readable());
    assert!(!img.sections[1].is_writable() && !img.sections[1].is_executable());

    assert_eq!(img.exports.len(), 1);
    assert_eq!(img.exports[0].name, "GameEntry");
    assert_eq!(img.exports[0].rva, 0x1000);
    assert_eq!(img.exports[0].ordinal, 1);

    assert_eq!(img.pdata.len(), 2);
    assert_eq!(img.pdata[0].begin_rva, 0x1000);
    assert_eq!(img.pdata[1].end_rva, 0x1100);

    let tls = img.tls.ok_or("missing tls directory")?;
    assert_eq!(tls.size_of_zero_fill, 16);
    assert_eq!(tls.callbacks_va, 0x0001_4000_2340);

    let lc = img.load_config.ok_or("missing load config")?;
    assert_eq!(lc.security_cookie_va, 0x0001_4000_4000);

    assert_eq!(img.delay_imports.len(), 1);
    assert_eq!(img.delay_imports[0].name, "xaudio2_9.dll");
    assert_eq!(img.delay_imports[0].iat_rva, 0x2560);
    Ok(())
}

#[test]
fn applies_dir5_relocs_for_both_dir64_and_highlow() -> Result<(), Box<dyn std::error::Error>> {
    let raw = build_rich_pe64();
    let img = Pe64Image::parse(&raw)?;
    let load_base = 0x0002_0000_0000u64;
    let delta = load_base.wrapping_sub(img.image_base);
    let mapped = MappedPe64::map(&raw, &img, load_base)?;

    assert_eq!(mapped.relocs_applied, 2);
    let dir64 = u64::from_le_bytes(mapped.memory[0x1010..0x1018].try_into()?);
    assert_eq!(dir64, 0x0001_4000_1234u64.wrapping_add(delta));
    let highlow = u32::from_le_bytes(mapped.memory[0x1020..0x1024].try_into()?);
    let delta32 = u32::try_from(delta & 0xFFFF_FFFF)?;
    assert_eq!(highlow, 0x4000_5678u32.wrapping_add(delta32));
    Ok(())
}
