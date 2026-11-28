//! Mutation-grade TDD specs for `cp-pe` (`FSSM`, `XDAT`, `XBCH`, `DXBC`, `DXIL`, `SGD5`).

use cp_pe::fssm::parse_fssm;
use cp_pe::{Container, DxilProgram, FourCC, HwStage, extract_native_programs};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write;

fn build_fssm_blob(flags: u32, regs: u32, code: &[u8]) -> Vec<u8> {
    let mut payload = vec![0xFFu8; 0x100 + code.len()];
    for slot in [0x08_usize, 0x10, 0x18, 0x20, 0x28, 0x30, 0x48, 0x60] {
        payload[slot..slot + 8].copy_from_slice(&0xDEAD_BEEF_DEAD_BEEF_u64.to_le_bytes());
    }
    let rec_off = 0x70_usize;
    let code_off = 0xE0_u64;
    payload[0x30..0x38].copy_from_slice(&(rec_off as u64).to_le_bytes()); // Ps slot
    let r = rec_off;
    payload[r..r + 8].copy_from_slice(&code_off.to_le_bytes());
    payload[r + 8..r + 16].copy_from_slice(&(code.len() as u64).to_le_bytes());
    payload[r + 0x14..r + 0x18].copy_from_slice(&flags.to_le_bytes());
    payload[r + 0x38..r + 0x3C].copy_from_slice(&3_u32.to_le_bytes());
    payload[r + 0x3C..r + 0x40].copy_from_slice(&7_u32.to_le_bytes());
    payload[r + 0x4C..r + 0x50].copy_from_slice(&1024_u32.to_le_bytes());
    payload[r + 0x50..r + 0x54].copy_from_slice(&regs.to_le_bytes());
    payload[0xE0..0xE0 + code.len()].copy_from_slice(code);

    let mut blob = Vec::with_capacity(16 + payload.len());
    blob.extend_from_slice(b"FSSM");
    blob.extend_from_slice(&0x101_u32.to_le_bytes());
    blob.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    blob.extend_from_slice(&payload);
    blob
}

fn build_xbch(fssm: &[u8], version: u32, declared_unpacked: u64) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    let _ = enc.write_all(fssm);
    let packed = enc.finish().unwrap_or_default();
    let mut out = Vec::with_capacity(24 + packed.len());
    out.extend_from_slice(b"XBCH");
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(packed.len() as u64).to_le_bytes());
    out.extend_from_slice(&declared_unpacked.to_le_bytes());
    out.extend_from_slice(&packed);
    out
}

fn build_xdat_part(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut part = vec![0u8; 0x18];
    part.extend_from_slice(b"XDAT");
    part.extend_from_slice(&u32::try_from(entries.len()).unwrap_or(0).to_le_bytes());
    part.extend_from_slice(&0_u32.to_le_bytes());
    let table_start = part.len();
    part.resize(table_start + entries.len() * 12, 0);
    for (idx, (kind, blob)) in entries.iter().enumerate() {
        let off = u32::try_from(part.len()).unwrap_or(0);
        part.extend_from_slice(blob);
        let e = table_start + idx * 12;
        part[e..e + 4].copy_from_slice(&kind.to_le_bytes());
        part[e + 4..e + 8].copy_from_slice(&off.to_le_bytes());
        part[e + 8..e + 12].copy_from_slice(&u32::try_from(blob.len()).unwrap_or(0).to_le_bytes());
    }
    part
}

#[test]
fn parses_fssm_flags_regs_and_rejects_bad_headers() -> Result<(), String> {
    let regs = (42_u32 << 20) | 0x007B_u32;
    let blob_w32 = build_fssm_blob(1 << 5, regs, &[1, 2, 3, 4]);
    let progs = parse_fssm(&blob_w32).map_err(|e| e.to_string())?;
    assert_eq!(progs.len(), 1);
    assert_eq!(progs[0].stage, HwStage::Ps);
    assert!(!progs[0].wave64);
    assert_eq!(progs[0].vgprs, 123);
    assert_eq!(progs[0].sgprs, 42);
    assert_eq!(progs[0].lds_bytes, 1024);
    assert_eq!(progs[0].code, vec![1, 2, 3, 4]);

    let blob_w64 = build_fssm_blob(0, 0x00FF_03FF, &[9, 8]);
    let p64 = parse_fssm(&blob_w64).map_err(|e| e.to_string())?;
    assert!(p64[0].wave64);
    assert_eq!(p64[0].vgprs, 0x3FF);
    assert_eq!(p64[0].sgprs, 0x0F);

    let mut bad_magic = blob_w32.clone();
    bad_magic[0] = b'X';
    assert!(parse_fssm(&bad_magic).is_err());

    let mut bad_ver = blob_w32;
    bad_ver[4] = 0;
    assert!(parse_fssm(&bad_ver).is_err());
    Ok(())
}

