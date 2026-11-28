//! Tests for full RDNA 2 (GFX10) operand, special register, VOP3 modifier, DPP16, SDWA,
//! 64-bit register pair, and `s_swappc_b64` decoding (`ISA-01`).

use cp_gfx10::{
    Encoding, Instruction, Omod, Operand, RegPair, WordBuf, decode_dpp16, decode_sdwa, decode_src9,
    decode_vop3_mods, is_swappc_b64,
};

#[test]
fn decodes_all_gfx10_special_registers_and_inline_constants() {
    assert_eq!(decode_src9(0), Operand::Sgpr(0));
    assert_eq!(decode_src9(105), Operand::Sgpr(105));
    assert_eq!(decode_src9(106), Operand::VccLo);
    assert_eq!(decode_src9(107), Operand::VccHi);
    assert_eq!(decode_src9(124), Operand::M0);
    assert_eq!(decode_src9(125), Operand::Null);
    assert_eq!(decode_src9(126), Operand::ExecLo);
    assert_eq!(decode_src9(127), Operand::ExecHi);
    assert_eq!(decode_src9(128), Operand::InlineInt(0));
    assert_eq!(decode_src9(192), Operand::InlineInt(64));
    assert_eq!(decode_src9(193), Operand::InlineInt(-1));
    assert_eq!(decode_src9(208), Operand::InlineInt(-16));
    assert_eq!(decode_src9(240), Operand::InlineFloat(0.5_f32.to_bits()));
    assert_eq!(decode_src9(242), Operand::InlineFloat(1.0_f32.to_bits()));
    assert_eq!(decode_src9(247), Operand::InlineFloat((-4.0_f32).to_bits()));
    assert_eq!(decode_src9(249), Operand::Sdwa);
    assert_eq!(decode_src9(250), Operand::Dpp16);
    assert_eq!(decode_src9(233), Operand::Dpp8);
    assert_eq!(decode_src9(253), Operand::Scc);
    assert_eq!(decode_src9(255), Operand::Literal);
    assert_eq!(decode_src9(256), Operand::Vgpr(0));
    assert_eq!(decode_src9(511), Operand::Vgpr(255));
}

#[test]
fn decodes_vop3_modifiers_dpp16_sdwa_pairs_and_swappc() {
    // abs = [true, false, true] (0b101 << 8), clamp = true (1 << 15)
    let w0 = (0b101 << 8) | (1 << 15);
    // omod = Div2 (3 << 27), neg = [false, true, true] (0b110 << 29)
    let w1 = (3 << 27) | (0b110 << 29);
    let mods = decode_vop3_mods(w0, w1);
    assert_eq!(mods.abs, [true, false, true]);
    assert_eq!(mods.neg, [false, true, true]);
    assert!(mods.clamp);
    assert_eq!(mods.omod, Omod::Div2);

    let dpp_ext = 7u32 | (0x111 << 8) | (1 << 19) | (1 << 20) | (1 << 21) | (0xA << 24) | (0x5 << 28);
    let dpp = decode_dpp16(dpp_ext);
    assert_eq!(dpp.src0_vgpr, 7);
    assert_eq!(dpp.dpp_ctrl, 0x111);
    assert!(dpp.bound_ctrl && dpp.src0_neg && dpp.src0_abs);
    assert_eq!(dpp.bank_mask, 0xA);
    assert_eq!(dpp.row_mask, 0x5);

    let sdwa_ext = 0x0C_u32 | (6 << 8) | (2 << 11) | (1 << 13) | (4 << 16) | (5 << 24);
    let sdwa = decode_sdwa(sdwa_ext);
    assert_eq!(sdwa.src0_vgpr, 12);
    assert_eq!(sdwa.dst_sel, 6);
    assert_eq!(sdwa.dst_unused, 2);
    assert!(sdwa.clamp);
    assert_eq!(sdwa.src0_sel, 4);
    assert_eq!(sdwa.src1_sel, 5);

    assert_eq!(RegPair::from_base(4), Some(RegPair { lo: 4, hi: 5 }));
    assert_eq!(RegPair::from_base(255), None);

    let swappc = Instruction::new(0, Encoding::Sop1, 0x1E, WordBuf::new([0; 5], 1));
    assert!(is_swappc_b64(&swappc));
}
