//! 100% safe Vulkan offscreen graphics render pass (`VS` + `PS` SPIR-V -> RGBA8).

use crate::VkError;
use std::borrow::Cow;
use std::sync::mpsc;
use wgpu::{
    BufferDescriptor, BufferUsages, Color, ColorTargetState, CommandEncoderDescriptor, Device,
    Extent3d, FragmentState, LoadOp, MapMode, Operations, PipelineCompilationOptions, Queue,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor,
    ShaderModuleDescriptor, ShaderSource, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    VertexState,
};

pub(crate) fn render_triangle(
    device: &Device,
    queue: &Queue,
    shaders: (&[u32], &[u32]),
    dims: [u32; 2],
) -> Result<Vec<[u8; 4]>, VkError> {
    let (width, height) = (dims[0].max(1), dims[1].max(1));
    let padded_row = (width * 4).div_ceil(256) * 256;
    let buf_size = u64::from(padded_row) * u64::from(height);

    let texture = device.create_texture(&TextureDescriptor {
        label: Some("cp-rt"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let staging = device.create_buffer(&BufferDescriptor {
        label: Some("cp-rt-readback"),
        size: buf_size,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    submit_triangle_pass(device, queue, shaders, (&texture, &staging, padded_row));
    read_rgba8(device, &staging, (width, height, padded_row))
}

pub(crate) fn create_triangle_pipeline(
    device: &Device,
    shaders: (&[u32], &[u32]),
    format: TextureFormat,
) -> wgpu::RenderPipeline {
    let vs = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("cp-vs"),
        source: ShaderSource::SpirV(Cow::Borrowed(shaders.0)),
    });
    let ps = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("cp-ps"),
        source: ShaderSource::SpirV(Cow::Borrowed(shaders.1)),
    });
    let color_targets = [Some(ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("cp-gfx"),
        layout: None,
        vertex: VertexState {
            module: &vs,
            entry_point: Some("main"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(FragmentState {
            module: &ps,
            entry_point: Some("main"),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &color_targets,
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn submit_triangle_pass(
    device: &Device,
    queue: &Queue,
    shaders: (&[u32], &[u32]),
    targets: (&wgpu::Texture, &wgpu::Buffer, u32),
) {
    let (texture, staging, padded_row) = targets;
    let pipeline = create_triangle_pipeline(device, shaders, TextureFormat::Rgba8Unorm);
    let view = texture.create_view(&TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("cp-pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: staging,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit(Some(encoder.finish()));
}

fn read_rgba8(
    device: &Device,
    staging: &wgpu::Buffer,
    dims: (u32, u32, u32),
) -> Result<Vec<[u8; 4]>, VkError> {
    let (width, height, padded_row) = dims;
    let slice = staging.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|err| VkError::new(format!("render readback channel error: {err}")))?
        .map_err(|err| VkError::new(format!("render buffer map failed: {err}")))?;
    let raw = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_row as usize;
        let row_slice = &raw[start..start + (width as usize) * 4];
        for &px in row_slice.as_chunks::<4>().0 {
            pixels.push(px);
        }
    }
    drop(raw);
    staging.unmap();
    Ok(pixels)
}
