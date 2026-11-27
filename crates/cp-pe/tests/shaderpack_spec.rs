//! TDD specs for `cp_pe::ShaderPack` (`PS\0\x09` pipeline cache format).

use cp_core::ParseResult;
use cp_pe::ShaderPack;

fn synthetic_pack() -> Vec<u8> {
    let mut buf = vec![0u8; 0x80];
    buf[0..4].copy_from_slice(b"PS\0\x09");
    buf[0x04..0x0C].copy_from_slice(b"drv-1.0\0");
    buf[0x24..0x2C].copy_from_slice(b"dxc-6.6\0");
    // ng=1, nc=1, nb=2, np=1, blob_bytes=8, prog_bytes=16
    for (off, val) in [
        (0x50, 1u32),
        (0x54, 1),
        (0x58, 2),
        (0x5C, 1),
        (0x60, 8),
        (0x64, 16),
    ] {
        buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
    }
    // 1 graphics record (0x70 bytes) + 1 compute record (0x18 bytes)
    let mut gfx = vec![0xFFu8; 0x70];
    gfx[8..12].copy_from_slice(&0u32.to_le_bytes());
    gfx[12..16].copy_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&gfx);

    let mut cmp = vec![0xFFu8; 0x18];
    cmp[8..12].copy_from_slice(&0u32.to_le_bytes());
    cmp[12..16].copy_from_slice(&1u32.to_le_bytes());
    cmp[16..20].copy_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&cmp);

    // 2 blob entries (off, len) + 1 program entry (off, len)
    for w in [0u32, 4, 4, 4, 0, 16] {
        buf.extend_from_slice(&w.to_le_bytes());
    }
    buf.extend_from_slice(&[0u8; 8 + 16]);
    buf
}

#[test]
fn parses_valid_ps09_shader_pack_and_rejects_bad_magic() -> ParseResult<()> {
    assert!(ShaderPack::parse(b"NOPE").is_err());
    let raw = synthetic_pack();
    let pack = ShaderPack::parse(&raw)?;
    assert_eq!(pack.driver, "drv-1.0");
    assert_eq!(pack.compiler, "dxc-6.6");
    assert_eq!(pack.graphics_count, 1);
    assert_eq!(pack.compute_count, 1);
    assert_eq!(pack.blob_count, 2);
    assert_eq!(pack.program_count, 1);
    Ok(())
}
