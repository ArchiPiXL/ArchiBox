//! Pure SPIR-V 1.6 RGB gradient triangle (`Vertex` + interpolated `Fragment`).

use crate::graphics::{const_f32, const_vec4};
use crate::{
    BuiltIn, Capability, Decoration, ExecutionModel, Id, ModuleBuilder, Op, StorageClass,
    emit_origin_upper_left,
};

struct GradArrayTypes {
    f32_ty: Id,
    v4_ty: Id,
    arr_ty: Id,
    ptr_priv_arr: Id,
}

struct GradTables {
    pos_tbl: Id,
    col_tbl: Id,
}

struct GradVsIds {
    void_ty: Id,
    fn_ty: Id,
    i32_ty: Id,
    v4_ty: Id,
    ptr_priv_v4: Id,
    vid_var: Id,
    pos_var: Id,
    col_var: Id,
    tables: GradTables,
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
    m.emit_type(Op::TypePointer, &[ptr_in_i32.0, StorageClass::Input as u32, i32_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, StorageClass::Output as u32, v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_arr.0, StorageClass::Private as u32, arr_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_priv_v4.0, StorageClass::Private as u32, v4_ty.0]);

    let arr_tys = GradArrayTypes {
        f32_ty,
        v4_ty,
        arr_ty,
        ptr_priv_arr,
    };
    let tables = emit_grad_tables(&mut m, &arr_tys);
    m.emit_type(Op::Variable, &[ptr_in_i32.0, vid_var.0, StorageClass::Input as u32]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, pos_var.0, StorageClass::Output as u32]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, col_var.0, StorageClass::Output as u32]);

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
            tables,
            main_fn,
        },
    );
    m.finish()
}

fn emit_grad_tables(m: &mut ModuleBuilder, tys: &GradArrayTypes) -> GradTables {
    let pos_c = emit_vec4_arr(
        m,
        tys,
        [
            [-0.6, -0.6, 0.0, 1.0],
            [0.6, -0.6, 0.0, 1.0],
            [0.0, 0.65, 0.0, 1.0],
        ],
    );
    let col_c = emit_vec4_arr(
        m,
        tys,
        [
            [1.0, 0.15, 0.2, 1.0],
            [0.15, 0.95, 0.35, 1.0],
            [0.2, 0.45, 1.0, 1.0],
        ],
    );
    let (pos_tbl, col_tbl) = (m.fresh_id(), m.fresh_id());
    let priv_sc = StorageClass::Private as u32;
    m.emit_type(Op::Variable, &[tys.ptr_priv_arr.0, pos_tbl.0, priv_sc, pos_c.0]);
    m.emit_type(Op::Variable, &[tys.ptr_priv_arr.0, col_tbl.0, priv_sc, col_c.0]);
    GradTables { pos_tbl, col_tbl }
}

fn emit_vec4_arr(m: &mut ModuleBuilder, tys: &GradArrayTypes, rows: [[f32; 4]; 3]) -> Id {
    let vecs: Vec<Id> = rows
        .into_iter()
        .map(|r| {
            let comps = [
                const_f32(m, tys.f32_ty, r[0]),
                const_f32(m, tys.f32_ty, r[1]),
                const_f32(m, tys.f32_ty, r[2]),
                const_f32(m, tys.f32_ty, r[3]),
            ];
            const_vec4(m, tys.v4_ty, comps)
        })
        .collect();
    let arr = m.fresh_id();
    m.emit_type(
        Op::ConstantComposite,
        &[tys.arr_ty.0, arr.0, vecs[0].0, vecs[1].0, vecs[2].0],
    );
    arr
}

fn emit_grad_vs_body(m: &mut ModuleBuilder, ids: &GradVsIds) {
    m.emit_annotation(
        Op::Decorate,
        &[ids.vid_var.0, Decoration::BuiltIn as u32, BuiltIn::VertexIndex as u32],
    );
    m.emit_annotation(
        Op::Decorate,
        &[ids.pos_var.0, Decoration::BuiltIn as u32, BuiltIn::Position as u32],
    );
    m.emit_annotation(Op::Decorate, &[ids.col_var.0, Decoration::Location as u32, 0]);
    m.entry_point(
        ExecutionModel::Vertex,
        ids.main_fn,
        "main",
        &[
            ids.vid_var,
            ids.pos_var,
            ids.col_var,
            ids.tables.pos_tbl,
            ids.tables.col_tbl,
        ],
    );
    let (lbl, vid, p_ptr, p_val) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (c_ptr, c_val) = (m.fresh_id(), m.fresh_id());
    m.emit_code(Op::Function, &[ids.void_ty.0, ids.main_fn.0, 0, ids.fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::Load, &[ids.i32_ty.0, vid.0, ids.vid_var.0]);
    m.emit_code(
        Op::AccessChain,
        &[ids.ptr_priv_v4.0, p_ptr.0, ids.tables.pos_tbl.0, vid.0],
    );
    m.emit_code(Op::Load, &[ids.v4_ty.0, p_val.0, p_ptr.0]);
    m.emit_code(Op::Store, &[ids.pos_var.0, p_val.0]);
    m.emit_code(
        Op::AccessChain,
        &[ids.ptr_priv_v4.0, c_ptr.0, ids.tables.col_tbl.0, vid.0],
    );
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
    m.emit_type(Op::TypePointer, &[ptr_in_v4.0, StorageClass::Input as u32, v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, StorageClass::Output as u32, v4_ty.0]);
    m.emit_type(Op::Variable, &[ptr_in_v4.0, in_var.0, StorageClass::Input as u32]);
    m.emit_type(Op::Variable, &[ptr_out_v4.0, out_var.0, StorageClass::Output as u32]);

    m.emit_annotation(Op::Decorate, &[in_var.0, Decoration::Location as u32, 0]);
    m.emit_annotation(Op::Decorate, &[out_var.0, Decoration::Location as u32, 0]);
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
