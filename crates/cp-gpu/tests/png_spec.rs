//! Pure-CPU deterministic PNG integrity tests verified against IEEE CRC32 and RFC 1950 Adler-32.

use cp_gpu::png::encode_rgba8_png;

#[test]
fn encodes_exact_png_bytes_for_2x2_rgba8_and_multi_block_images() -> Result<(), String> {
    let pixels = [
        [1, 2, 3, 4],
        [10, 20, 30, 40],
        [100, 110, 120, 130],
        [200, 210, 220, 255],
    ];
    let png = encode_rgba8_png([2, 2], &pixels)?;
    // 8B sig + 25B IHDR + (12 + 2 + 5 + 18 + 4)B IDAT + 12B IEND = 86B.
    assert_eq!(png.len(), 86);
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    // Verify IHDR payload + IEEE CRC32.
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(&png[16..29], &[0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0]);
    assert_eq!(&png[29..33], &[0x72, 0xB6, 0x0D, 0x24]);
    // Verify IDAT stored zlib header, block len=18, nlen=!18, Adler-32 & CRC32.
    assert_eq!(&png[37..41], b"IDAT");
    assert_eq!(&png[41..48], &[0x78, 0x01, 0x01, 18, 0, !18, 0xFF]);
    assert_eq!(&png[66..70], &[0x18, 0xBD, 0x05, 0xB0]);
    assert_eq!(&png[70..74], &[0x1B, 0xA6, 0x21, 0x0D]);
    // Verify IEND chunk + IEEE CRC32.
    assert_eq!(
        &png[74..86],
        &[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
    );

    // Multi-block stored deflate (> 65_535 bytes): 256x64 = 65_600 raw bytes (2 blocks).
    let big = vec![[12, 34, 56, 255]; 256 * 64];
    let big_png = encode_rgba8_png([256, 64], &big)?;
    assert_eq!(big_png[43], 0x00);
    assert_eq!(big_png[43 + 5 + 65_535], 0x01);

    // Empty 0x0 image produces valid empty stored block (BFINAL = 1, len = 0).
    let empty_png = encode_rgba8_png([0, 0], &[])?;
    assert_eq!(&empty_png[41..48], &[0x78, 0x01, 0x01, 0, 0, 0xFF, 0xFF]);
    Ok(())
}
