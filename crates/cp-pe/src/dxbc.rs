//! DXBC container parser (`DXBC` header + `FourCC`-tagged parts).

use core::fmt;
use cp_core::bytes::{array_at, read_u16, read_u32, slice_at};
use cp_core::{ParseError, ParseResult};

const HEADER_SIZE: usize = 0x20;
const MAX_PARTS: usize = 256;

/// Four-byte part identifier inside a DXBC container.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FourCC(pub [u8; 4]);

impl FourCC {
    /// DXIL program part.
    pub const DXIL: Self = Self(*b"DXIL");
    /// Shader statistics / stripped program part.
    pub const STAT: Self = Self(*b"STAT");
    /// Embedded root signature.
    pub const RTS0: Self = Self(*b"RTS0");
    /// Pipeline state validation metadata.
    pub const PSV0: Self = Self(*b"PSV0");
    /// Input signature.
    pub const ISG1: Self = Self(*b"ISG1");
    /// Output signature.
    pub const OSG1: Self = Self(*b"OSG1");
    /// Primitive output signature (mesh shaders).
    pub const PSG1: Self = Self(*b"PSG1");
}

impl fmt::Display for FourCC {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            let ch = if byte.is_ascii_graphic() {
                char::from(byte)
            } else {
                '.'
            };
            write!(f, "{ch}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for FourCC {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FourCC({self})")
    }
}

/// Single parsed part within a [`Container`].
#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    /// Four-character tag identifying the part.
    pub fourcc: FourCC,
    /// Offset of the part header within the container.
    pub offset: usize,
    /// Raw payload bytes of the part.
    pub data: &'a [u8],
}

/// Parsed DXBC container referencing slices of the original buffer.
#[derive(Debug, Clone)]
pub struct Container<'a> {
    /// 16-byte DXBC digest from the container header.
    pub digest: [u8; 16],
    /// Container format `(major, minor)` version.
    pub version: (u16, u16),
    /// All parsed parts in table order.
    pub parts: Vec<Part<'a>>,
}

impl<'a> Container<'a> {
    /// Parses a DXBC container from `raw`.
    ///
    /// # Errors
    /// Returns [`ParseError`] if magic, total length, or any part is invalid.
    pub fn parse(raw: &'a [u8]) -> ParseResult<Self> {
        if raw.get(0..4) != Some(b"DXBC") {
            return Err(ParseError::BadMagic { expected: "DXBC" });
        }
        let digest = array_at::<16>(raw, 4)?;
        let version = (read_u16(raw, 0x14)?, read_u16(raw, 0x16)?);
        let total = read_u32(raw, 0x18)? as usize;
        if total < HEADER_SIZE || total > raw.len() {
            return Err(ParseError::Malformed("container size out of bounds"));
        }
        let body = &raw[..total];
        let count = read_u32(body, 0x1C)? as usize;
        if count > MAX_PARTS {
            return Err(ParseError::Malformed("part count exceeds limit"));
        }
        let mut parts = Vec::with_capacity(count);
        for index in 0..count {
            parts.push(parse_part(body, index)?);
        }
        Ok(Self {
            digest,
            version,
            parts,
        })
    }

    /// Returns the first part matching `fourcc`, if present.
    #[must_use]
    pub fn part(&self, fourcc: FourCC) -> Option<&Part<'a>> {
        self.parts.iter().find(|part| part.fourcc == fourcc)
    }
}

fn parse_part(body: &[u8], index: usize) -> ParseResult<Part<'_>> {
    let table_offset = HEADER_SIZE + index * 4;
    let offset = read_u32(body, table_offset)? as usize;
    let fourcc = FourCC(array_at::<4>(body, offset)?);
    let size = read_u32(body, offset + 4)? as usize;
    let data = slice_at(body, offset + 8, size)?;
    Ok(Part {
        fourcc,
        offset,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::{Container, FourCC};
    use cp_core::ParseResult;

    fn build_dxbc(parts: &[(FourCC, &[u8])]) -> Vec<u8> {
        let table = 0x20 + parts.len() * 4;
        let total: usize = table + parts.iter().map(|(_, p)| 8 + p.len()).sum::<usize>();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"DXBC");
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&u32::try_from(total).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&u32::try_from(parts.len()).unwrap_or(0).to_le_bytes());
        let mut offset = table;
        for (_, data) in parts {
            out.extend_from_slice(&u32::try_from(offset).unwrap_or(0).to_le_bytes());
            offset += 8 + data.len();
        }
        for (fourcc, data) in parts {
            out.extend_from_slice(&fourcc.0);
            out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    #[test]
    fn parses_synthetic_dxbc_parts() -> ParseResult<()> {
        let raw = build_dxbc(&[(FourCC::DXIL, b"abc"), (FourCC::RTS0, b"xy")]);
        let container = Container::parse(&raw)?;
        assert_eq!(container.version, (1, 0));
        assert_eq!(container.parts.len(), 2);
        assert_eq!(container.part(FourCC::DXIL).map(|p| p.data), Some(&b"abc"[..]));
        assert_eq!(container.part(FourCC::RTS0).map(|p| p.data), Some(&b"xy"[..]));
        Ok(())
    }
}
