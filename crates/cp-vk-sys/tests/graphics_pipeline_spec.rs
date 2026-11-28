//! Live RTX 4090M Vulkan 1.3+ graphics pipeline test (`VK-01` / `GPU-01`):
//! Verifies indexed vertex buffers, uniform tint, sampled 2D texture, `Depth32Float` depth
//! occlusion, 2x MRT color targets, and bit-exact `draw_indexed_indirect` parity.

use cp_vk_sys::{ComputeDevice, GraphicsPassSpec, SampledTexture2D, SceneUniform, SceneVertex};

fn fullscreen_quad(z: f32) -> [SceneVertex; 4] {
    [
        SceneVertex {
            pos: [-1.0, -1.0, z],
            uv: [0.0, 1.0],
        },
        SceneVertex {
            pos: [1.0, -1.0, z],
            uv: [1.0, 1.0],
        },
        SceneVertex {
            pos: [1.0, 1.0, z],
            uv: [1.0, 0.0],
        },
        SceneVertex {
            pos: [-1.0, 1.0, z],
            uv: [0.0, 0.0],
        },
    ]
}

#[test]
fn renders_indexed_textured_depth_tested_mrt_scene_direct_and_indirect()
-> Result<(), Box<dyn std::error::Error>> {
    let dev = ComputeDevice::new()?;
    assert!(dev.info().capabilities.max_color_attachments >= 4);

    // Near quad (z = 0.2) drawn FIRST, far quad (z = 0.8) drawn SECOND.
    // With Depth32Float + CompareFunction::Less, the near quad must win at center!
    let mut verts = Vec::new();
    verts.extend_from_slice(&fullscreen_quad(0.2));
    verts.extend_from_slice(&fullscreen_quad(0.8));
    let indices: [u16; 12] = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];

    // Solid white 2x2 RGBA8 texture tinted by uniform (1.0, 0.5, 0.25, 1.0)
    let tex_bytes = [255u8; 2 * 2 * 4];
    let spec = GraphicsPassSpec {
        dims: [32, 32],
        vertices: &verts,
        indices: &indices,
        uniform: SceneUniform {
            tint: [1.0, 0.5, 0.25, 1.0],
        },
        texture: SampledTexture2D {
            dims: [2, 2],
            rgba8: &tex_bytes,
        },
        enable_blend: false,
        use_indirect: false,
    };

    let direct = dev.render_indexed_scene(&spec)?;
    assert_eq!(direct.color0.len(), 32 * 32);
    assert_eq!(direct.color1.len(), 32 * 32);

    // Center pixel in MRT0 should reflect sampled white * tint = (255, ~128, ~64, 255)
    let center = direct.color0[16 * 32 + 16];
    assert_eq!(center[0], 255);
    assert!((126..=129).contains(&center[1]), "g={}", center[1]);
    assert!((62..=65).contains(&center[2]), "b={}", center[2]);
    assert_eq!(center[3], 255);

    // Center pixel in MRT1 stores (u, v, depth, 1.0): depth must be ~0.2 (~51/255), NOT 0.8 (~204/255)!
    let gbuf = direct.color1[16 * 32 + 16];
    assert!(gbuf[2] < 70, "expected near depth (~51), got {}", gbuf[2]);

    // Indirect draw (`draw_indexed_indirect`) must produce bit-identical MRT0 & MRT1 frames!
    let mut indirect_spec = spec;
    indirect_spec.use_indirect = true;
    let indirect = dev.render_indexed_scene(&indirect_spec)?;
    assert_eq!(direct, indirect);
    Ok(())
}
