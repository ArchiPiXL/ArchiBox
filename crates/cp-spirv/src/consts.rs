//! Strongly typed SPIR-V 1.6 storage classes, decorations, built-ins, and `GLSL.std.450` opcodes.

/// SPIR-V storage class operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum StorageClass {
    /// Shader stage input (`Input`).
    Input = 1,
    /// Shader stage output (`Output`).
    Output = 3,
    /// Thread-private variable (`Private`).
    Private = 6,
    /// Function-local variable (`Function`).
    Function = 7,
    /// Storage buffer (`StorageBuffer`).
    StorageBuffer = 12,
}

/// SPIR-V decoration operands for `OpDecorate` and `OpMemberDecorate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Decoration {
    /// Structure is an interface block (`Block`).
    Block = 2,
    /// Byte stride between array elements (`ArrayStride`).
    ArrayStride = 6,
    /// Variable/member maps to a hardware built-in (`BuiltIn`).
    BuiltIn = 11,
    /// Shader interface location (`Location`).
    Location = 30,
    /// Descriptor binding index (`Binding`).
    Binding = 33,
    /// Descriptor set index (`DescriptorSet`).
    DescriptorSet = 34,
    /// Byte offset of a struct member (`Offset`).
    Offset = 35,
}

/// SPIR-V built-in identifiers for `Decoration::BuiltIn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BuiltIn {
    /// Clip-space vertex position (`Position`).
    Position = 0,
    /// Compute workgroup ID (`WorkgroupId`).
    WorkgroupId = 26,
    /// Compute local invocation ID (`LocalInvocationId`).
    LocalInvocationId = 27,
    /// Compute global invocation ID (`GlobalInvocationId`).
    GlobalInvocationId = 28,
    /// Vertex shader vertex index (`VertexIndex`).
    VertexIndex = 42,
    /// `SPV_EXT_mesh_shader` triangle indices (`PrimitiveTriangleIndicesEXT`).
    PrimitiveTriangleIndicesExt = 5296,
}

/// Standard `GLSL.std.450` extended instruction opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlslStd450 {
    /// IEEE round-to-nearest-even (`RoundEven`).
    RoundEven = 2,
    /// Fractional part `x - floor(x)` (`Fract`).
    Fract = 10,
    /// Square root (`Sqrt`).
    Sqrt = 31,
    /// Unsigned integer minimum (`UMin`).
    UMin = 38,
    /// Unsigned integer maximum (`UMax`).
    UMax = 41,
    /// IEEE 754 `vec2` -> `u32` packed half-float (`PackHalf2x16`).
    PackHalf2x16 = 58,
}
