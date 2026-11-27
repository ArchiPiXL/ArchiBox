//! Pure bit-level classification of GFX10 (RDNA 2) instruction encodings.

use crate::{DecodeError, Encoding};
use cp_core::bytes::read_u32;

const VOP2_LITERAL_OPS: [u16; 6] = [0x20, 0x21, 0x2C, 0x2D, 0x37, 0x38];
const SOPK_SETREG_IMM32: u16 = 0x15;
const EXTRA_VOP_SRCS: [u32; 5] = [0xFF, 0xF9, 0xFA, 0xE9, 0xEA];

/// Decoded header metadata for a single GFX10 instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecodedHeader {
    pub(crate) encoding: Encoding,
    pub(crate) opcode: u16,
    pub(crate) word_count: u8,
}

/// Classifies the instruction starting at `offset` in `code`.
pub(crate) fn classify(code: &[u8], offset: usize) -> Result<DecodedHeader, DecodeError> {
    let w0 = word_at(code, offset, 0)?;
    if (w0 >> 31) == 0 {
        return Ok(classify_vop(w0));
    }
    if (w0 >> 30) == 0b10 {
        return Ok(classify_sop(w0));
    }
    classify_wide(code, offset, w0)
}

pub(crate) fn word_at(code: &[u8], base: usize, index: usize) -> Result<u32, DecodeError> {
    let byte_offset = base + index * 4;
    read_u32(code, byte_offset).map_err(|_| DecodeError {
        offset: base,
        reason: "instruction extends past end of code",
    })
}

fn classify_vop(w0: u32) -> DecodedHeader {
    let src0 = w0 & 0x1FF;
    let has_extra = EXTRA_VOP_SRCS.contains(&src0);
    let extra = u8::from(has_extra);
    match w0 >> 25 {
        0x3F => DecodedHeader {
            encoding: Encoding::Vop1,
            opcode: ((w0 >> 9) & 0xFF) as u16,
            word_count: 1 + extra,
        },
        0x3E => DecodedHeader {
            encoding: Encoding::Vopc,
            opcode: ((w0 >> 17) & 0xFF) as u16,
            word_count: 1 + extra,
        },
        op => {
            let op_u16 = (op & 0x7F) as u16;
            let implicit_lit = u8::from(VOP2_LITERAL_OPS.contains(&op_u16));
            DecodedHeader {
                encoding: Encoding::Vop2,
                opcode: op_u16,
                word_count: 1 + extra.max(implicit_lit),
            }
        }
    }
}

fn classify_sop(w0: u32) -> DecodedHeader {
    let src0 = w0 & 0xFF;
    let src1 = (w0 >> 8) & 0xFF;
    match w0 >> 23 {
        0x17D => DecodedHeader {
            encoding: Encoding::Sop1,
            opcode: ((w0 >> 8) & 0xFF) as u16,
            word_count: 1 + u8::from(src0 == 0xFF),
        },
        0x17E => DecodedHeader {
            encoding: Encoding::Sopc,
            opcode: ((w0 >> 16) & 0x7F) as u16,
            word_count: 1 + u8::from(src0 == 0xFF || src1 == 0xFF),
        },
        0x17F => DecodedHeader {
            encoding: Encoding::Sopp,
            opcode: ((w0 >> 16) & 0x7F) as u16,
            word_count: 1,
        },
        _ if (w0 >> 28) == 0b1011 => {
            let opcode = ((w0 >> 23) & 0x1F) as u16;
            DecodedHeader {
                encoding: Encoding::Sopk,
                opcode,
                word_count: 1 + u8::from(opcode == SOPK_SETREG_IMM32),
            }
        }
        _ => DecodedHeader {
            encoding: Encoding::Sop2,
            opcode: ((w0 >> 23) & 0x7F) as u16,
            word_count: 1 + u8::from(src0 == 0xFF || src1 == 0xFF),
        },
    }
}

fn classify_wide(code: &[u8], offset: usize, w0: u32) -> Result<DecodedHeader, DecodeError> {
    let tag = w0 >> 26;
    if tag <= 0x36 {
        classify_wide_alu(code, offset, w0, tag)
    } else {
        classify_wide_mem(code, offset, w0, tag)
    }
}

fn classify_wide_alu(
    code: &[u8],
    offset: usize,
    w0: u32,
    tag: u32,
) -> Result<DecodedHeader, DecodeError> {
    match tag {
        0x32 => Ok(header(Encoding::Vintrp, (w0 >> 16) & 0x3, 1)),
        0x33 => Ok(header(Encoding::Vop3p, (w0 >> 16) & 0x7F, vop3_len(code, offset)?)),
        0x35 => Ok(header(Encoding::Vop3, (w0 >> 16) & 0x3FF, vop3_len(code, offset)?)),
        0x36 => Ok(header(Encoding::Ds, (w0 >> 18) & 0xFF, 2)),
        _ => Err(DecodeError {
            offset,
            reason: "unknown GFX10 encoding",
        }),
    }
}

fn classify_wide_mem(
    code: &[u8],
    offset: usize,
    w0: u32,
    tag: u32,
) -> Result<DecodedHeader, DecodeError> {
    match tag {
        0x37 => classify_flat(offset, w0),
        0x38 => Ok(header(Encoding::Mubuf, ((w0 >> 18) & 0x7F) | (((w0 >> 25) & 1) << 7), 2)),
        0x3A => classify_mtbuf(code, offset, w0),
        0x3C => Ok(header(
            Encoding::Mimg,
            ((w0 >> 18) & 0x7F) | ((w0 & 1) << 7),
            2 + (((w0 >> 1) & 3) as u8),
        )),
        0x3D => Ok(header(Encoding::Smem, (w0 >> 18) & 0xFF, 2)),
        0x3E => Ok(header(Encoding::Exp, 0, 2)),
        _ => Err(DecodeError {
            offset,
            reason: "unknown GFX10 encoding",
        }),
    }
}

fn classify_flat(offset: usize, w0: u32) -> Result<DecodedHeader, DecodeError> {
    let encoding = match (w0 >> 14) & 3 {
        0 => Encoding::Flat,
        1 => Encoding::Scratch,
        2 => Encoding::Global,
        _ => {
            return Err(DecodeError {
                offset,
                reason: "reserved FLAT segment",
            });
        }
    };
    Ok(header(encoding, (w0 >> 18) & 0x7F, 2))
}

fn classify_mtbuf(code: &[u8], offset: usize, w0: u32) -> Result<DecodedHeader, DecodeError> {
    let w1 = word_at(code, offset, 1)?;
    let opcode = ((w0 >> 16) & 0x7) | (((w1 >> 21) & 1) << 3);
    Ok(header(Encoding::Mtbuf, opcode, 2))
}

fn vop3_len(code: &[u8], offset: usize) -> Result<u8, DecodeError> {
    let w1 = word_at(code, offset, 1)?;
    let has_lit = [w1, w1 >> 9, w1 >> 18].into_iter().any(|s| (s & 0x1FF) == 0xFF);
    Ok(2 + u8::from(has_lit))
}

const fn header(encoding: Encoding, opcode: u32, word_count: u8) -> DecodedHeader {
    DecodedHeader {
        encoding,
        opcode: (opcode & 0x3FF) as u16,
        word_count,
    }
}
