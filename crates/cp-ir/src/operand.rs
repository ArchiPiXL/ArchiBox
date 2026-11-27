//! Pure GFX10 source operand decoding (SGPRs, inline constants, literals, VGPRs).

/// Resolved GFX10 source operand before SSA lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SrcOperand {
    /// Scalar general-purpose register `s0..=s105`.
    Sgpr(u8),
    /// Vector general-purpose register `v0..=v255`.
    Vgpr(u8),
    /// Raw 32-bit immediate value (inline integer/float constant or literal).
    Imm32(u32),
}

const FLOAT_INLINE: [f32; 9] = [
    0.5,
    -0.5,
    1.0,
    -1.0,
    2.0,
    -2.0,
    4.0,
    -4.0,
    1.0 / (2.0 * core::f32::consts::PI),
];

/// Decodes an 8-bit scalar `ssrc` or 9-bit vector `src` operand.
pub(crate) fn decode_src(code: u32, literal: Option<u32>) -> Option<SrcOperand> {
    if code <= 105 {
        return u8::try_from(code).ok().map(SrcOperand::Sgpr);
    }
    if (256..512).contains(&code) {
        return u8::try_from(code - 256).ok().map(SrcOperand::Vgpr);
    }
    if code == 0xFF {
        return literal.map(SrcOperand::Imm32);
    }
    if matches!(
        code,
        0x6A..=0x7F | 0xE9..=0xEF | 0xF9..=0xFE
    ) {
        return Some(SrcOperand::Imm32(0));
    }
    decode_inline_const(code).map(SrcOperand::Imm32)
}

/// Decodes AMD GFX10 inline constant encodings (`128..=248`).
pub(crate) fn decode_inline_const(code: u32) -> Option<u32> {
    if (128..=192).contains(&code) {
        return Some(code - 128);
    }
    if (193..=208).contains(&code) {
        return i32::try_from(code - 192)
            .ok()
            .map(|n| n.wrapping_neg().cast_unsigned());
    }
    if (240..=248).contains(&code) {
        return FLOAT_INLINE.get((code - 240) as usize).map(|f| f.to_bits());
    }
    None
}
