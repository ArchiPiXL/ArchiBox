//! Pure SPIR-V 1.6 RGB gradient triangle (`Vertex` + interpolated `Fragment`).

use crate::graphics::{const_f32, const_vec4};
use crate::{Capability, ExecutionModel, Id, ModuleBuilder, Op, emit_origin_upper_left};

const SC_INPUT: u32 = 1;
const SC_OUTPUT: u32 = 3;
const SC_PRIVATE: u32 = 6;
const DEC_BUILTIN: u32 = 11;
const DEC_LOCATION: u32 = 30;
const BUILTIN_POSITION: u32 = 0;
const BUILTIN_VERTEX_INDEX: u32 = 42;

struct GradVsIds {
    void_ty: Id,
    fn_ty: Id,
    i32_ty: Id,
    v4_ty: Id,
    ptr_priv_v4: Id,
    vid_var: Id,
    pos_var: Id,
    col_var: Id,
    pos_tbl: Id,
    col_tbl: Id,
    main_fn: Id,
}

/// Emits a SPIR-V 1.6 vertex shader for a centered RGB gradient triangle.
#[must_use]
pub fn emit_gradient_triangle_vs() -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let (void_ty, fn_ty, f32_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (i32_ty, u32_ty, v4_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (c3, arr_ty, ptr_in_i32) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (ptr_out_v4, ptr_priv_arr, ptr_priv_v4) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (vid_var, pos_var, col_var, main_fn) =
        (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeInt, &[i32_ty.0, 32, 1]);
    m.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::Constant, &[u32_ty.0, c3.0, 3]);
    m.emit_type(Op::TypeArray, &[arr_ty.0, v4_ty.0, c3.0]);
    m.emit_type(Op::TypePointer, &[ptr_in_i32.0, SC_INPUT, i32_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, SC_OUTPUT, v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_arr.0, SC_PRIVATE, arr_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_v4.0, SC_PRIVATE, v4_ty.0]);

    let (pos_tbl, col_tbl) = emit_grad_tables(&mut m, (f32_ty, v4_ty, arr_ty, ptr_priv_arr));
    m.emit_type(Op::Variable, &[ptr_in_i32.0, vid_var.0, SC_INPUT]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, pos_var.0, SC_OUTPUT]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, col_var.0, SC_OUTPUT]);

    emit_grad_vs_body(
        &mut m,
        &GradVsIds {
            void_ty,
            fn_ty,
            i32_ty,
            v4_ty,
            ptr_priv_v4,
            vid_var,
            pos_var,
            col_var,
            pos_tbl,
            col_tbl,
            main_fn,
        },
    );
    m.finish()
}

fn emit_grad_tables(m: &mut ModuleBuilder, tys: (Id, Id, Id, Id)) -> (Id, Id) {
    let (f32_ty, v4_ty, arr_ty, ptr_priv_arr) = tys;
    let pos_c = emit_vec4_arr(
        m,
        (f32_ty, v4_ty, arr_ty),
        [
            [-0.6, -0.6, 0.0, 1.0],
            [0.6, -0.6, 0.0, 1.0],
            [0.0, 0.65, 0.0, 1.0],
        ],
    );
    let col_c = emit_vec4_arr(
        m,
        (f32_ty, v4_ty, arr_ty),
        [
            [1.0, 0.15, 0.2, 1.0],
            [0.15, 0.95, 0.35, 1.0],
            [0.2, 0.45, 1.0, 1.0],
        ],
    );
    let (pos_tbl, col_tbl) = (m.fresh_id(), m.fresh_id());
    m.emit_type(Op::Variable, &[ptr_priv_arr.0, pos_tbl.0, SC_PRIVATE, pos_c.0]);
    m.emit_type(Op::Variable, &[ptr_priv_arr.0, col_tbl.0, SC_PRIVATE, col_c.0]);
    (pos_tbl, col_tbl)
}

