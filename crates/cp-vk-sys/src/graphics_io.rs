//! Scene data descriptors, resource upload, MRT/depth target allocation, and RGBA8 readback.

use crate::VkError;
use std::sync::mpsc;
use wgpu::{
    AddressMode, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, Extent3d,
    FilterMode, MapMode, Origin3d, Queue, SamplerDescriptor, TexelCopyBufferInfo,
    TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};

/// Interleaved 3D position + UV vertex uploaded to a Vulkan vertex buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneVertex {
    /// Clip-space `(x, y, z)` coordinates (`z` in `0.0..=1.0`).
    pub pos: [f32; 3],
    /// Normalized `(u, v)` texture coordinates.
    pub uv: [f32; 2],
}

/// 16-byte uniform buffer tint applied in the fragment shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneUniform {
    /// RGBA multiplicative tint.
    pub tint: [f32; 4],
}

/// Source RGBA8 2D texture uploaded for shader sampling.
#[derive(Debug, Clone, Copy)]
pub struct SampledTexture2D<'a> {
    /// `[width, height]` in texels.
    pub dims: [u32; 2],
    /// Tightly packed RGBA8 texel bytes (`width * height * 4`).
    pub rgba8: &'a [u8],
}

/// Full configuration for a Vulkan indexed MRT + depth + textured graphics pass.
#[derive(Debug, Clone, Copy)]
pub struct GraphicsPassSpec<'a> {
    /// Output render target `[width, height]`.
    pub dims: [u32; 2],
    /// Indexed vertex stream.
    pub vertices: &'a [SceneVertex],
    /// 16-bit triangle index stream.
    pub indices: &'a [u16],
    /// Constant / uniform buffer payload.
    pub uniform: SceneUniform,
    /// Sampled 2D texture payload.
    pub texture: SampledTexture2D<'a>,
    /// Enables standard alpha blending on color attachment 0.
    pub enable_blend: bool,
    /// Issues `draw_indexed_indirect` from a GPU indirect buffer instead of direct `draw_indexed`.
    pub use_indirect: bool,
}

/// Readback result containing both MRT `Rgba8Unorm` color attachments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MrtFrame {
    /// Primary lit/textured color attachment (`@location(0)`).
    pub color0: Vec<[u8; 4]>,
    /// Secondary UV/depth G-buffer attachment (`@location(1)`).
    pub color1: Vec<[u8; 4]>,
}

pub(crate) struct SceneResources {
    pub(crate) vb: wgpu::Buffer,
    pub(crate) ib: wgpu::Buffer,
    pub(crate) uniform: wgpu::Buffer,
    pub(crate) indirect: wgpu::Buffer,
    pub(crate) sampled_view: wgpu::TextureView,
    pub(crate) sampler: wgpu::Sampler,
}

pub(crate) struct MrtTargets {
    pub(crate) color0: wgpu::Texture,
    pub(crate) color1: wgpu::Texture,
    pub(crate) depth: wgpu::Texture,
}

pub(crate) fn upload_scene_resources(
    device: &Device,
    queue: &Queue,
    spec: &GraphicsPassSpec<'_>,
) -> SceneResources {
    let vb_bytes: Vec<u8> = spec
        .vertices
        .iter()
        .flat_map(|v| {
            [v.pos[0], v.pos[1], v.pos[2], v.uv[0], v.uv[1]]
                .into_iter()
                .flat_map(f32::to_le_bytes)
        })
        .collect();
    let ib_bytes: Vec<u8> = spec.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
    let u_bytes: Vec<u8> = spec
        .uniform
        .tint
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let idx_count = u32::try_from(spec.indices.len()).unwrap_or(0);
    let ind_bytes: Vec<u8> = [idx_count, 1u32, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let sampled_view = upload_sampled_2d(device, queue, spec);
    let sampler = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        mag_filter: FilterMode::Nearest,
        min_filter: FilterMode::Nearest,
        ..Default::default()
    });
    SceneResources {
        vb: make_buffer(device, queue, &vb_bytes, BufferUsages::VERTEX),
        ib: make_buffer(device, queue, &ib_bytes, BufferUsages::INDEX),
        uniform: make_buffer(device, queue, &u_bytes, BufferUsages::UNIFORM),
        indirect: make_buffer(device, queue, &ind_bytes, BufferUsages::INDIRECT),
        sampled_view,
        sampler,
    }
}

fn upload_sampled_2d(
    device: &Device,
    queue: &Queue,
    spec: &GraphicsPassSpec<'_>,
) -> wgpu::TextureView {
    let [tw, th] = spec.texture.dims;
    let extent = Extent3d {
        width: tw.max(1),
        height: th.max(1),
        depth_or_array_layers: 1,
    };
    let tex = device.create_texture(&TextureDescriptor {
        label: Some("cp-sampled-2d"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        spec.texture.rgba8,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(extent.width * 4),
            rows_per_image: Some(extent.height),
        },
        extent,
    );
    tex.create_view(&TextureViewDescriptor::default())
}

fn make_buffer(device: &Device, queue: &Queue, bytes: &[u8], usage: BufferUsages) -> wgpu::Buffer {
    let aligned = bytes.len().max(4).div_ceil(4) * 4;
    let mut padded = bytes.to_vec();
    padded.resize(aligned, 0);
    let buf = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::try_from(aligned).unwrap_or(4),
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buf, 0, &padded);
    buf
}

pub(crate) fn create_mrt_targets(device: &Device, width: u32, height: u32) -> MrtTargets {
    let extent = Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let mk_color = |label| {
        device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    let depth = device.create_texture(&TextureDescriptor {
        label: Some("cp-depth32f"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Depth32Float,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    MrtTargets {
        color0: mk_color("cp-mrt0"),
        color1: mk_color("cp-mrt1"),
        depth,
    }
}

pub(crate) fn read_texture_rgba8(
    device: &Device,
    queue: &Queue,
    tex: &wgpu::Texture,
    dims: [u32; 2],
) -> Result<Vec<[u8; 4]>, VkError> {
    let [w, h] = dims;
    let padded_row = (w * 4).div_ceil(256) * 256;
    let buf = copy_texture_to_buffer(device, queue, tex, [w, h], padded_row);
    let slice = buf.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(MapMode::Read, move |r| {
        if tx.send(r).is_err() {}
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|e| VkError::new(format!("readback channel error: {e}")))?
        .map_err(|e| VkError::new(format!("map failed: {e}")))?;
    let data = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        let row = y * padded_row as usize;
        pixels.extend_from_slice(data[row..row + (w as usize) * 4].as_chunks::<4>().0);
    }
    drop(data);
    buf.unmap();
    Ok(pixels)
}

fn copy_texture_to_buffer(
    device: &Device,
    queue: &Queue,
    tex: &wgpu::Texture,
    dims: [u32; 2],
    padded_row: u32,
) -> wgpu::Buffer {
    let [w, h] = dims;
    let buf = device.create_buffer(&BufferDescriptor {
        label: Some("cp-mrt-readback"),
        size: u64::from(padded_row) * u64::from(h),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&CommandEncoderDescriptor::default());
    enc.copy_texture_to_buffer(
        TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(h),
            },
        },
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(enc.finish()));
    buf
}
