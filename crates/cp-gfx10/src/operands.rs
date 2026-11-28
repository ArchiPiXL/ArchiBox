//! Full RDNA 2 (GFX10) operand, special-register, 64-bit pair, VOP3 modifier, DPP16, and SDWA decoders (`ISA-01`).

use crate::{Encoding, Instruction};

/// Decoded 9-bit GFX10 source operand (`0..=511`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    /// Scalar general-purpose register `s0..s105`.
    Sgpr(u8),
    /// Vector general-purpose register `v0..v255`.
    Vgpr(u8),
    /// Vector Condition Code low 32 bits (`src == 106`).
    VccLo,
    /// Vector Condition Code high 32 bits (`src == 107`).
    VccHi,
    /// Memory descriptor / LDS offset register `M0` (`src == 124`).
    M0,
    /// Active wave execution mask low 32 bits (`src == 126`).
    ExecLo,
    /// Active wave execution mask high 32 bits (`src == 127`).
    ExecHi,
    /// Null register (`src == 125`, reads 0, discards writes).
    Null,
    /// Scalar Condition Code (`src == 253`).
    Scc,
    /// Inline signed integer constant (`-16..=64`).
    InlineInt(i8),
    /// Inline IEEE-754 float constant stored as raw `f32` bits.
    InlineFloat(u32),
    /// 32-bit trailing literal constant (`src == 255`).
    Literal,
    /// Data-Parallel Primitives 16-bit lane permute (`src == 250`).
    Dpp16,
    /// Data-Parallel Primitives 8-lane permute (`src == 233` or `234`).
    Dpp8,
    /// Sub-Dword Addressing (`src == 249`).
    Sdwa,
    /// Reserved or architecture-specific special source code.
    Special(u8),
}

/// VOP3 output modifier (`omod` field, bits `60:59`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Omod {
    /// Multiply result by `1.0`.
    #[default]
    None,
    /// Multiply result by `2.0`.
    Mul2,
    /// Multiply result by `4.0`.
    Mul4,
    /// Multiply result by `0.5`.
    Div2,
}

/// Decoded VOP3 source/destination modifiers (`abs`, `neg`, `clamp`, `omod`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vop3Mods {
    /// Per-source absolute value flags (`abs[0..3]`).
    pub abs: [bool; 3],
    /// Per-source negation flags (`neg[0..3]`).
    pub neg: [bool; 3],
    /// Output saturation clamp (`[0.0, 1.0]` for float, saturating for int).
    pub clamp: bool,
    /// Output scale modifier.
    pub omod: Omod,
}

/// Decoded DPP16 extension dword (`src0 == 250`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dpp16Ctrl {
    /// Source VGPR index (`0..=255`).
    pub src0_vgpr: u8,
    /// 9-bit DPP lane-swizzle control word.
    pub dpp_ctrl: u16,
    /// 4-bit row write mask.
    pub row_mask: u8,
    /// 4-bit bank write mask.
    pub bank_mask: u8,
    /// Out-of-bounds lanes read `0` when `true`.
    pub bound_ctrl: bool,
    /// Apply `abs` to `src0`.
    pub src0_abs: bool,
    /// Apply `neg` to `src0`.
    pub src0_neg: bool,
}

/// Decoded SDWA extension dword (`src0 == 249`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdwaCtrl {
    /// Source VGPR index (`0..=255`).
    pub src0_vgpr: u8,
    /// Destination byte/word selection (`0..=6`).
    pub dst_sel: u8,
    /// Unused destination bit behavior (`0` pad, `1` sext, `2` preserve).
    pub dst_unused: u8,
    /// Source 0 byte/word selection (`0..=6`).
    pub src0_sel: u8,
    /// Source 1 byte/word selection (`0..=6`).
    pub src1_sel: u8,
    /// Output clamp flag.
    pub clamp: bool,
}

/// 64-bit aligned register pair (`[lo, hi]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegPair {
    /// Even/low 32-bit register index.
    pub lo: u8,
    /// High 32-bit register index (`lo + 1`).
    pub hi: u8,
}

impl RegPair {
    /// Constructs a 64-bit register pair starting at `base`, returning `None` if `base == 255`.
    #[must_use]
    pub const fn from_base(base: u8) -> Option<Self> {
        match base.checked_add(1) {
            Some(hi) => Some(Self { lo: base, hi }),
            None => None,
        }
    }
}

