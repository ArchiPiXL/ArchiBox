//! Headless GPU screenshot recorder and AI-readable visual regression manifest.
//!
//! Renders offscreen on Vulkan without any X11/Wayland display server, writes
//! periodic PNG screenshots, and records per-shader BLAKE3 hashes and coverage
//! metrics so regressions and faulty shaders are flagged automatically.

use crate::GpuEngine;
use crate::png::encode_rgba8_png;
use cp_core::{content_hash, hash_hex};
use cp_vk_sys::VkError;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// Input specification for rendering and optionally snapshotting a single frame.
#[derive(Debug, Clone, Copy)]
pub struct RenderFrameRequest<'a> {
    /// Zero-based frame counter used for periodic capture cadence.
    pub frame_index: u32,
    /// Human-readable shader/pass identifier written to filename & manifest.
    pub shader_tag: &'a str,
    /// Vertex shader SPIR-V 1.6 words.
    pub vs_spirv: &'a [u32],
    /// Fragment/pixel shader SPIR-V 1.6 words.
    pub ps_spirv: &'a [u32],
    /// Offscreen target dimensions `[width, height]`.
    pub dims: [u32; 2],
}

/// Deterministic visual telemetry for one captured headless GPU frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSnapshot {
    /// Captured frame index.
    pub frame_index: u32,
    /// Shader/pass tag associated with this screenshot.
    pub shader_tag: String,
    /// Rendered target dimensions `[width, height]`.
    pub dims: [u32; 2],
    /// Deterministic BLAKE3 hex digest of the RGBA8 framebuffer.
    pub blake3_hex: String,
    /// Count of pixels with at least one non-zero RGB channel.
    pub non_black_pixels: usize,
    /// Path to the saved PNG screenshot on disk.
    pub png_path: PathBuf,
}

/// Periodic headless screenshot recorder writing PNG frames and a JSONL manifest.
#[derive(Debug, Clone)]
pub struct ScreenshotRecorder {
    out_dir: PathBuf,
    every_n_frames: u32,
}

impl ScreenshotRecorder {
    /// Creates a recorder saving screenshots to `out_dir` every `every_n_frames` (min 1).
    #[must_use]
    pub fn new(out_dir: PathBuf, every_n_frames: u32) -> Self {
        Self {
            out_dir,
            every_n_frames: every_n_frames.max(1),
        }
    }

    /// Renders `req` offscreen and writes a PNG + manifest entry when the frame
    /// falls on the periodic capture interval.
    ///
    /// # Errors
    /// Returns [`VkError`] if Vulkan rendering or file output fails.
    pub fn capture_frame(
        &self,
        engine: &GpuEngine,
        req: &RenderFrameRequest<'_>,
    ) -> Result<Option<FrameSnapshot>, VkError> {
        if !req.frame_index.is_multiple_of(self.every_n_frames) {
            return Ok(None);
        }
        let pixels = engine.render_triangle(req.vs_spirv, req.ps_spirv, req.dims)?;
        let raw_bytes: Vec<u8> = pixels.iter().flat_map(|px| *px).collect();
        let blake3_hex = hash_hex(&content_hash(&raw_bytes));
        let non_black_pixels = pixels
            .iter()
            .filter(|px| px[0] > 0 || px[1] > 0 || px[2] > 0)
            .count();

        fs::create_dir_all(&self.out_dir).map_err(|e| VkError {
            message: format!("create screenshot dir failed: {e}"),
        })?;
        let png_path = self
            .out_dir
            .join(format!("frame_{:04}_{}.png", req.frame_index, req.shader_tag));
        let png_bytes = encode_rgba8_png(req.dims, &pixels).map_err(|message| VkError { message })?;
        fs::write(&png_path, png_bytes).map_err(|e| VkError {
            message: format!("write screenshot failed: {e}"),
        })?;

        let snap = FrameSnapshot {
            frame_index: req.frame_index,
            shader_tag: req.shader_tag.to_owned(),
            dims: req.dims,
            blake3_hex,
            non_black_pixels,
            png_path,
        };
        self.append_manifest(&snap)?;
        Ok(Some(snap))
    }

    fn append_manifest(&self, snap: &FrameSnapshot) -> Result<(), VkError> {
        let manifest_path = self.out_dir.join("manifest.jsonl");
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&manifest_path)
            .map_err(|e| VkError {
                message: format!("open manifest failed: {e}"),
            })?;
        writeln!(
            file,
            "{{\"frame\":{},\"shader\":\"{}\",\"dims\":[{},{}],\"blake3\":\"{}\",\"non_black\":{},\"png\":\"{}\"}}",
            snap.frame_index,
            escape_json(&snap.shader_tag),
            snap.dims[0],
            snap.dims[1],
            snap.blake3_hex,
            snap.non_black_pixels,
            escape_json(&snap.png_path.display().to_string())
        )
        .map_err(|e| VkError {
            message: format!("write manifest failed: {e}"),
        })
    }
}

fn escape_json(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}
