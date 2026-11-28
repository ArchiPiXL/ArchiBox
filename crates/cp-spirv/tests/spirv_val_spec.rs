//! TDD specification tests for `cp-spirv`, validated via `/usr/bin/spirv-val`.

use cp_spirv::{Capability, ExecutionModel, ModuleBuilder, Op, validate_vulkan13};

#[test]
fn emits_valid_minimal_compute_shader() -> Result<(), String> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let void_ty = m.fresh_id();
    let fn_ty = m.fresh_id();
    let main_fn = m.fresh_id();
    let entry_lbl = m.fresh_id();

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.entry_point(ExecutionModel::GlCompute, main_fn, "main", &[]);
    m.local_size(main_fn, [32, 1, 1]);

    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[entry_lbl.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);

    let words = m.finish();
    assert_eq!(words.first().copied(), Some(0x0723_0203));
    validate_vulkan13(&words)
}

#[test]
fn emits_valid_f32_arithmetic_compute_shader() -> Result<(), String> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let void_ty = m.fresh_id();
    let fn_ty = m.fresh_id();
    let f32_ty = m.fresh_id();
    let c_one = m.fresh_id();
    let c_two = m.fresh_id();
    let sum = m.fresh_id();
    let prod = m.fresh_id();
    let main_fn = m.fresh_id();
    let entry_lbl = m.fresh_id();

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::Constant, &[f32_ty.0, c_one.0, 1.0_f32.to_bits()]);
    m.emit_type(Op::Constant, &[f32_ty.0, c_two.0, 2.0_f32.to_bits()]);

    m.entry_point(ExecutionModel::GlCompute, main_fn, "main", &[]);
    m.local_size(main_fn, [32, 1, 1]);

    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[entry_lbl.0]);
    m.emit_code(Op::FAdd, &[f32_ty.0, sum.0, c_one.0, c_two.0]);
    m.emit_code(Op::FMul, &[f32_ty.0, prod.0, sum.0, c_two.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);

    validate_vulkan13(&m.finish())
}

#[test]
fn emits_valid_mesh_ext_triangle_shader() -> Result<(), String> {
    let words = cp_spirv::mesh::emit_triangle_mesh_shader();
    assert_eq!(words.first().copied(), Some(0x0723_0203));
    assert!(words.contains(&(-1.0_f32).to_bits()));
    validate_vulkan13(&words)
}

#[test]
fn emits_valid_rgb_gradient_vs_and_ps_shaders() -> Result<(), String> {
    let vs = cp_spirv::gradient::emit_gradient_triangle_vs();
    let neg_06 = (-0.6_f32).to_bits();
    assert_eq!(vs.iter().filter(|&&w| w == neg_06).count(), 3);
    validate_vulkan13(&vs)?;
    validate_vulkan13(&cp_spirv::gradient::emit_passthrough_color_ps())
}

#[test]
fn emits_valid_fullscreen_graphics_shaders_and_rejects_malformed_spirv() -> Result<(), String> {
    let vs = cp_spirv::graphics::emit_fullscreen_triangle_vs();
    assert!(vs.contains(&(-1.0_f32).to_bits()));
    validate_vulkan13(&vs)?;

    let ps = cp_spirv::graphics::emit_solid_color_ps([0.25, 0.5, 0.75, 1.0]);
    assert!(ps.contains(&0.25_f32.to_bits()));
    validate_vulkan13(&ps)?;

    assert!(validate_vulkan13(&[0xDEAD_BEEF, 0, 0, 0, 0]).is_err());
    Ok(())
}

#[test]
fn emits_valid_atomic_compare_exchange_compute_shader() -> Result<(), String> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let void_ty = m.fresh_id();
    let fn_ty = m.fresh_id();
    let u32_ty = m.fresh_id();
    let wg_ptr_ty = m.fresh_id();
    let wg_var = m.fresh_id();
    let scope_wg = m.fresh_id();
    let sem_none = m.fresh_id();
    let c_zero = m.fresh_id();
    let c_one = m.fresh_id();
    let prev = m.fresh_id();
    let main_fn = m.fresh_id();
    let entry_lbl = m.fresh_id();

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
    m.emit_type(Op::TypePointer, &[wg_ptr_ty.0, 4, u32_ty.0]);
    m.emit_type(Op::Variable, &[wg_ptr_ty.0, wg_var.0, 4]);
    m.emit_type(Op::Constant, &[u32_ty.0, scope_wg.0, 2]);
    m.emit_type(Op::Constant, &[u32_ty.0, sem_none.0, 0]);
    m.emit_type(Op::Constant, &[u32_ty.0, c_zero.0, 0]);
    m.emit_type(Op::Constant, &[u32_ty.0, c_one.0, 1]);

    m.entry_point(ExecutionModel::GlCompute, main_fn, "main", &[wg_var]);
    m.local_size(main_fn, [32, 1, 1]);

    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[entry_lbl.0]);
    m.emit_code(
        Op::AtomicCompareExchange,
        &[
            u32_ty.0,
            prev.0,
            wg_var.0,
            scope_wg.0,
            sem_none.0,
            sem_none.0,
            c_one.0,
            c_zero.0,
        ],
    );
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);

    validate_vulkan13(&m.finish())
}
