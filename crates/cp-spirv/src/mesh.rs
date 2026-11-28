//! Pure SPIR-V 1.6 `SPV_EXT_mesh_shader` (`MeshEXT`) triangle shader emitter.

use crate::graphics::{const_f32, const_vec4};
use crate::{
    BuiltIn, Capability, Decoration, ExecutionModel, Id, ModuleBuilder, Op, StorageClass,
    emit_exec_mode, emit_extension,
};

const EXEC_MODE_OUTPUT_VERTICES: u32 = 26;
const EXEC_MODE_OUTPUT_PRIMITIVES_EXT: u32 = 5270;
const EXEC_MODE_OUTPUT_TRIANGLES_EXT: u32 = 5298;

struct MeshIds {
    void_ty: Id,
    fn_ty: Id,
    f32_ty: Id,
    v4_ty: Id,
    uvec3_ty: Id,
    ptr_out_v4: Id,
    ptr_out_uvec3: Id,
    c0: Id,
    c1: Id,
    c2: Id,
    c3: Id,
    verts_var: Id,
    prims_var: Id,
    main_fn: Id,
}

/// Emits a SPIR-V 1.6 `MeshEXT` shader producing a single fullscreen triangle.
#[must_use]
pub fn emit_triangle_mesh_shader() -> Vec<u32> {
    let mut m = ModuleBuilder::new();
    m.capability(Capability::MeshShadingExt);
    emit_extension(&mut m, "SPV_EXT_mesh_shader");
    m.memory_model_glsl450();

    let ids = emit_mesh_types(&mut m);
    m.entry_point(
        ExecutionModel::MeshExt,
        ids.main_fn,
        "main",
        &[ids.verts_var, ids.prims_var],
    );
    m.local_size(ids.main_fn, [1, 1, 1]);
    emit_exec_mode(&mut m, ids.main_fn, &[EXEC_MODE_OUTPUT_VERTICES, 3]);
    emit_exec_mode(&mut m, ids.main_fn, &[EXEC_MODE_OUTPUT_PRIMITIVES_EXT, 1]);
    emit_exec_mode(&mut m, ids.main_fn, &[EXEC_MODE_OUTPUT_TRIANGLES_EXT]);

    emit_mesh_body(&mut m, &ids);
    m.finish()
}

struct MeshBaseTypes {
    void_ty: Id,
    fn_ty: Id,
    f32_ty: Id,
    v4_ty: Id,
    uvec3_ty: Id,
    c0: Id,
    c1: Id,
    c2: Id,
    c3: Id,
}

fn emit_mesh_base_types(m: &mut ModuleBuilder) -> MeshBaseTypes {
    let (void_ty, fn_ty, f32_ty, u32_ty) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (v4_ty, uvec3_ty) = (m.fresh_id(), m.fresh_id());
    let (c0, c1, c2, c3) = (m.fresh_id(), m.fresh_id(), m.fresh_id(), m.fresh_id());

    m.emit_type(Op::TypeVoid, &[void_ty.0]);
    m.emit_type(Op::TypeFunction, &[fn_ty.0, void_ty.0]);
    m.emit_type(Op::TypeFloat, &[f32_ty.0, 32]);
    m.emit_type(Op::TypeInt, &[u32_ty.0, 32, 0]);
    m.emit_type(Op::TypeVector, &[v4_ty.0, f32_ty.0, 4]);
    m.emit_type(Op::TypeVector, &[uvec3_ty.0, u32_ty.0, 3]);
    m.emit_type(Op::Constant, &[u32_ty.0, c0.0, 0]);
    m.emit_type(Op::Constant, &[u32_ty.0, c1.0, 1]);
    m.emit_type(Op::Constant, &[u32_ty.0, c2.0, 2]);
    m.emit_type(Op::Constant, &[u32_ty.0, c3.0, 3]);

    MeshBaseTypes {
        void_ty,
        fn_ty,
        f32_ty,
        v4_ty,
        uvec3_ty,
        c0,
        c1,
        c2,
        c3,
    }
}

