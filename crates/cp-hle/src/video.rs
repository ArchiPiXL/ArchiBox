//! Pure zero-`unsafe` video container parser (`bink2*` / Media Foundation) & BT.709 YUV420→RGBA8 converter (`VID-01`).

/// Parsed Bink 2 (`KB2*`) cutscene container header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bink2Header {
    /// Total video frames in the stream.
    pub frame_count: u32,
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Frame rate numerator (e.g. `30000` or `60`).
    pub fps_num: u32,
    /// Frame rate denominator (e.g. `1001` or `1`).
    pub fps_den: u32,
}

impl Bink2Header {
    /// Parses a 36-byte Bink 2 (`"KB2"`) header.
    ///
    /// # Errors
    /// Returns an error string if the magic is not `"KB2"` or the buffer is truncated.
    pub fn parse(data: &[u8]) -> Result<Self, &'static str> {
        if data.len() < 36 || &data[0..3] != b"KB2" {
            return Err("invalid Bink 2 (KB2) header");
        }
        let u32_at = |off: usize| -> Result<u32, &'static str> {
            let arr: [u8; 4] = data[off..off + 4]
                .try_into()
                .map_err(|_| "Bink 2 header truncated")?;
            Ok(u32::from_le_bytes(arr))
        };
        let frame_count = u32_at(8)?;
        let width = u32_at(20)?;
        let height = u32_at(24)?;
        let fps_num = u32_at(28)?.max(1);
        let fps_den = u32_at(32)?.max(1);
        Ok(Self {
            frame_count,
            width,
            height,
            fps_num,
            fps_den,
        })
    }

    /// Returns the duration of one video frame in microseconds.
    #[must_use]
    pub const fn frame_duration_us(&self) -> u64 {
        let num = self.fps_den as u64 * 1_000_000;
        let den = if self.fps_num == 0 {
            1
        } else {
            self.fps_num as u64
        };
        num / den
    }
}

/// Converts planar 8-bit BT.709 YUV420 (`y_plane`, `u_plane`, `v_plane`) into packed `RGBA8`.
#[must_use]
pub fn yuv420_to_rgba8(y_plane: &[u8], u_plane: &[u8], v_plane: &[u8], dims: [u32; 2]) -> Vec<[u8; 4]> {
    let [width, height] = [dims[0] as usize, dims[1] as usize];
    let cw = width.div_ceil(2);
    let mut out = vec![[0u8, 0, 0, 255]; width.saturating_mul(height)];
    for py in 0..height {
        for px in 0..width {
            let y_val = f32::from(y_plane.get(py * width + px).copied().unwrap_or(16));
            let c_idx = (py / 2) * cw + (px / 2);
            let u_val = f32::from(u_plane.get(c_idx).copied().unwrap_or(128)) - 128.0;
            let v_val = f32::from(v_plane.get(c_idx).copied().unwrap_or(128)) - 128.0;
            let y_lin = (y_val - 16.0) * 1.164_383;
            let r = clamp_u8(y_lin + 1.792_741 * v_val);
            let g = clamp_u8(y_lin - 0.213_249 * u_val - 0.532_909 * v_val);
            let b = clamp_u8(y_lin + 2.112_402 * u_val);
            out[py * width + px] = [r, g, b, 255];
        }
    }
    out
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp_u8(val: f32) -> u8 {
    val.round().clamp(0.0, 255.0) as u8
}
