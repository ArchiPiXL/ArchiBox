//! Zero-panic little-endian binary reading helpers.

use crate::error::{ParseError, ParseResult};

/// Returns a sub-slice `data[offset..offset + len]` with overflow protection.
///
/// # Errors
/// Returns [`ParseError::UnexpectedEof`] if the range overflows or exceeds `data`.
pub fn slice_at(data: &[u8], offset: usize, len: usize) -> ParseResult<&[u8]> {
    let end = offset
        .checked_add(len)
        .ok_or(ParseError::UnexpectedEof { offset, needed: len })?;
    data.get(offset..end)
        .ok_or(ParseError::UnexpectedEof { offset, needed: len })
}

/// Reads a fixed-size byte array `[u8; N]` starting at `offset`.
///
/// # Errors
/// Returns [`ParseError::UnexpectedEof`] if fewer than `N` bytes remain.
pub fn array_at<const N: usize>(data: &[u8], offset: usize) -> ParseResult<[u8; N]> {
    let raw = slice_at(data, offset, N)?;
    let mut out = [0u8; N];
    out.copy_from_slice(raw);
    Ok(out)
}

/// Reads a little-endian `u16` at `offset`.
///
/// # Errors
/// Returns [`ParseError::UnexpectedEof`] if fewer than 2 bytes remain.
pub fn read_u16(data: &[u8], offset: usize) -> ParseResult<u16> {
    Ok(u16::from_le_bytes(array_at::<2>(data, offset)?))
}

/// Reads a little-endian `u32` at `offset`.
///
/// # Errors
/// Returns [`ParseError::UnexpectedEof`] if fewer than 4 bytes remain.
pub fn read_u32(data: &[u8], offset: usize) -> ParseResult<u32> {
    Ok(u32::from_le_bytes(array_at::<4>(data, offset)?))
}

/// Reads a little-endian `u64` at `offset`.
///
/// # Errors
/// Returns [`ParseError::UnexpectedEof`] if fewer than 8 bytes remain.
pub fn read_u64(data: &[u8], offset: usize) -> ParseResult<u64> {
    Ok(u64::from_le_bytes(array_at::<8>(data, offset)?))
}

#[cfg(test)]
mod tests {
    use super::{read_u16, read_u32, read_u64, slice_at};
    use crate::error::ParseError;

    #[test]
    fn reads_little_endian_primitives() -> Result<(), ParseError> {
        let buf = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
        assert_eq!(read_u16(&buf, 0)?, 0x0201);
        assert_eq!(read_u32(&buf, 0)?, 0x0403_0201);
        assert_eq!(read_u64(&buf, 0)?, 0x0807_0605_0403_0201);
        assert_eq!(slice_at(&buf, 2, 3)?, &[0x03, 0x04, 0x05]);
        Ok(())
    }

    #[test]
    fn rejects_out_of_bounds_and_overflow() {
        let buf = [0u8; 4];
        assert!(read_u64(&buf, 0).is_err());
        assert!(slice_at(&buf, usize::MAX, 1).is_err());
    }
}
