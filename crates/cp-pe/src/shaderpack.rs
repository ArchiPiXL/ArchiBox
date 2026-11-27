//! `PS\0\x09` shader pack parser (Xbox Series pipeline cache).

use cp_core::bytes::{read_u32, slice_at};
use cp_core::{ParseError, ParseResult};

const MAGIC: &[u8; 4] = b"PS\0\x09";
const HEADER_SIZE: usize = 0x80;
const GRAPHICS_SIZE: usize = 0x70;
const COMPUTE_SIZE: usize = 0x18;

/// Parsed `PS\0\x09` shader pack header and validated table counts.
#[derive(Debug, Clone)]
pub struct ShaderPack<'a> {
    /// Console driver build string from header `+0x04..+0x24`.
    pub driver: &'a str,
    /// Compiler version string from header `+0x24..+0x48`.
    pub compiler: &'a str,
    /// Number of graphics pipeline records.
    pub graphics_count: usize,
    /// Number of compute pipeline records.
    pub compute_count: usize,
    /// Number of metadata/packet blobs.
    pub blob_count: usize,
    /// Number of native GPU program blobs.
    pub program_count: usize,
}

impl<'a> ShaderPack<'a> {
    /// Parses and bounds-checks a `PS\0\x09` shader pack.
    ///
    /// # Errors
    /// Returns [`ParseError`] if magic, header, or tables are invalid.
    pub fn parse(file: &'a [u8]) -> ParseResult<Self> {
        if file.get(0..4) != Some(MAGIC.as_slice()) {
            return Err(ParseError::BadMagic { expected: "PS\\0\\x09" });
        }
        let header = slice_at(file, 0, HEADER_SIZE)?;
        let driver = cstr_lossy(slice_at(header, 0x04, 32)?);
        let compiler = cstr_lossy(slice_at(header, 0x24, 36)?);
        let ng = read_u32(header, 0x50)? as usize;
        let nc = read_u32(header, 0x54)? as usize;
        let nb = read_u32(header, 0x58)? as usize;
        let np = read_u32(header, 0x5C)? as usize;
        let blob_bytes = read_u32(header, 0x60)? as usize;
        let prog_bytes = read_u32(header, 0x64)? as usize;

        let mut at = HEADER_SIZE;
        let _gfx = take_checked(file, &mut at, ng.saturating_mul(GRAPHICS_SIZE))?;
        let _cmp = take_checked(file, &mut at, nc.saturating_mul(COMPUTE_SIZE))?;
        let blob_tbl = take_checked(file, &mut at, nb.saturating_mul(8))?;
        let prog_tbl = take_checked(file, &mut at, np.saturating_mul(8))?;
        let blob_data = take_checked(file, &mut at, blob_bytes)?;
        let prog_data = take_checked(file, &mut at, prog_bytes)?;
        verify_table(blob_tbl, blob_data.len())?;
        verify_table(prog_tbl, prog_data.len())?;

        Ok(Self {
            driver,
            compiler,
            graphics_count: ng,
            compute_count: nc,
            blob_count: nb,
            program_count: np,
        })
    }
}

fn take_checked<'a>(file: &'a [u8], cursor: &mut usize, len: usize) -> ParseResult<&'a [u8]> {
    let part = slice_at(file, *cursor, len)?;
    *cursor += len;
    Ok(part)
}

fn verify_table(entries: &[u8], data_len: usize) -> ParseResult<()> {
    for chunk in entries.as_chunks::<8>().0 {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
        let len = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        let end = off
            .checked_add(len)
            .ok_or(ParseError::Malformed("table entry overflow"))?;
        if end > data_len {
            return Err(ParseError::Malformed("table entry exceeds data section"));
        }
    }
    Ok(())
}

fn cstr_lossy(raw: &[u8]) -> &str {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    core::str::from_utf8(&raw[..end]).unwrap_or("?")
}