#[test]
fn extracts_xdat_xbch_and_rejects_malformed_streams() -> Result<(), String> {
    // No XDAT -> empty vec.
    assert_eq!(extract_native_programs(&[0u8; 32]).map_err(|e| e.to_string())?, Vec::new());

    let fssm = build_fssm_blob(0, (10 << 20) | 0x0014, &[0xAA, 0xBB]);
    let xbch = build_xbch(&fssm, 3, fssm.len() as u64);
    // Entry 0 is ignored kind (0x01); entry 1 is KIND_NATIVE_XBCH (0x0D) -> tests index * 12!
    let part = build_xdat_part(&[(0x01, vec![0u8; 4]), (0x0D, xbch)]);
    let progs = extract_native_programs(&part).map_err(|e| e.to_string())?;
    assert_eq!(progs.len(), 1);
    assert_eq!(progs[0].code, vec![0xAA, 0xBB]);

    // Entry count == 64 succeeds (kills `>` -> `>=`); count == 66 fails (kills `>` -> `==`).
    let mut exact64 = vec![0u8; 0x24 + 64 * 12];
    exact64[0x18..0x1C].copy_from_slice(b"XDAT");
    exact64[0x1C..0x20].copy_from_slice(&64_u32.to_le_bytes());
    assert_eq!(extract_native_programs(&exact64).map_err(|e| e.to_string())?, Vec::new());
    let mut too_many = vec![0u8; 0x24];
    too_many[0x18..0x1C].copy_from_slice(b"XDAT");
    too_many[0x1C..0x20].copy_from_slice(&66_u32.to_le_bytes());
    assert!(extract_native_programs(&too_many).is_err());

    // Bad XBCH magic, bad version, oversized unpacked_len (> 16MiB vs == 16MiB), size mismatch.
    let mut bad_magic = build_xbch(&fssm, 3, fssm.len() as u64);
    bad_magic[0] = b'Z';
    assert!(extract_native_programs(&build_xdat_part(&[(0x0D, bad_magic)])).is_err());
    assert!(extract_native_programs(&build_xdat_part(&[(0x0D, build_xbch(&fssm, 2, fssm.len() as u64))])).is_err());
    let over_err = extract_native_programs(&build_xdat_part(&[(0x0D, build_xbch(&fssm, 3, (16 << 20) + 2))]));
    assert!(matches!(over_err, Err(cp_core::ParseError::Malformed(_))));
    let exact_err = extract_native_programs(&build_xdat_part(&[(0x0D, build_xbch(&fssm, 3, 16 << 20))]));
    assert!(matches!(exact_err, Err(cp_core::ParseError::DecompressFailed(_))));
    assert!(extract_native_programs(&build_xdat_part(&[(0x0D, build_xbch(&fssm, 3, fssm.len() as u64 + 1))])).is_err());
    Ok(())
}

#[test]
fn validates_dxbc_dxil_and_fourcc_boundaries() -> Result<(), String> {
    assert_eq!(format!("{}", FourCC::DXIL), "DXIL");
    assert!(format!("{:?}", FourCC::STAT).contains("STAT"));

    // DXBC total < HEADER_SIZE (32), total > raw.len(), count == 256 (ok) vs 258 (err).
    let mut hdr = vec![0u8; 32];
    hdr[0..4].copy_from_slice(b"DXBC");
    hdr[0x18..0x1C].copy_from_slice(&31_u32.to_le_bytes());
    assert!(Container::parse(&hdr).is_err());
    hdr[0x18..0x1C].copy_from_slice(&32_u32.to_le_bytes());
    assert_eq!(Container::parse(&hdr).map_err(|e| e.to_string())?.parts.len(), 0);
    hdr[0x18..0x1C].copy_from_slice(&64_u32.to_le_bytes());
    assert!(Container::parse(&hdr).is_err());
    hdr[0x18..0x1C].copy_from_slice(&32_u32.to_le_bytes());
    hdr[0x1C..0x20].copy_from_slice(&258_u32.to_le_bytes());
    assert!(matches!(Container::parse(&hdr), Err(cp_core::ParseError::Malformed(_))));
    hdr[0x1C..0x20].copy_from_slice(&256_u32.to_le_bytes());
    assert!(matches!(Container::parse(&hdr), Err(cp_core::ParseError::UnexpectedEof { .. })));

    // DXIL size_dwords < 24 and > part.len() both rejected.
    let mut part = vec![0u8; 32];
    part[4..8].copy_from_slice(&5_u32.to_le_bytes());
    assert!(DxilProgram::parse(&part).is_err());
    part[4..8].copy_from_slice(&100_u32.to_le_bytes());
    assert!(DxilProgram::parse(&part).is_err());
    part[4..8].copy_from_slice(&8_u32.to_le_bytes());
    part[8..12].copy_from_slice(b"DXIL");
    part[16..20].copy_from_slice(&16_u32.to_le_bytes());
    part[20..24].copy_from_slice(&4_u32.to_le_bytes());
    part[24..28].copy_from_slice(&[b'B', b'C', 0xC0, 0xDE]);
    part[28..32].copy_from_slice(b"xxxx");
    let prog = DxilProgram::parse(&part).map_err(|e| e.to_string())?;
    assert!(!prog.xbox_extras().has_xbop);
    assert_eq!(prog.trailer, b"xxxx");
    Ok(())
}
