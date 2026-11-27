//! TDD specs for `BCPack` rANS codec and 64 KiB macro-tile CPU/GPU detiling (`64KB_S` & `64KB_D`).

use cp_formats::rans::{RansTable, rans_decode, rans_encode};
use cp_formats::{
    MACRO_TILE_64KB_TEXELS, MacroTileMode, build_gpu_detile_64kb_ir, detile_64kb_u32,
    tile_64kb_u32,
};
use cp_ir::emit_spirv;
use cp_vk_sys::ComputeDevice;

#[test]
fn rans_codec_roundtrips_bc7_like_payload_bit_exact() -> Result<(), &'static str> {
    let payload: Vec<u8> = (0..1024usize)
        .map(|i| match i % 7 {
            0..=3 => 0xAA,
            4..=5 => 0x55,
            _ => u8::try_from(i & 0xFF).unwrap_or(0),
        })
        .collect();
    let mut counts = [0u32; 256];
    for &b in &payload {
        counts[b as usize] += 1;
    }
    let table = RansTable::from_counts(&counts)?;
    let encoded = rans_encode(&table, &payload);
    assert!(encoded.len() < payload.len(), "rANS should compress skewed BC7 stream");
    let decoded = rans_decode(&table, &encoded, payload.len())?;
    assert_eq!(decoded, payload);
    Ok(())
}

#[test]
fn gpu_64kb_macro_tile_detiler_matches_cpu_bit_exact_on_gpu() -> Result<(), String> {
    let linear: Vec<u32> = (0..MACRO_TILE_64KB_TEXELS)
        .map(|i| 0xB000_0000 | u32::try_from(i).unwrap_or(0))
        .collect();
    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    for mode in [MacroTileMode::Standard64Kb, MacroTileMode::Display64Kb] {
        let tiled = tile_64kb_u32(&linear, mode);
        let expected = detile_64kb_u32(&tiled, mode);
        assert_eq!(expected, linear);

        let spirv = emit_spirv(&build_gpu_detile_64kb_ir(mode));
        let mut ssbo = tiled;
        ssbo.resize(MACRO_TILE_64KB_TEXELS * 2, 0);
        let out = dev
            .dispatch_u32(&spirv, &ssbo, 256)
            .map_err(|e| e.to_string())?;
        assert_eq!(
            &out[MACRO_TILE_64KB_TEXELS..],
            expected.as_slice(),
            "GPU 64KB detile mismatch for {mode:?}"
        );
    }
    Ok(())
}
