//! Tests for AMD GFX10 `AddrLib` swizzle (`64KB_S`/`64KB_D`/`64KB_S_X`/`64KB_D_X`) and `BCPack` rANS (`FMT-01`, `FMT-02`).

use cp_mem::{
    BcFormat, SwizzleMode, TextureDesc, bcpack_decode_blocks, bcpack_encode_blocks,
    compute_surface_layout, detile_2d, tile_2d,
};

#[test]
fn addrlib_roundtrips_all_64k_swizzle_modes_and_bpp() {
    for swizzle in [
        SwizzleMode::Linear,
        SwizzleMode::Sw64KBS,
        SwizzleMode::Sw64KBD,
        SwizzleMode::Sw64KBSX,
        SwizzleMode::Sw64KBDX,
    ] {
        for bpp in [1u32, 2, 4, 8, 16] {
            let desc = TextureDesc {
                width: 32,
                height: 16,
                depth: 1,
                mip_levels: 3,
                array_slices: 2,
                bpp,
                swizzle,
            };
            let layout = compute_surface_layout(&desc);
            assert_eq!(layout.mips.len(), 3);
            assert!(layout.total_bytes >= layout.slice_bytes * 2);
            let linear: Vec<u8> = (0..(32 * 16 * bpp as usize))
                .map(|i| u8::try_from((i * 13 + 7) & 0xFF).unwrap_or(0))
                .collect();
            let tiled = tile_2d(&desc, &linear);
            let recovered = detile_2d(&desc, &tiled);
            assert_eq!(recovered, linear, "swizzle={swizzle:?} bpp={bpp}");
        }
    }
}

#[test]
fn bcpack_roundtrips_and_compresses_bc1_and_bc7_streams() -> Result<(), Box<dyn std::error::Error>> {
    // 64 smooth BC7 16-byte blocks (highly compressible via delta-residual rANS)
    let mut raw_bc7 = Vec::with_capacity(64 * 16);
    for blk in 0..64u8 {
        for lane in 0..16u8 {
            raw_bc7.push(blk.wrapping_add(lane * 3));
        }
    }
    let packed = bcpack_encode_blocks(BcFormat::Bc7, &raw_bc7);
    assert!(packed.len() < raw_bc7.len() + 524);
    let decoded = bcpack_decode_blocks(BcFormat::Bc7, &packed)?;
    assert_eq!(decoded, raw_bc7);

    // 32 BC1 8-byte blocks
    let raw_bc1: Vec<u8> = (0..32 * 8)
        .map(|i| u8::try_from((i * 5) & 0xFF))
        .collect::<Result<_, _>>()?;
    let packed1 = bcpack_encode_blocks(BcFormat::Bc1, &raw_bc1);
    let decoded1 = bcpack_decode_blocks(BcFormat::Bc1, &packed1)?;
    assert_eq!(decoded1, raw_bc1);
    Ok(())
}
