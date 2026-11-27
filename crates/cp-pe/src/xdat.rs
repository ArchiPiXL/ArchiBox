//! `XDAT` blob index and `XBCH` zlib container extractor.

use crate::fssm::{NativeProgram, parse_fssm};
use cp_core::bytes::{read_u32, read_u64, slice_at};
use cp_core::{ParseError, ParseResult};
use flate2::read::ZlibDecoder;
use std::io::Read;

const XDAT_OFFSET: usize = 0x18;
const MAX_XDAT_ENTRIES: usize = 64;
const KIND_NATIVE_XBCH: u32 = 0x0D;
const XBCH_VERSION: u32 = 3;
const XBCH_HEADER_SIZE: usize = 0x18;
const MAX_UNPACKED_BYTES: usize = 16 << 20;

/// Extracts all native GFX10 [`NativeProgram`]s from a `DXIL` part payload.
///
/// Returns an empty vector if the part has no `XDAT` table (standard PC DXIL).
///
/// # Errors
/// Returns [`ParseError`] if an `XDAT` table, `XBCH` stream, or `FSSM` record
/// is malformed.
pub fn extract_native_programs(dxil_part: &[u8]) -> ParseResult<Vec<NativeProgram>> {
    if dxil_part.get(XDAT_OFFSET..XDAT_OFFSET + 4) != Some(b"XDAT") {
        return Ok(Vec::new());
    }
    let count = read_u32(dxil_part, XDAT_OFFSET + 4)? as usize;
    if count > MAX_XDAT_ENTRIES {
        return Err(ParseError::Malformed("XDAT entry count exceeds limit"));
    }
    let mut programs = Vec::new();
    for index in 0..count {
        let entry_offset = XDAT_OFFSET + 12 + index * 12;
        let kind = read_u32(dxil_part, entry_offset)?;
        if kind != KIND_NATIVE_XBCH {
            continue;
        }
        let blob_offset = read_u32(dxil_part, entry_offset + 4)? as usize;
        let blob_size = read_u32(dxil_part, entry_offset + 8)? as usize;
        let xbch = slice_at(dxil_part, blob_offset, blob_size)?;
        let unpacked = unpack_xbch(xbch)?;
        programs.extend(parse_fssm(&unpacked)?);
    }
    Ok(programs)
}

fn unpack_xbch(xbch: &[u8]) -> ParseResult<Vec<u8>> {
    if xbch.get(0..4) != Some(b"XBCH") {
        return Err(ParseError::BadMagic { expected: "XBCH" });
    }
    let version = read_u32(xbch, 4)?;
    if version != XBCH_VERSION {
        return Err(ParseError::Malformed("unsupported XBCH version"));
    }
    let packed_len = usize::try_from(read_u64(xbch, 8)?)
        .map_err(|_| ParseError::Malformed("XBCH packed size overflow"))?;
    let unpacked_len = usize::try_from(read_u64(xbch, 16)?)
        .map_err(|_| ParseError::Malformed("XBCH unpacked size overflow"))?;
    if unpacked_len > MAX_UNPACKED_BYTES {
        return Err(ParseError::Malformed("XBCH unpacked size exceeds limit"));
    }
    let stream = slice_at(xbch, XBCH_HEADER_SIZE, packed_len)?;
    inflate_zlib(stream, unpacked_len)
}

fn inflate_zlib(stream: &[u8], expected_len: usize) -> ParseResult<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(stream);
    let mut out = Vec::with_capacity(expected_len);
    decoder
        .read_to_end(&mut out)
        .map_err(|_| ParseError::DecompressFailed("zlib inflate error in XBCH"))?;
    if out.len() != expected_len {
        return Err(ParseError::DecompressFailed("XBCH unpacked size mismatch"));
    }
    Ok(out)
}
