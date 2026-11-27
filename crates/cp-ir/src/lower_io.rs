//! SPIR-V `GlobalInvocationId` and SSBO binding declarations for `cp-ir`.

use cp_spirv::{Id, ModuleBuilder, Op};

const SC_INPUT: u32 = 1;
const SC_STORAGE_BUFFER: u32 = 12;
const DEC_BLOCK: u32 = 2;
const DEC_ARRAY_STRIDE: u32 = 6;
const DEC_BUILTIN: u32 = 11;
const DEC_BINDING: u32 = 33;
const DEC_DESCRIPTOR_SET: u32 = 34;
const DEC_OFFSET: u32 = 35;
const BUILTIN_GLOBAL_INVOCATION_ID: u32 = 28;

pub(crate) struct BindingIds {
    pub(crate) v3u32_ty: Id,
    pub(crate) global_id_var: Id,
    pub(crate) ptr_ssbo_u32: Id,
    pub(crate) ssbo_var: Id,
    pub(crate) const_zero: Id,
}

pub(crate) fn declare_io(module: &mut ModuleBuilder, u32_ty: Id, const_zero: Id) -> BindingIds {
    let v3u32_ty = module.fresh_id();
    let ptr_in_v3 = module.fresh_id();
    let global_id_var = module.fresh_id();
    let arr_ty = module.fresh_id();
    let struct_ty = module.fresh_id();
    let ptr_ssbo_struct = module.fresh_id();
    let ptr_ssbo_u32 = module.fresh_id();
    let ssbo_var = module.fresh_id();

    module.emit_annotation(
        Op::Decorate,
        &[global_id_var.0, DEC_BUILTIN, BUILTIN_GLOBAL_INVOCATION_ID],
    );
    module.emit_annotation(Op::Decorate, &[arr_ty.0, DEC_ARRAY_STRIDE, 4]);
    module.emit_annotation(Op::Decorate, &[struct_ty.0, DEC_BLOCK]);
    module.emit_annotation(Op::MemberDecorate, &[struct_ty.0, 0, DEC_OFFSET, 0]);
    module.emit_annotation(Op::Decorate, &[ssbo_var.0, DEC_DESCRIPTOR_SET, 0]);
    module.emit_annotation(Op::Decorate, &[ssbo_var.0, DEC_BINDING, 0]);

    module.emit_type(Op::TypeVector, &[v3u32_ty.0, u32_ty.0, 3]);
    module.emit_type(Op::TypePointer, &[ptr_in_v3.0, SC_INPUT, v3u32_ty.0]);
    module.emit_type(Op::Variable, &[ptr_in_v3.0, global_id_var.0, SC_INPUT]);
    module.emit_type(Op::TypeRuntimeArray, &[arr_ty.0, u32_ty.0]);
    module.emit_type(Op::TypeStruct, &[struct_ty.0, arr_ty.0]);
    module.emit_type(
        Op::TypePointer,
        &[ptr_ssbo_struct.0, SC_STORAGE_BUFFER, struct_ty.0],
    );
    module.emit_type(
        Op::TypePointer,
        &[ptr_ssbo_u32.0, SC_STORAGE_BUFFER, u32_ty.0],
    );
    module.emit_type(
        Op::Variable,
        &[ptr_ssbo_struct.0, ssbo_var.0, SC_STORAGE_BUFFER],
    );

    BindingIds {
        v3u32_ty,
        global_id_var,
        ptr_ssbo_u32,
        ssbo_var,
        const_zero,
    }
}
