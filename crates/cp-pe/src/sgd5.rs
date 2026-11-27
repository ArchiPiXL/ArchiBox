//! `SGD5` shader archive scanner and raw-deflate record unpacker.

use cp_core::bytes::{read_u32, slice_at};
use cp_core::{ParseError, ParseResult};
use flate2::read::DeflateDecoder;
use memchr::memmem;
use std::io::Read;

const RECORD_MARKER: [u8; 4] = 0x000D_DCE7_u32.to_le_bytes();
const MAX_UNPACKED_BYTES: usize = 64 << 20;

/// Single compressed shader record located inside an `SGD5` shader archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sgd5Record<'a> {
    /// Byte offset of the `0x000DDCE7` marker within the archive.
    pub offset: usize,
    /// Optional ASCII shader name preceding the record header.
    pub name: Option<&'a str>,
    /// Engine record kind tag byte.
    pub kind: u8,
    packed: &'a [u8],
    unpacked_size: usize,
}

impl Sgd5Record<'_> {
    /// Decompresses the raw-deflate shader container bytes.
    ///
    /// # Errors
    /// Returns [`ParseError::DecompressFailed`] if the deflate stream is corrupt
    /// or does not match the declared unpacked size.
    pub fn unpack(&self) -> ParseResult<Vec<u8>> {
        let mut decoder = DeflateDecoder::new(self.packed);
        let mut out = Vec::with_capacity(self.unpacked_size);
        decoder
            .read_to_end(&mut out)
            .map_err(|_| ParseError::DecompressFailed("deflate error in SGD5 record"))?;
        if out.len() != self.unpacked_size {
            return Err(ParseError::DecompressFailed("SGD5 unpacked size mismatch"));
        }
        Ok(out)
    }
}

/// Scans `archive` for all valid `SGD5` shader records in file order.
#[must_use]
pub fn scan_records(archive: &[u8]) -> Vec<Sgd5Record<'_>> {
    memmem::find_iter(archive, &RECORD_MARKER)
        .filter_map(|marker_at| parse_record(archive, marker_at))
        .collect()
}

fn parse_record(archive: &[u8], marker_at: usize) -> Option<Sgd5Record<'_>> {
    let before = marker_at.checked_sub(4)?;
    let n = read_u32(archive, before).ok()? as usize;
    let repeated = read_u32(archive, marker_at + 4).ok()? as usize;
    let unpacked_size = read_u32(archive, marker_at + 8).ok()? as usize;
    if repeated != n || n < 12 || unpacked_size > MAX_UNPACKED_BYTES {
        return None;
    }
    let nul = marker_at.checked_sub(6)?;
    let packed = slice_at(archive, marker_at + 12, n - 12).ok()?;
    let name = if archive[nul] == 0 {
        extract_name(archive, nul)
    } else {
        None
    };
    Some(Sgd5Record {
        offset: marker_at,
        name,
        kind: archive[marker_at - 5],
        packed,
        unpacked_size,
    })
}

fn extract_name(archive: &[u8], nul: usize) -> Option<&str> {
    let run_start = archive[..nul]
        .iter()
        .rposition(|byte| !byte.is_ascii_graphic())
        .map_or(0, |pos| pos + 1);
    let len_pos = (run_start.saturating_sub(1)..nul)
        .find(|&pos| usize::from(archive[pos]) == nul - pos)?;
    core::str::from_utf8(&archive[len_pos + 1..nul]).ok()
}

#[cfg(test)]
mod tests {
    use super::scan_records;
    use cp_core::ParseResult;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    #[test]
    fn scans_and_unpacks_synthetic_sgd5_record() -> ParseResult<()> {
        let payload = b"DXBC_TEST_PAYLOAD";
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        let _ = encoder.write_all(payload);
        let packed = encoder.finish().unwrap_or_default();
        let n = u32::try_from(packed.len() + 12).unwrap_or(0);
        let name = b"CS_Test_001_Wrapped";
        let mut archive = vec![0x00, u8::try_from(name.len() + 1).unwrap_or(0)];
        archive.extend_from_slice(name);
        archive.extend_from_slice(&[0, 0x3C]);
        for word in [n, 0x000D_DCE7, n, u32::try_from(payload.len()).unwrap_or(0)] {
            archive.extend_from_slice(&word.to_le_bytes());
        }
        archive.extend_from_slice(&packed);

        let records = scan_records(&archive);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].name, Some("CS_Test_001_Wrapped"));
        assert_eq!(records[0].unpack()?, payload);
        Ok(())
    }
}
