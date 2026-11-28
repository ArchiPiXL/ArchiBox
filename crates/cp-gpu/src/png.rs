//! Zero-dependency pure-Rust RGBA8 PNG encoder for headless GPU screenshots.
//!
//! Produces standard 8-bit RGBA PNG files (`IHDR` + stored zlib `IDAT` + `IEND`)
//! directly readable by vision AI models, browsers, and image viewers.

const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_STORED_BLOCK: usize = 65_535;

/// Encodes `pixels` (`[R, G, B, A]`, row-major) of `dims` (`[width, height]`) into PNG bytes.
///
/// # Errors
/// Returns an error if `pixels.len()` does not match `width * height`.
pub fn encode_rgba8_png(dims: [u32; 2], pixels: &[[u8; 4]]) -> Result<Vec<u8>, String> {
    let [width, height] = dims;
    let expected = (width as usize).saturating_mul(height as usize);
    if pixels.len() != expected {
        return Err(format!(
            "PNG pixel count mismatch: got {}, expected {expected} ({width}x{height})",
            pixels.len()
        ));
    }
    let row_bytes = (width as usize).saturating_mul(4);
    let mut raw = Vec::with_capacity((height as usize).saturating_mul(row_bytes + 1));
    for row in 0..(height as usize) {
        raw.push(0); // PNG filter type 0 (None)
        let start = row * (width as usize);
        let end = start + (width as usize);
        for px in &pixels[start..end] {
            raw.extend_from_slice(px);
        }
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, deflate, filter 0, non-interlaced

    let idat = zlib_stored(&raw);
    let mut out = Vec::with_capacity(PNG_SIG.len() + ihdr.len() + idat.len() + 48);
    out.extend_from_slice(&PNG_SIG);
    write_chunk(&mut out, *b"IHDR", &ihdr);
    write_chunk(&mut out, *b"IDAT", &idat);
    write_chunk(&mut out, *b"IEND", &[]);
    Ok(out)
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 16);
    out.extend_from_slice(&[0x78, 0x01]); // zlib header (deflate, no compression)
    if raw.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    } else {
        let total = raw.chunks(MAX_STORED_BLOCK).len();
        for (idx, chunk) in raw.chunks(MAX_STORED_BLOCK).enumerate() {
            let is_final = idx + 1 == total;
            out.push(u8::from(is_final));
            let len_u16 = u16::try_from(chunk.len()).unwrap_or(u16::MAX);
            out.extend_from_slice(&len_u16.to_le_bytes());
            out.extend_from_slice(&(!len_u16).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn write_chunk(out: &mut Vec<u8>, tag: [u8; 4], payload: &[u8]) {
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(&tag);
    out.extend_from_slice(payload);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let mut s1 = 1_u32;
    let mut s2 = 0_u32;
    for &b in data {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) + s1
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
