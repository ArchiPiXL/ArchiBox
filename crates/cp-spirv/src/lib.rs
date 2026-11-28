//! Pure, zero-dependency SPIR-V 1.6 binary module builder.
//!
//! Assembles spec-ordered SPIR-V word streams directly in memory for Vulkan 1.3+.

mod consts;
pub mod gradient;
pub mod graphics;
pub mod mesh;
mod op;
mod validate;
mod word;

pub use consts::{BuiltIn, Decoration, GlslStd450, StorageClass};
pub use op::{Capability, ExecutionModel, Op};
pub use validate::validate_vulkan13;

use word::{
    ADDRESSING_LOGICAL, EXEC_MODE_LOCAL_SIZE, EXEC_MODE_ORIGIN_UPPER_LEFT, MEMORY_MODEL_GLSL450,
    SPIRV_MAGIC, SPIRV_VERSION_1_6, encode_string, push_inst,
};

/// Strongly typed SPIR-V SSA identifier (`%id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u32);

/// Pure, section-ordered SPIR-V 1.6 module builder.
#[derive(Debug, Default)]
pub struct ModuleBuilder {
    next_id: u32,
    capabilities: Vec<u32>,
    extensions: Vec<u32>,
    ext_inst_imports: Vec<u32>,
    memory_model: Vec<u32>,
    entry_points: Vec<u32>,
    exec_modes: Vec<u32>,
    annotations: Vec<u32>,
    types_and_consts: Vec<u32>,
    functions: Vec<u32>,
}

impl ModuleBuilder {
    /// Creates an empty SPIR-V 1.6 module builder.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_id: 1,
            capabilities: Vec::new(),
            extensions: Vec::new(),
            ext_inst_imports: Vec::new(),
            memory_model: Vec::new(),
            entry_points: Vec::new(),
            exec_modes: Vec::new(),
            annotations: Vec::new(),
            types_and_consts: Vec::new(),
            functions: Vec::new(),
        }
    }

    /// Allocates a fresh unique SPIR-V SSA [`Id`].
    pub const fn fresh_id(&mut self) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        id
    }

    /// Emits `OpCapability`.
    pub fn capability(&mut self, cap: Capability) {
        push_inst(&mut self.capabilities, Op::Capability, &[cap as u32]);
    }

    /// Sets the `Logical` + `GLSL450` memory model.
    pub fn memory_model_glsl450(&mut self) {
        self.memory_model.clear();
        push_inst(
            &mut self.memory_model,
            Op::MemoryModel,
            &[ADDRESSING_LOGICAL, MEMORY_MODEL_GLSL450],
        );
    }

    /// Declares an `OpEntryPoint` with optional interface variable IDs.
    pub fn entry_point(&mut self, model: ExecutionModel, func: Id, name: &str, interface: &[Id]) {
        let name_words = encode_string(name);
        let mut operands = Vec::with_capacity(2 + name_words.len() + interface.len());
        operands.push(model as u32);
        operands.push(func.0);
        operands.extend_from_slice(&name_words);
        for &var in interface {
            operands.push(var.0);
        }
        push_inst(&mut self.entry_points, Op::EntryPoint, &operands);
    }

    /// Declares `OpExecutionMode LocalSize x y z`.
    pub fn local_size(&mut self, func: Id, dims: [u32; 3]) {
        push_inst(
            &mut self.exec_modes,
            Op::ExecutionMode,
            &[func.0, EXEC_MODE_LOCAL_SIZE, dims[0], dims[1], dims[2]],
        );
    }

    /// Declares a generic `OpExecutionMode` (e.g. `DepthReplacing`) on `func`.
    pub fn execution_mode(&mut self, func: Id, mode: u32) {
        push_inst(&mut self.exec_modes, Op::ExecutionMode, &[func.0, mode]);
    }

    /// Emits an annotation instruction (`OpDecorate` / `OpMemberDecorate`).
    pub fn emit_annotation(&mut self, op: Op, operands: &[u32]) {
        push_inst(&mut self.annotations, op, operands);
    }

    /// Emits a type/constant/global-variable section instruction.
    pub fn emit_type(&mut self, op: Op, operands: &[u32]) {
        push_inst(&mut self.types_and_consts, op, operands);
    }

    /// Emits a function-body instruction.
    pub fn emit_code(&mut self, op: Op, operands: &[u32]) {
        push_inst(&mut self.functions, op, operands);
    }

    /// Finalizes and returns the complete SPIR-V 1.6 word stream.
    #[must_use]
    pub fn finish(&self) -> Vec<u32> {
        let header = [SPIRV_MAGIC, SPIRV_VERSION_1_6, 0, self.next_id, 0];
        let sections: [&[u32]; 10] = [
            &header,
            &self.capabilities,
            &self.extensions,
            &self.ext_inst_imports,
            &self.memory_model,
            &self.entry_points,
            &self.exec_modes,
            &self.annotations,
            &self.types_and_consts,
            &self.functions,
        ];
        let mut out = Vec::new();
        for section in sections {
            out.extend_from_slice(section);
        }
        out
    }
}

/// Declares `OpExecutionMode OriginUpperLeft` for a fragment entry point.
pub fn emit_origin_upper_left(m: &mut ModuleBuilder, func: Id) {
    emit_exec_mode(m, func, &[EXEC_MODE_ORIGIN_UPPER_LEFT]);
}

/// Emits `OpExtInstImport` (e.g., `"GLSL.std.450"`) and returns its assigned [`Id`].
pub fn emit_ext_inst_import(m: &mut ModuleBuilder, name: &str) -> Id {
    let id = m.fresh_id();
    let name_words = encode_string(name);
    let mut ops = Vec::with_capacity(1 + name_words.len());
    ops.push(id.0);
    ops.extend_from_slice(&name_words);
    push_inst(&mut m.ext_inst_imports, Op::ExtInstImport, &ops);
    id
}

pub(crate) fn emit_extension(m: &mut ModuleBuilder, name: &str) {
    let words = encode_string(name);
    push_inst(&mut m.extensions, Op::Extension, &words);
}

pub(crate) fn emit_exec_mode(m: &mut ModuleBuilder, func: Id, mode_and_args: &[u32]) {
    let mut ops = Vec::with_capacity(1 + mode_and_args.len());
    ops.push(func.0);
    ops.extend_from_slice(mode_and_args);
    push_inst(&mut m.exec_modes, Op::ExecutionMode, &ops);
}
