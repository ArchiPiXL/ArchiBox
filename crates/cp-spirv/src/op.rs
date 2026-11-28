//! Pure SPIR-V 1.6 opcodes and operand enumerations.

/// SPIR-V capability operand values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Capability {
    /// Shader capability (required for Vulkan compute/graphics).
    Shader = 1,
    /// Subgroup basic operations.
    GroupNonUniform = 61,
    /// Subgroup ballot operations.
    GroupNonUniformBallot = 64,
    /// Subgroup arbitrary lane shuffle operations.
    GroupNonUniformShuffle = 65,
    /// `SPV_EXT_mesh_shader` capability (`MeshShadingEXT`).
    MeshShadingExt = 5283,
    /// `DemoteToHelperInvocation` capability (SPIR-V 1.6 / Vulkan 1.3 core).
    DemoteToHelperInvocation = 5379,
}

/// SPIR-V execution model for `OpEntryPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ExecutionModel {
    /// Vertex shader (`Vertex`).
    Vertex = 0,
    /// Fragment / pixel shader (`Fragment`).
    Fragment = 4,
    /// Compute shader (`GLCompute`).
    GlCompute = 5,
    /// Mesh shader (`MeshEXT`).
    MeshExt = 5365,
}

/// SPIR-V instruction opcodes used by `clean-port`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Op {
    /// `OpExtension`
    Extension = 10,
    /// `OpExtInstImport`
    ExtInstImport = 11,
    /// `OpExtInst`
    ExtInst = 12,
    /// `OpMemoryModel`
    MemoryModel = 14,
    /// `OpEntryPoint`
    EntryPoint = 15,
    /// `OpExecutionMode`
    ExecutionMode = 16,
    /// `OpCapability`
    Capability = 17,
    /// `OpTypeVoid`
    TypeVoid = 19,
    /// `OpTypeBool`
    TypeBool = 20,
    /// `OpTypeInt`
    TypeInt = 21,
    /// `OpTypeFloat`
    TypeFloat = 22,
    /// `OpTypeVector`
    TypeVector = 23,
    /// `OpTypeArray`
    TypeArray = 28,
    /// `OpTypeRuntimeArray`
    TypeRuntimeArray = 29,
    /// `OpTypeStruct`
    TypeStruct = 30,
    /// `OpTypePointer`
    TypePointer = 32,
    /// `OpTypeFunction`
    TypeFunction = 33,
    /// `OpConstant`
    Constant = 43,
    /// `OpConstantComposite`
    ConstantComposite = 44,
    /// `OpFunction`
    Function = 54,
    /// `OpFunctionEnd`
    FunctionEnd = 56,
    /// `OpVariable`
    Variable = 59,
    /// `OpLoad`
    Load = 61,
    /// `OpStore`
    Store = 62,
    /// `OpAccessChain`
    AccessChain = 65,
    /// `OpDecorate`
    Decorate = 71,
    /// `OpMemberDecorate`
    MemberDecorate = 72,
    /// `OpCompositeConstruct`
    CompositeConstruct = 80,
    /// `OpCompositeExtract`
    CompositeExtract = 81,
    /// `OpConvertFToU`
    ConvertFToU = 109,
    /// `OpConvertFToS`
    ConvertFToS = 110,
    /// `OpConvertSToF`
    ConvertSToF = 111,
    /// `OpConvertUToF`
    ConvertUToF = 112,
    /// `OpBitcast`
    Bitcast = 124,
    /// `OpFNegate`
    FNegate = 127,
    /// `OpIAdd`
    IAdd = 128,
    /// `OpFAdd`
    FAdd = 129,
    /// `OpISub`
    ISub = 130,
    /// `OpFSub`
    FSub = 131,
    /// `OpIMul`
    IMul = 132,
    /// `OpFMul`
    FMul = 133,
    /// `OpFDiv`
    FDiv = 136,
    /// `OpSelect`
    Select = 169,
    /// `OpINotEqual`
    INotEqual = 171,
    /// `OpFOrdLessThan`
    FOrdLessThan = 184,
    /// `OpFOrdLessThanEqual`
    FOrdLessThanEqual = 188,
    /// `OpShiftRightLogical`
    ShiftRightLogical = 194,
    /// `OpShiftRightArithmetic`
    ShiftRightArithmetic = 195,
    /// `OpShiftLeftLogical`
    ShiftLeftLogical = 196,
    /// `OpBitwiseOr`
    BitwiseOr = 197,
    /// `OpBitwiseXor`
    BitwiseXor = 198,
    /// `OpBitwiseAnd`
    BitwiseAnd = 199,
    /// `OpNot`
    Not = 200,
    /// `OpControlBarrier` (`s_barrier`)
    ControlBarrier = 224,
    /// `OpAtomicCompareExchange` (`image_cmpswap` / lock-free CAS)
    AtomicCompareExchange = 230,
    /// `OpAtomicIAdd` (`ds_add_u32`)
    AtomicIAdd = 234,
    /// `OpPhi` (SSA block merge)
    Phi = 245,
    /// `OpGroupNonUniformShuffle`
    GroupNonUniformShuffle = 345,
    /// `OpLoopMerge`
    LoopMerge = 246,
    /// `OpSelectionMerge`
    SelectionMerge = 247,
    /// `OpLabel`
    Label = 248,
    /// `OpBranch`
    Branch = 249,
    /// `OpBranchConditional`
    BranchConditional = 250,
    /// `OpSwitch`
    Switch = 251,
    /// `OpReturn`
    Return = 253,
    /// `OpSetMeshOutputsEXT` (`SPV_EXT_mesh_shader`)
    SetMeshOutputsExt = 5295,
    /// `OpDemoteToHelperInvocation` (pixel discard/kill)
    DemoteToHelperInvocation = 5380,
}