fn emit_mesh_types(m: &mut ModuleBuilder) -> MeshIds {
    let base = emit_mesh_base_types(m);
    let (per_vert, verts_arr, prims_arr) = (m.fresh_id(), m.fresh_id(), m.fresh_id());
    let (ptr_out_verts, ptr_out_prims) = (m.fresh_id(), m.fresh_id());
    let (ptr_out_v4, ptr_out_uvec3) = (m.fresh_id(), m.fresh_id());
    let (verts_var, prims_var, main_fn) = (m.fresh_id(), m.fresh_id(), m.fresh_id());

    let out_sc = StorageClass::Output as u32;
    m.emit_type(Op::TypeStruct, &[per_vert.0, base.v4_ty.0]);
    m.emit_annotation(Op::Decorate, &[per_vert.0, Decoration::Block as u32]);
    m.emit_annotation(
        Op::MemberDecorate,
        &[per_vert.0, 0, Decoration::BuiltIn as u32, BuiltIn::Position as u32],
    );
    m.emit_type(Op::TypeArray, &[verts_arr.0, per_vert.0, base.c3.0]);
    m.emit_type(Op::TypeArray, &[prims_arr.0, base.uvec3_ty.0, base.c1.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_verts.0, out_sc, verts_arr.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_prims.0, out_sc, prims_arr.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_v4.0, out_sc, base.v4_ty.0]);
    m.emit_type(Op::TypePointer, &[ptr_out_uvec3.0, out_sc, base.uvec3_ty.0]);

    m.emit_type(Op::Variable, &[ptr_out_verts.0, verts_var.0, out_sc]);
    m.emit_type(Op::Variable, &[ptr_out_prims.0, prims_var.0, out_sc]);
    m.emit_annotation(
        Op::Decorate,
        &[
            prims_var.0,
            Decoration::BuiltIn as u32,
            BuiltIn::PrimitiveTriangleIndicesExt as u32,
        ],
    );

    MeshIds {
        void_ty: base.void_ty,
        fn_ty: base.fn_ty,
        f32_ty: base.f32_ty,
        v4_ty: base.v4_ty,
        uvec3_ty: base.uvec3_ty,
        ptr_out_v4,
        ptr_out_uvec3,
        c0: base.c0,
        c1: base.c1,
        c2: base.c2,
        c3: base.c3,
        verts_var,
        prims_var,
        main_fn,
    }
}

fn emit_mesh_body(m: &mut ModuleBuilder, ids: &MeshIds) {
    let cm1 = const_f32(m, ids.f32_ty, -1.0);
    let f0 = const_f32(m, ids.f32_ty, 0.0);
    let f1 = const_f32(m, ids.f32_ty, 1.0);
    let f3 = const_f32(m, ids.f32_ty, 3.0);
    let verts = [
        (ids.c0, const_vec4(m, ids.v4_ty, [cm1, cm1, f0, f1])),
        (ids.c1, const_vec4(m, ids.v4_ty, [f3, cm1, f0, f1])),
        (ids.c2, const_vec4(m, ids.v4_ty, [cm1, f3, f0, f1])),
    ];
    let tri_idx = m.fresh_id();
    m.emit_type(
        Op::ConstantComposite,
        &[ids.uvec3_ty.0, tri_idx.0, ids.c0.0, ids.c1.0, ids.c2.0],
    );

    let lbl = m.fresh_id();
    m.emit_code(Op::Function, &[ids.void_ty.0, ids.main_fn.0, 0, ids.fn_ty.0]);
    m.emit_code(Op::Label, &[lbl.0]);
    m.emit_code(Op::SetMeshOutputsExt, &[ids.c3.0, ids.c1.0]);
    for (idx, pos) in verts {
        let ptr = m.fresh_id();
        m.emit_code(
            Op::AccessChain,
            &[ids.ptr_out_v4.0, ptr.0, ids.verts_var.0, idx.0, ids.c0.0],
        );
        m.emit_code(Op::Store, &[ptr.0, pos.0]);
    }
    let prim_ptr = m.fresh_id();
    m.emit_code(
        Op::AccessChain,
        &[ids.ptr_out_uvec3.0, prim_ptr.0, ids.prims_var.0, ids.c0.0],
    );
    m.emit_code(Op::Store, &[prim_ptr.0, tri_idx.0]);
    m.emit_code(Op::Return, &[]);
    m.emit_code(Op::FunctionEnd, &[]);
}