/// Decodes a 9-bit GFX10 source field (`0..=511`) into a typed [`Operand`].
#[must_use]
pub const fn decode_src9(code: u16) -> Operand {
    let low = (code & 0xFF).to_le_bytes()[0];
    if code >= 256 {
        return Operand::Vgpr(low);
    }
    match low {
        0..=105 => Operand::Sgpr(low),
        106 => Operand::VccLo,
        107 => Operand::VccHi,
        124 => Operand::M0,
        125 => Operand::Null,
        126 => Operand::ExecLo,
        127 => Operand::ExecHi,
        128..=192 => Operand::InlineInt((low - 128).cast_signed()),
        193..=208 => Operand::InlineInt(-((low - 192).cast_signed())),
        233 | 234 => Operand::Dpp8,
        240..=248 => Operand::InlineFloat(inline_float_bits(low)),
        249 => Operand::Sdwa,
        250 => Operand::Dpp16,
        253 => Operand::Scc,
        255 => Operand::Literal,
        other => Operand::Special(other),
    }
}

const fn inline_float_bits(code: u8) -> u32 {
    match code {
        240 => 0.5_f32.to_bits(),
        241 => (-0.5_f32).to_bits(),
        242 => 1.0_f32.to_bits(),
        243 => (-1.0_f32).to_bits(),
        244 => 2.0_f32.to_bits(),
        245 => (-2.0_f32).to_bits(),
        246 => 4.0_f32.to_bits(),
        247 => (-4.0_f32).to_bits(),
        _ => (1.0_f32 / core::f32::consts::TAU).to_bits(), // 248: 1 / (2*pi)
    }
}

/// Decodes `abs`, `neg`, `clamp`, and `omod` from a 64-bit VOP3 instruction `(w0, w1)`.
#[must_use]
pub const fn decode_vop3_mods(w0: u32, w1: u32) -> Vop3Mods {
    let abs_bits = (w0 >> 8) & 0x7;
    let clamp = ((w0 >> 15) & 1) != 0;
    let neg_bits = (w1 >> 29) & 0x7;
    let omod = match (w1 >> 27) & 0x3 {
        1 => Omod::Mul2,
        2 => Omod::Mul4,
        3 => Omod::Div2,
        _ => Omod::None,
    };
    Vop3Mods {
        abs: [(abs_bits & 1) != 0, (abs_bits & 2) != 0, (abs_bits & 4) != 0],
        neg: [(neg_bits & 1) != 0, (neg_bits & 2) != 0, (neg_bits & 4) != 0],
        clamp,
        omod,
    }
}

/// Decodes a 32-bit DPP16 extension dword (`w1` when `src0 == 250`).
#[must_use]
pub const fn decode_dpp16(ext: u32) -> Dpp16Ctrl {
    Dpp16Ctrl {
        src0_vgpr: (ext & 0xFF) as u8,
        dpp_ctrl: ((ext >> 8) & 0x1FF) as u16,
        bound_ctrl: ((ext >> 19) & 1) != 0,
        src0_neg: ((ext >> 20) & 1) != 0,
        src0_abs: ((ext >> 21) & 1) != 0,
        bank_mask: ((ext >> 24) & 0xF) as u8,
        row_mask: ((ext >> 28) & 0xF) as u8,
    }
}

/// Decodes a 32-bit SDWA extension dword (`w1` when `src0 == 249`).
#[must_use]
pub const fn decode_sdwa(ext: u32) -> SdwaCtrl {
    SdwaCtrl {
        src0_vgpr: (ext & 0xFF) as u8,
        dst_sel: ((ext >> 8) & 0x7) as u8,
        dst_unused: ((ext >> 11) & 0x3) as u8,
        clamp: ((ext >> 13) & 1) != 0,
        src0_sel: ((ext >> 16) & 0x7) as u8,
        src1_sel: ((ext >> 24) & 0x7) as u8,
    }
}

/// Returns `true` if `insn` is `s_swappc_b64` (`SOP1` opcode `0x1E` on GFX10).
#[must_use]
pub const fn is_swappc_b64(insn: &Instruction) -> bool {
    matches!(insn.encoding, Encoding::Sop1) && insn.opcode == 0x1E
}