fn emit_vec4_arr(m: &mut ModuleBuilder, tys: (Id, Id, Id), rows: [[f32; 4]; 3]) -> Id {
    let (f32_ty, v4_ty, arr_ty) = tys;
    let vecs: Vec<Id> = rows
        .into_iter()
        .map(|r| {
            let comps = [
                const_f32(m, f32_ty, r[0]),
                const_f32(m, f32_ty, r[1]),
                const_f32(m, f32_ty, r[2]),
                const_f32(m, f32_ty, r[3]),
            ];
            const_vec4(m, v4_ty, comps)
        })
        .collect();
    let arr = m.fresh_id();
    m.emit_type(
        Op::ConstantComposite,
        &[arr_ty.0, arr.0, vecs[0].0, vecs[1].0, vecs[2].0],
    );
    arr
}

fn emit_grad_vs_body(m: &mut ModuleBuilder, ids: &GradVsIds) {
    m.emit_annotation(Op::Decorate, &[ids.vid_var.0, DEC_BUILTIN, BUILTIN_VERTEX_INDEX]);
    m.emit_annotation(Op::Decorate, &[ids.pos_var.0, DEC_BUILTIN, BUILTIN_POSITION]);
    m.emit_annotation(Op::Decorate, &[ids.col_var.0, DEC_LOCATION, 0]);
    m.entry_point(
        ExecutionModel::Vertex,
        ids.main_fn,
        "main",
        &[ids.vid_var, ids.pos_var, ids.col_var, ids.pos_tbl, ids.col_tbl],
    );
    let (lbl, vid, p_ptr, p_val) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (c_ptr, c_val) = (m.fresh_id(), m.fresh_id());
    m.emit_code(Op::Function, &[ids.void_ty.0, ids.main_fn.0, 0, ids.fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::Load, &[ids.i32_ty.0, vid.0, ids.vid_var.0]);
    m.emit_code(Op::AccessChain, &[ids.ptr_priv_v4.0, p_ptr.0, ids.pos_tbl.0, vid.0]);
    m.emit_code(Op::Load, &[ids.v4_ty.0, p_val.0, p_ptr.0]);
    m.emit_code(Op::Store, &[ids.pos_var.0, p_val.0]);
    m.emit_code(Op::AccessChain, &[ids.ptr_priv_v4.0, c_ptr.0, ids.col_tbl.0, vid.0]);
    m.emit_code(Op::Load, &[ids.v4_ty.0, c_val.0, c_ptr.0]);
    m.emit_code(Op::Store, &[ids.col_var.0, c_val.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);
}

/// Emits a SPIR-V 1.6 fragment shader forwarding `Location 0` input color to `Location 0` output.
#[must_use]
pub fn emit_passthrough_color_ps() -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::Shader);
    m.memory_model_glsl450();

    let (void_ty, fn_ty, f32_ty, v4_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (ptr_in_v4, ptr_out_v4) = (m.fresh_id(), m.fresh_id());
    let (in_var, out_var, main_fn) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (lbl, color) = (m.fresh_id(), m.fresh_id());

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::TypePointer, &[ptr_in_v4.0, SC_INPUT, v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, SC_OUTPUT, v4_ty.0]);
    m.emit_type(Op::Variable, &[ptr_in_v4.0, in_var.0, SC_INPUT]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, out_var.0, SC_OUTPUT]);

    m.emit_annotation(Op::Decorate, &[in_var.0, DEC_LOCATION, 0]);
    m.emit_annotation(Op::Decorate, &[out_var.0, DEC_LOCATION, 0]);
    m.entry_point(ExecutionModel::Fragment, main_fn, "main", &[in_var, out_var]);
    emit_origin_upper_left(&mut m, main_fn);

    m.emit_code(Op::Function, &[void_ty.0, main_fn.0, 0, fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::Load, &[v4_ty.0, color.0, in_var.0]);
    m.emit_code(Op::Store, &[out_var.0, color.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);
    m.finish()
}
