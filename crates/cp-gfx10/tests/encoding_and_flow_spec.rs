//! Comprehensive encoding & control-flow mutation specs for `cp-gfx10`.

use cp_gfx10::{Encoding, decode_program};

fn to_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const fn sopp(op: u16, simm16: i16) -> u32 {
    (0x17F_u32 << 23) | ((op as u32) << 16) | (simm16.cast_unsigned() as u32)
}

fn sample_encoding_words() -> [u32; 26] {
    [
        (0x3E_u32 << 25) | (0x82 << 17) | 0xFF,          // VOPC + lit (2w)
        0x1234,
        (0x17E_u32 << 23) | (0x06 << 16) | (0xFF << 8),  // SOPC + lit in src1 (2w)
        0x5678,
        (0xB_u32 << 28) | (0x15 << 23),                  // SOPK SETREG_IMM32 (2w)
        0x9999,
        (0xB_u32 << 28) | (0x0F << 23),                  // SOPK ADDK (1w)
        (0x32_u32 << 26) | (0x02 << 16),                 // VINTRP op=2 (1w)
        (0x33_u32 << 26) | (0x15 << 16),                 // VOP3P + lit in s2 (3w)
        0xFF << 18,
        0xAAAA,
        (0x35_u32 << 26) | (0x14B << 16),                // VOP3 + lit in s1 (3w)
        0xFF << 9,
        0xBBBB,
        (0x36_u32 << 26) | (0x55 << 18),                 // DS op=0x55 (2w)
        0,
        (0x37_u32 << 26) | (0x12 << 18),                 // FLAT seg=0 (2w)
        0,
        (0x37_u32 << 26) | (0x13 << 18) | (1 << 14),     // SCRATCH seg=1 (2w)
        0,
        (0x38_u32 << 26) | (1 << 25) | (0x14 << 18),     // MUBUF op=0x94 (2w)
        0,
        (0x3A_u32 << 26) | (0x05 << 16),                 // MTBUF op=0x0D (2w)
        1 << 21,
        sopp(0x00, 0),                                   // s_nop (not cbranch!)
        sopp(0x01, 0),                                   // s_endpgm
    ]
}

#[test]
fn decodes_all_scalar_vector_and_wide_encodings_with_exact_opcodes() -> Result<(), String> {
    let words = sample_encoding_words();
    let insts = decode_program(&to_bytes(&words)).map_err(|e| e.to_string())?;
    let pairs: Vec<(Encoding, u16, usize)> =
        insts.iter().map(|i| (i.encoding, i.opcode, i.words().len())).collect();
    assert_eq!(
        pairs,
        vec![
            (Encoding::Vopc, 0x82, 2),
            (Encoding::Sopc, 0x06, 2),
            (Encoding::Sopk, 0x15, 2),
            (Encoding::Sopk, 0x0F, 1),
            (Encoding::Vintrp, 0x02, 1),
            (Encoding::Vop3p, 0x15, 3),
            (Encoding::Vop3, 0x14B, 3),
            (Encoding::Ds, 0x55, 2),
            (Encoding::Flat, 0x12, 2),
            (Encoding::Scratch, 0x13, 2),
            (Encoding::Mubuf, 0x94, 2),
            (Encoding::Mtbuf, 0x0D, 2),
            (Encoding::Sopp, 0x00, 1),
            (Encoding::Sopp, 0x01, 1),
        ]
    );
    Ok(())
}

#[test]
fn handles_sopk_call_sub_far_jump_and_error_paths() -> Result<(), String> {
    // SOPK s_call_b64 (op=0x16) jumps over 1 dead word to target at +2 dwords, plus fallthrough.
    let call_prog = [
        (0xB_u32 << 28) | (0x16 << 23) | 1, // s_call_b64 +1 dword -> word 2
        sopp(0x01, 0),                      // fallthrough endpgm
        sopp(0x01, 0),                      // call target endpgm
    ];
    let decoded = decode_program(&to_bytes(&call_prog)).map_err(|e| e.to_string())?;
    assert_eq!(decoded.len(), 3);

    // Far jump using SOP2_SUB_U32 (backward delta: getpc at word 1, target at word 0).
    let sub_jump = [
        sopp(0x02, 0),                                   // word 0: jump to word 1
        (0x17D_u32 << 23) | (4 << 16) | (0x1F << 8),     // word 1: s_getpc_b64 s4 (base = 8)
        (0x02_u32 << 30) | (0x01 << 23) | (4 << 16) | (0xFF << 8) | 4, // s_sub_u32 s4, s4, 8
        8,                                               // literal = 8 -> 8 - 8 = 0
        (0x17D_u32 << 23) | (0x20 << 8) | 4,             // s_setpc_b64 s4 -> jumps to 0
    ];
    let sub_dec = decode_program(&to_bytes(&sub_jump)).map_err(|e| e.to_string())?;
    assert_eq!(sub_dec.len(), 4);

    // Reserved FLAT segment (seg=3) and unknown wide tags (0x34, 0x3F) must error.
    let res_flat = [(0x37_u32 << 26) | (3 << 14), 0];
    assert!(decode_program(&to_bytes(&res_flat)).is_err());
    assert!(decode_program(&to_bytes(&[0x34_u32 << 26])).is_err());
    assert!(decode_program(&to_bytes(&[0x3F_u32 << 26])).is_err());
    // Branch target exactly == code_len must error (kills `<` -> `<=`).
    assert!(decode_program(&to_bytes(&[sopp(0x02, 0)])).is_err());
    Ok(())
}
