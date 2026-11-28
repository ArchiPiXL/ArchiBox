//! Vulkan 1.3+ indexed graphics pipeline with vertex/index/uniform buffers, sampled 2D texture,
//! `Depth32Float` depth testing, 2x MRT color targets, and `draw_indexed_indirect` (`VK-01`).

use crate::VkError;
use crate::graphics_io::{
    MrtTargets, SceneResources, create_mrt_targets, read_texture_rgba8, upload_scene_resources,
};
pub use crate::graphics_io::{
    GraphicsPassSpec, MrtFrame, SampledTexture2D, SceneUniform, SceneVertex,
};
use std::borrow::Cow;
use wgpu::{
    BindGroupDescriptor, BindGroupEntry, BindingResource, BlendState, BufferAddress, Color,
    ColorTargetState, ColorWrites, CommandEncoderDescriptor, CompareFunction, DepthBiasState,
    DepthStencilState, Device, FragmentState, FrontFace, IndexFormat, LoadOp, MultisampleState,
    Operations, PipelineCompilationOptions, PolygonMode, PrimitiveState, PrimitiveTopology, Queue,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource, StencilState, StoreOp,
    TextureFormat, TextureViewDescriptor, VertexAttribute, VertexBufferLayout, VertexFormat,
    VertexState, VertexStepMode,
};

const SCENE_WGSL: &str = r"
struct Uniforms { tint: vec4<f32> };
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VsIn { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32> };
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
struct FsOut { @location(0) color0: vec4<f32>, @location(1) color1: vec4<f32> };

@vertex fn vs_main(v: VsIn) -> VsOut {
    return VsOut(vec4<f32>(v.pos, 1.0), v.uv);
}

@fragment fn fs_main(i: VsOut) -> FsOut {
    let s = textureSample(tex, samp, i.uv);
    return FsOut(s * u.tint, vec4<f32>(i.uv.x, i.uv.y, i.pos.z, 1.0));
}
";

struct PassInputs<'a> {
    res: &'a SceneResources,
    targets: &'a MrtTargets,
    spec: &'a GraphicsPassSpec<'a>,
}

/// Executes an indexed, depth-tested, textured 2x-MRT Vulkan graphics pass on `device`/`queue`.
///
/// # Errors
/// Returns [`VkError`] if dimensions are zero or GPU readback fails.
pub fn render_indexed_scene(
    device: &Device,
    queue: &Queue,
    spec: &GraphicsPassSpec<'_>,
) -> Result<MrtFrame, VkError> {
    let [w, h] = spec.dims;
    if w == 0 || h == 0 || spec.indices.is_empty() {
        return Err(VkError::new(
            "graphics pass requires non-zero dims and indices",
        ));
    }
    let res = upload_scene_resources(device, queue, spec);
    let pipeline = build_scene_pipeline(device, spec.enable_blend);
    let bind_group = device.create_bind_group(&BindGroupDescriptor {
        label: Some("cp-scene-bg"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: res.uniform.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(&res.sampled_view),
            },
            BindGroupEntry {
                binding: 2,
                resource: BindingResource::Sampler(&res.sampler),
            },
        ],
    });
    let targets = create_mrt_targets(device, w, h);
    let mut enc = device.create_command_encoder(&CommandEncoderDescriptor::default());
    let inputs = PassInputs {
        res: &res,
        targets: &targets,
        spec,
    };
    encode_scene_pass(&mut enc, &pipeline, &bind_group, &inputs);
    queue.submit(Some(enc.finish()));
    Ok(MrtFrame {
        color0: read_texture_rgba8(device, queue, &targets.color0, [w, h])?,
        color1: read_texture_rgba8(device, queue, &targets.color1, [w, h])?,
    })
}

const VERTEX_ATTRS: [VertexAttribute; 2] = [
    VertexAttribute {
        format: VertexFormat::Float32x3,
        offset: 0,
        shader_location: 0,
    },
    VertexAttribute {
        format: VertexFormat::Float32x2,
        offset: 12,
        shader_location: 1,
    },
];

fn color_targets(enable_blend: bool) -> [Option<ColorTargetState>; 2] {
    [
        Some(ColorTargetState {
            format: TextureFormat::Rgba8Unorm,
            blend: enable_blend.then_some(BlendState::ALPHA_BLENDING),
            write_mask: ColorWrites::ALL,
        }),
        Some(ColorTargetState {
            format: TextureFormat::Rgba8Unorm,
            blend: None,
            write_mask: ColorWrites::ALL,
        }),
    ]
}

fn build_scene_pipeline(device: &Device, enable_blend: bool) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("cp-scene-wgsl"),
        source: ShaderSource::Wgsl(Cow::Borrowed(SCENE_WGSL)),
    });
    let targets = color_targets(enable_blend);
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("cp-scene-pso"),
        layout: None,
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[VertexBufferLayout {
                array_stride: 20 as BufferAddress,
                step_mode: VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRS,
            }],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
            front_face: FrontFace::Ccw,
            polygon_mode: PolygonMode::Fill,
            ..Default::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: CompareFunction::Less,
            stencil: StencilState::default(),
            bias: DepthBiasState::default(),
        }),
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview: None,
        cache: None,
    })
}

fn clear_attachment(view: &wgpu::TextureView) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::BLACK),
            store: StoreOp::Store,
        },
    }
}

fn encode_scene_pass(
    enc: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    inputs: &PassInputs<'_>,
) {
    let v0 = inputs.targets.color0.create_view(&TextureViewDescriptor::default());
    let v1 = inputs.targets.color1.create_view(&TextureViewDescriptor::default());
    let vd = inputs.targets.depth.create_view(&TextureViewDescriptor::default());
    let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
        label: Some("cp-mrt-pass"),
        color_attachments: &[Some(clear_attachment(&v0)), Some(clear_attachment(&v1))],
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view: &vd,
            depth_ops: Some(Operations {
                load: LoadOp::Clear(1.0),
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.set_vertex_buffer(0, inputs.res.vb.slice(..));
    pass.set_index_buffer(inputs.res.ib.slice(..), IndexFormat::Uint16);
    if inputs.spec.use_indirect {
        pass.draw_indexed_indirect(&inputs.res.indirect, 0);
    } else {
        let count = u32::try_from(inputs.spec.indices.len()).unwrap_or(0);
        pass.draw_indexed(0..count, 0, 0..1);
    }
}
