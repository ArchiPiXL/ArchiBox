//! SPIR-V `GlobalInvocationId` and SSBO binding declarations for `cp-ir`.

use cp_spirv::{BuiltIn, Decoration, Id, ModuleBuilder, Op, StorageClass};

pub(crate) struct BindingIds {
    pub(crate) v3u32_ty: Id,
    pub(crate) global_id_var: Id,
    pub(crate) workgroup_id_var: Id,
    pub(crate) local_id_var: Id,
    pub(crate) ptr_ssbo_u32: Id,
    pub(crate) ssbo_var: Id,
    pub(crate) ptr_wg_u32: Option<Id>,
    pub(crate) lds_var: Option<Id>,
    pub(crate) const_zero: Id,
}

pub(crate) fn declare_io(
    module: &mut ModuleBuilder,
    u32_ty: Id,
    const_zero: Id,
    needs_lds: bool,
) -> BindingIds {
    let v3u32_ty = module.fresh_id();
    let ptr_in_v3 = module.fresh_id();
    let global_id_var = module.fresh_id();
    let workgroup_id_var = module.fresh_id();
    let local_id_var = module.fresh_id();
    let arr_ty = module.fresh_id();
    let struct_ty = module.fresh_id();
    let ptr_ssbo_struct = module.fresh_id();
    let ptr_ssbo_u32 = module.fresh_id();
    let ssbo_var = module.fresh_id();

    let in_sc = StorageClass::Input as u32;
    let ssbo_sc = StorageClass::StorageBuffer as u32;

    for (var, bi) in [
        (global_id_var, BuiltIn::GlobalInvocationId),
        (workgroup_id_var, BuiltIn::WorkgroupId),
        (local_id_var, BuiltIn::LocalInvocationId),
    ] {
        module.emit_annotation(Op::Decorate, &[var.0, Decoration::BuiltIn as u32, bi as u32]);
    }
    module.emit_annotation(Op::Decorate, &[arr_ty.0, Decoration::ArrayStride as u32, 4]);
    module.emit_annotation(Op::Decorate, &[struct_ty.0, Decoration::Block as u32]);
    module.emit_annotation(
        Op::MemberDecorate,
        &[struct_ty.0, 0, Decoration::Offset as u32, 0],
    );
    module.emit_annotation(
        Op::Decorate,
        &[ssbo_var.0, Decoration::DescriptorSet as u32, 0],
    );
    module.emit_annotation(Op::Decorate, &[ssbo_var.0, Decoration::Binding as u32, 0]);

    module.emit_type(Op::TypeVector, &[v3u32_ty.0, u32_ty.0, 3]);
    module.emit_type(Op::TypePointer, &[ptr_in_v3.0, in_sc, v3u32_ty.0]);
    module.emit_type(Op::Variable, &[ptr_in_v3.0, global_id_var.0, in_sc]);
    module.emit_type(Op::Variable, &[ptr_in_v3.0, workgroup_id_var.0, in_sc]);
    module.emit_type(Op::Variable, &[ptr_in_v3.0, local_id_var.0, in_sc]);
    module.emit_type(Op::TypeRuntimeArray, &[arr_ty.0, u32_ty.0]);
    module.emit_type(Op::TypeStruct, &[struct_ty.0, arr_ty.0]);
    module.emit_type(Op::TypePointer, &[ptr_ssbo_struct.0, ssbo_sc, struct_ty.0]);
    module.emit_type(Op::TypePointer, &[ptr_ssbo_u32.0, ssbo_sc, u32_ty.0]);
    module.emit_type(Op::Variable, &[ptr_ssbo_struct.0, ssbo_var.0, ssbo_sc]);

    let (ptr_wg_u32, lds_var) = if needs_lds {
        let wg_sc = StorageClass::Workgroup as u32;
        let len_id = module.fresh_id();
        let lds_arr_ty = module.fresh_id();
        let ptr_wg_arr = module.fresh_id();
        let ptr_wg_elem = module.fresh_id();
        let lds_v = module.fresh_id();
        module.emit_type(Op::Constant, &[u32_ty.0, len_id.0, 1024]);
        module.emit_type(Op::TypeArray, &[lds_arr_ty.0, u32_ty.0, len_id.0]);
        module.emit_type(Op::TypePointer, &[ptr_wg_arr.0, wg_sc, lds_arr_ty.0]);
        module.emit_type(Op::TypePointer, &[ptr_wg_elem.0, wg_sc, u32_ty.0]);
        module.emit_type(Op::Variable, &[ptr_wg_arr.0, lds_v.0, wg_sc]);
        (Some(ptr_wg_elem), Some(lds_v))
    } else {
        (None, None)
    };

    BindingIds {
        v3u32_ty,
        global_id_var,
        workgroup_id_var,
        local_id_var,
        ptr_ssbo_u32,
        ssbo_var,
        ptr_wg_u32,
        lds_var,
        const_zero,
    }
}
