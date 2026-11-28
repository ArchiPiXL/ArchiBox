//! Pure, zero-allocation RDNA 2 (GFX10) instruction decoder.
//!
//! Follows control flow from offset 0 rather than linearly sweeping trailing
//! constant tables. Every decoded [`Instruction`] is `Copy` (up to 5 dwords).

mod decode;
mod encoding;
mod flow;
pub mod operands;

pub use decode::decode_program;
pub use operands::{
    Dpp16Ctrl, Omod, Operand, RegPair, SdwaCtrl, Vop3Mods, decode_dpp16, decode_sdwa, decode_src9,
    decode_vop3_mods, is_swappc_b64,
};

use core::fmt;

/// Maximum dwords in a single GFX10 instruction (MIMG with 3 NSA words).
pub const MAX_WORDS: usize = 5;

/// GFX10 instruction encoding family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Encoding {
    /// 2-operand scalar ALU.
    Sop2,
    /// Scalar ALU with 16-bit inline constant.
    Sopk,
    /// 1-operand scalar ALU.
    Sop1,
    /// Scalar comparison.
    Sopc,
    /// Scalar control/misc with 16-bit immediate.
    Sopp,
    /// Scalar memory load/store/atomic.
    Smem,
    /// 2-operand vector ALU (32-bit encoding).
    Vop2,
    /// 1-operand vector ALU (32-bit encoding).
    Vop1,
    /// Vector comparison (32-bit encoding).
    Vopc,
    /// 3-operand / extended vector ALU (64-bit encoding).
    Vop3,
    /// Packed 16-bit vector ALU (64-bit encoding).
    Vop3p,
    /// Pixel attribute interpolation.
    Vintrp,
    /// Local/global data share (LDS/GDS).
    Ds,
    /// Untyped buffer load/store.
    Mubuf,
    /// Typed buffer load/store.
    Mtbuf,
    /// Image load/store/sample/BVH intersect.
    Mimg,
    /// Shader export (`exp`).
    Exp,
    /// Flat memory access.
    Flat,
    /// Global memory access.
    Global,
    /// Scratch memory access.
    Scratch,
}

/// Inline buffer holding 1..=5 decoded GFX10 dwords without heap allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordBuf {
    words: [u32; MAX_WORDS],
    len: u8,
}

impl WordBuf {
    /// Creates an inline word buffer from raw words and active length.
    #[must_use]
    pub const fn new(words: [u32; MAX_WORDS], len: u8) -> Self {
        Self { words, len }
    }
}

/// Decoded GFX10 instruction stored inline without heap allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    /// Byte offset from the start of the shader program.
    pub offset: usize,
    /// Encoding family.
    pub encoding: Encoding,
    /// Raw opcode within `encoding`.
    pub opcode: u16,
    buf: WordBuf,
}

impl Instruction {
    /// Constructs an instruction from its offset, encoding, opcode, and words.
    #[must_use]
    pub const fn new(offset: usize, encoding: Encoding, opcode: u16, buf: WordBuf) -> Self {
        Self {
            offset,
            encoding,
            opcode,
            buf,
        }
    }

    /// Returns the instruction's dwords (length 1..=5).
    #[must_use]
    pub fn words(&self) -> &[u32] {
        &self.buf.words[..usize::from(self.buf.len)]
    }

    /// Byte length of this instruction (`words().len() * 4`).
    #[must_use]
    pub const fn byte_len(&self) -> usize {
        (self.buf.len as usize) * 4
    }
}

/// Failure returned when decoding GFX10 machine code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    /// Byte offset where decoding failed.
    pub offset: usize,
    /// Human-readable reason.
    pub reason: &'static str,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "GFX10 decode error at {:#x}: {}",
            self.offset, self.reason
        )
    }
}

impl std::error::Error for DecodeError {}
