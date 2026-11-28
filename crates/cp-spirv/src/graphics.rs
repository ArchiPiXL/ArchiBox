//! Pure SPIR-V 1.6 Graphics (`Vertex` + `Fragment`) and Mesh (`MeshEXT`) helpers.

use crate::{
    BuiltIn, Capability, Decoration, ExecutionModel, Id, ModuleBuilder, Op, StorageClass,
    emit_origin_upper_left,
};

struct VsIds {
    void_ty: Id,
    fn_ty: Id,
    i32_ty: Id,
    v4_ty: Id,
    ptr_priv_v4: Id,
    vid_var: Id,
    pos_var: Id,
    table_var: Id,
    main_fn: Id,
}

/// Emits a SPIR-V 1.6 vertex shader generating a fullscreen triangle from `VertexIndex`.
#[must_use]
pub fn emit_fullscreen_triangle_vs() -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let (void_ty, fn_ty, f32_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (i32_ty, u32_ty, v4_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (c3, arr_ty, ptr_in_i32) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (ptr_out_v4, ptr_priv_arr, ptr_priv_v4) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (vid_var, pos_var, main_fn) = (m.fresh_id(), m.fresh_id(), m.fresh_id());

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeInt, &[i32_ty.0, 32, 1]);
    m.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::Constant, &[u32_ty.0, c3.0, 3]);
    m.emit_type(Op::TypeArray, &[arr_ty.0, v4_ty.0, c3.0]);
    m.emit_type(Op::TypePointer, &[ptr_in_i32.0, StorageClass::Input as u32, i32_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, StorageClass::Output as u32, v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_arr.0, StorageClass::Private as u32, arr_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_v4.0, StorageClass::Private as u32, v4_ty.0]);

    let table_const = emit_triangle_table(&mut m, f32_ty, v4_ty, arr_ty);
    let table_var = m.fresh_id();
    m.emit_type(Op::Variable, &[ptr_in_i32.0, vid_var.0, StorageClass::Input as u32]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, pos_var.0, StorageClass::Output as u32]);
    m.emit_type(
        Op::Variable,
        &[ptr_priv_arr.0, table_var.0, StorageClass::Private as u32, table_const.0],
    );
    emit_vs_body(
        &mut m,
        &VsIds {
            void_ty,
            fn_ty,
            i32_ty,
            v4_ty,
            ptr_priv_v4,
            vid_var,
            pos_var,
            table_var,
            main_fn,
        },
    );
    m.finish()
}

fn emit_vs_body(m: &mut ModuleBuilder, ids: &VsIds) {
    m.emit_annotation(
        Op::Decorate,
        &[ids.vid_var.0, Decoration::BuiltIn as u32, BuiltIn::VertexIndex as u32],
    );
    m.emit_annotation(
        Op::Decorate,
        &[ids.pos_var.0, Decoration::BuiltIn as u32, BuiltIn::Position as u32],
    );
    m.entry_point(
        ExecutionModel::Vertex,
        ids.main_fn,
        "main",
        &[ids.vid_var, ids.pos_var, ids.table_var],
    );
    let (lbl, vid, elem_ptr, clip_pos) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    m.emit_code(Op::Function, &[ids.void_ty.0, ids.main_fn.0, 0, ids.fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::Load, &[ids.i32_ty.0, vid.0, ids.vid_var.0]);
    m.emit_code(
        Op::AccessChain,
        &[ids.ptr_priv_v4.0, elem_ptr.0, ids.table_var.0, vid.0],
    );
    m.emit_code(Op::Load, &[ids.v4_ty.0, clip_pos.0, elem_ptr.0]);
    m.emit_code(Op::Store, &[ids.pos_var.0, clip_pos.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);
}

fn emit_triangle_table(m: &mut ModuleBuilder, f32_ty: Id, v4_ty: Id, arr_ty: Id) -> Id {
    let cm1 = const_f32(m, f32_ty, -1.0);
    let c0 = const_f32(m, f32_ty, 0.0);
    let c1 = const_f32(m, f32_ty, 1.0);
    let c3 = const_f32(m, f32_ty, 3.0);

    let v0 = const_vec4(m, v4_ty, [cm1, cm1, c0, c1]);
    let v1 = const_vec4(m, v4_ty, [c3, cm1, c0, c1]);
    let v2 = const_vec4(m, v4_ty, [cm1, c3, c0, c1]);
    let arr = m.fresh_id();
    m.emit_type(Op::ConstantComposite, &[arr_ty.0, arr.0, v0.0, v1.0, v2.0]);
    arr
}

/// Emits a SPIR-V 1.6 fragment shader outputting a constant RGBA color to `Location 0`.
#[must_use]
pub fn emit_solid_color_ps(rgba: [f32; 4]) -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let void_ty = m.fresh_id();
    let fn_ty = m.fresh_id();
    let f32_ty = m.fresh_id();
    let v4_ty = m.fresh_id();
    let ptr_out_v4 = m.fresh_id();
    let out_var = m.fresh_id();
    let main_fn = m.fresh_id();

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, StorageClass::Output as u32, v4_ty.0]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, out_var.0, StorageClass::Output as u32]);

    let red = const_f32(&mut m, f32_ty, rgba[0]);
    let green = const_f32(&mut m, f32_ty, rgba[1]);
    let blue = const_f32(&mut m, f32_ty, rgba[2]);
    let alpha = const_f32(&mut m, f32_ty, rgba[3]);
    let color = const_vec4(&mut m, v4_ty, [red, green, blue, alpha]);

    m.emit_annotation(Op::Decorate, &[out_var.0, Decoration::Location as u32, 0]);
    m.entry_point(ExecutionModel::Fragment, main_fn, "main", &[out_var]);
    emit_origin_upper_left(&mut m, main_fn);

    let lbl = m.fresh_id();
    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::Store, &[out_var.0, color.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);
    m.finish()
}

pub(crate) fn const_f32(m: &mut ModuleBuilder, f32_ty: Id, val: f32) -> Id {
    let id = m.fresh_id();
    m.emit_type(Op::Constant, &[f32_ty.0, id.0, val.to_bits()]);
    id
}

pub(crate) fn const_vec4(m: &mut ModuleBuilder, v4_ty: Id, comps: [Id; 4]) -> Id {
    let id = m.fresh_id();
    m.emit_type(
        Op::ConstantComposite,
        &[v4_ty.0, id.0, comps[0].0, comps[1].0, comps[2].0, comps[3].0],
    );
    id
}
