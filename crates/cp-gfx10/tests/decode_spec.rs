//! TDD specification tests for the pure GFX10 (RDNA 2) instruction decoder.

use cp_gfx10::{DecodeError, Encoding, decode_program};

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16, simm16: i16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16) | (simm16.cast_unsigned() as u32)
}

const fn sop1(op: u16, sdst: u32, ssrc0: u32) -> u32 {
    (0x17D_u32 << 23) | (sdst << 16) | ((op as u32) << 8) | ssrc0
}

const fn sop2(op: u16, sdst: u32, ssrc1: u32, ssrc0: u32) -> u32 {
    (0b10_u32 << 30) | ((op as u32) << 23) | (sdst << 16) | (ssrc1 << 8) | ssrc0
}

const fn vop2(op: u16, vdst: u32, vsrc1: u32, src0: u32) -> u32 {
    ((op as u32) << 25) | (vdst << 17) | (vsrc1 << 9) | src0
}

const fn vop1(op: u16, vdst: u32, src0: u32) -> u32 {
    (0x3F_u32 << 25) | (vdst << 17) | ((op as u32) << 9) | src0
}

const S_NOP: u32 = sopp(0x00, 0);
const S_ENDPGM: u32 = sopp(0x01, 0);

#[test]
fn decodes_straight_line_and_stops_before_constant_table() -> Result<(), DecodeError> {
    let code = to_bytes(&[S_NOP, S_ENDPGM, 0xFFFF_FFFF, 0xDEAD_BEEF]);
    let insts = decode_program(&code)?;
    assert_eq!(insts.len(), 2);
    assert_eq!(insts[0].encoding, Encoding::Sopp);
    assert_eq!(insts[0].opcode, 0x00);
    assert_eq!(insts[1].offset, 4);
    assert_eq!(insts[1].opcode, 0x01);
    Ok(())
}

#[test]
fn decodes_literals_dpp_and_implicit_fma_constants() -> Result<(), DecodeError> {
    let code = to_bytes(&[
        vop2(0x03, 1, 2, 0xFF), // v_add_f32 v1, literal, v2
        0x3F80_0000,            // 1.0f
        vop2(0x2C, 3, 4, 0),    // v_fmamk_f32 (always has literal)
        0x4000_0000,            // 2.0f
        vop1(0x01, 5, 0xFA),    // v_mov_b32 with DPP16 word
        0x0100_0000,
        S_ENDPGM,
    ]);
    let insts = decode_program(&code)?;
    assert_eq!(insts.len(), 4);
    assert_eq!(insts[0].words(), &[vop2(0x03, 1, 2, 0xFF), 0x3F80_0000]);
    assert_eq!(insts[1].offset, 8);
    assert_eq!(insts[1].words().len(), 2);
    assert_eq!(insts[2].encoding, Encoding::Vop1);
    assert_eq!(insts[2].words().len(), 2);
    assert_eq!(insts[3].offset, 24);
    Ok(())
}

#[test]
fn decodes_mimg_with_nsa_words_and_wide_encodings() -> Result<(), DecodeError> {
    let mimg_nsa3 = (0x3C_u32 << 26) | (0x20 << 18) | (3 << 1); // 2 + 3 = 5 words
    let smem = (0x3D_u32 << 26) | (0x02 << 18);
    let global = (0x37_u32 << 26) | (0x0C << 18) | (2 << 14);
    let exp = 0x3E_u32 << 26;
    let code = to_bytes(&[
        mimg_nsa3, 1, 2, 3, 4,
        smem, 0,
        global, 0,
        exp, 0,
        S_ENDPGM,
    ]);
    let insts = decode_program(&code)?;
    assert_eq!(insts.len(), 5);
    assert_eq!(insts[0].encoding, Encoding::Mimg);
    assert_eq!(insts[0].byte_len(), 20);
    assert_eq!(insts[1].encoding, Encoding::Smem);
    assert_eq!(insts[2].encoding, Encoding::Global);
    assert_eq!(insts[3].encoding, Encoding::Exp);
    Ok(())
}

#[test]
fn follows_branches_and_skips_unreachable_data() -> Result<(), DecodeError> {
    // 0: s_cbranch_execz +2 (skips word 1 and 2, lands at word 3)
    // 1: s_branch +2 (skips word 2 and 3, lands at word 4)
    // 2: 0xFFFF_FFFF (unreachable constant island)
    // 3: s_nop (fallthrough to word 4)
    // 4: s_endpgm
    let code = to_bytes(&[
        sopp(0x08, 2),
        sopp(0x02, 2),
        0xFFFF_FFFF,
        S_NOP,
        S_ENDPGM,
    ]);
    let insts = decode_program(&code)?;
    let offsets: Vec<usize> = insts.iter().map(|i| i.offset).collect();
    assert_eq!(offsets, vec![0, 4, 12, 16]);
    Ok(())
}

#[test]
fn resolves_far_jump_via_getpc_add_setpc() -> Result<(), DecodeError> {
    // 0: s_getpc_b64 s[2:3] (PC after this = 4)
    // 4: s_add_u32 s2, s2, 16 (target = 4 + 16 = 20)
    // 12: s_setpc_b64 s[2:3]
    // 16: 0xFFFF_FFFF (unreachable)
    // 20: s_endpgm
    let code = to_bytes(&[
        sop1(0x1F, 2, 0),
        sop2(0x00, 2, 0xFF, 2),
        16,
        sop1(0x20, 0, 2),
        0xFFFF_FFFF,
        S_ENDPGM,
    ]);
    let insts = decode_program(&code)?;
    let offsets: Vec<usize> = insts.iter().map(|i| i.offset).collect();
    assert_eq!(offsets, vec![0, 4, 12, 20]);
    Ok(())
}

#[test]
fn rejects_unaligned_and_overlapping_branch_targets() {
    assert!(decode_program(&[0u8; 3]).is_err());
    // 0: v_add_f32 v1, literal, v2 (8 bytes: offsets 0..8)
    // 8: s_branch -2 (next=12, target=12-8=4 -> lands inside offset 0..8!)
    let bad = to_bytes(&[vop2(0x03, 1, 2, 0xFF), S_NOP, sopp(0x02, -2)]);
    assert!(decode_program(&bad).is_err());
}
