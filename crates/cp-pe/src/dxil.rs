//! DXIL program header parser for `DXIL` / `STAT` container parts.

use cp_core::bytes::{read_u32, slice_at};
use cp_core::{ParseError, ParseResult};

const LLVM_MAGIC: [u8; 4] = [0x42, 0x43, 0xC0, 0xDE];
const MIN_PROGRAM_BYTES: usize = 24;

/// High-level DXIL shader stage encoded in the program version header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderKind {
    /// Pixel shader.
    Pixel,
    /// Vertex shader.
    Vertex,
    /// Geometry shader.
    Geometry,
    /// Hull shader.
    Hull,
    /// Domain shader.
    Domain,
    /// Compute shader.
    Compute,
    /// Shader library.
    Library,
    /// Mesh shader.
    Mesh,
    /// Amplification shader.
    Amplification,
    /// Ray-tracing or other shader kind code.
    Other(u16),
}

impl ShaderKind {
    const fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Pixel,
            1 => Self::Vertex,
            2 => Self::Geometry,
            3 => Self::Hull,
            4 => Self::Domain,
            5 => Self::Compute,
            6 => Self::Library,
            13 => Self::Mesh,
            14 => Self::Amplification,
            other => Self::Other(other),
        }
    }
}

/// Xbox-specific extensions detected around the LLVM bitcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XboxExtras {
    /// Prefix begins with an `XDAT` blob index table.
    pub has_xdat: bool,
    /// Trailer contains an `xbop` compiler options blob.
    pub has_xbop: bool,
}

/// Parsed DXIL program header and sub-slices.
#[derive(Debug, Clone)]
pub struct DxilProgram<'a> {
    /// Shader stage kind.
    pub kind: ShaderKind,
    /// Shader model `(major, minor)`.
    pub shader_model: (u8, u8),
    /// DXIL version word.
    pub dxil_version: u32,
    /// Embedded LLVM bitcode slice.
    pub bitcode: &'a [u8],
    /// Bytes between the 24-byte header and bitcode (holds `XDAT` on Xbox).
    pub prefix: &'a [u8],
    /// Bytes after bitcode up to the declared program size.
    pub trailer: &'a [u8],
}

impl<'a> DxilProgram<'a> {
    /// Parses a DXIL program from a `DXIL` or `STAT` part payload.
    ///
    /// # Errors
    /// Returns [`ParseError`] if headers, magic, or offsets are invalid.
    pub fn parse(part: &'a [u8]) -> ParseResult<Self> {
        let version = read_u32(part, 0)?;
        let size_dwords = read_u32(part, 4)? as usize;
        let total = size_dwords
            .checked_mul(4)
            .filter(|&sz| sz >= MIN_PROGRAM_BYTES && sz <= part.len())
            .ok_or(ParseError::Malformed("DXIL program size out of range"))?;
        let body = &part[..total];
        if body.get(8..12) != Some(b"DXIL") {
            return Err(ParseError::BadMagic { expected: "DXIL" });
        }
        let dxil_version = read_u32(body, 12)?;
        let bitcode_offset = read_u32(body, 16)? as usize;
        let bitcode_len = read_u32(body, 20)? as usize;
        let bitcode_start = bitcode_offset
            .checked_add(8)
            .filter(|&start| start >= MIN_PROGRAM_BYTES)
            .ok_or(ParseError::Malformed("invalid DXIL bitcode offset"))?;
        let bitcode = slice_at(body, bitcode_start, bitcode_len)?;
        if bitcode.get(0..4) != Some(&LLVM_MAGIC) {
            return Err(ParseError::BadMagic {
                expected: "LLVM bitcode",
            });
        }
        let kind_raw = u16::try_from(version >> 16)
            .map_err(|_| ParseError::Malformed("invalid shader kind"))?;
        Ok(Self {
            kind: ShaderKind::from_raw(kind_raw),
            shader_model: (((version >> 4) & 0xF) as u8, (version & 0xF) as u8),
            dxil_version,
            bitcode,
            prefix: &body[MIN_PROGRAM_BYTES..bitcode_start],
            trailer: &body[bitcode_start + bitcode_len..],
        })
    }

    /// Detects Xbox-specific `XDAT` and `xbop` sections.
    #[must_use]
    pub fn xbox_extras(&self) -> XboxExtras {
        XboxExtras {
            has_xdat: self.prefix.starts_with(b"XDAT"),
            has_xbop: self.trailer.windows(4).any(|win| win == b"xbop"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DxilProgram, LLVM_MAGIC, ShaderKind, XboxExtras};
    use cp_core::ParseResult;

    #[test]
    fn detects_xbox_xdat_and_xbop() -> ParseResult<()> {
        let mut bitcode = LLVM_MAGIC.to_vec();
        bitcode.extend_from_slice(&[0x55; 8]);
        let xdat = b"XDAT\x00\x00\x00\x00";
        let trailer = b"xbop\x00\x00\x00\x00";
        let total = 24 + xdat.len() + bitcode.len() + trailer.len();
        let mut raw = Vec::with_capacity(total);
        raw.extend_from_slice(&((5u32 << 16) | 0x65).to_le_bytes());
        raw.extend_from_slice(&u32::try_from(total / 4).unwrap_or(0).to_le_bytes());
        raw.extend_from_slice(b"DXIL");
        raw.extend_from_slice(&0x105u32.to_le_bytes());
        raw.extend_from_slice(&u32::try_from(16 + xdat.len()).unwrap_or(0).to_le_bytes());
        raw.extend_from_slice(&u32::try_from(bitcode.len()).unwrap_or(0).to_le_bytes());
        raw.extend_from_slice(xdat);
        raw.extend_from_slice(&bitcode);
        raw.extend_from_slice(trailer);

        let prog = DxilProgram::parse(&raw)?;
        assert_eq!(prog.kind, ShaderKind::Compute);
        assert_eq!(prog.shader_model, (6, 5));
        assert_eq!(
            prog.xbox_extras(),
            XboxExtras {
                has_xdat: true,
                has_xbop: true,
            }
        );
        Ok(())
    }
}
