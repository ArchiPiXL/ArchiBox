//! Pure SSA intermediate representation, GFX10 lifter, and SPIR-V emitter.

pub mod cfg;
mod cfg_dom;
mod lift;
mod lift_cmp;
mod lift_mem;
mod lift_scalar;
mod lift_vector;
mod lower_ext;
mod lower_gfx;
mod lower_io;
mod lower_math;
mod lower_spirv;
mod operand;
pub mod structured;
mod structured_dispatch;
pub mod structurize;
mod wave_pair;

pub use lift::lift_gfx10;
pub use lower_gfx::{ShaderStage, emit_stage_spirv};
pub use lower_spirv::emit_spirv;
pub use wave_pair::pair_wave64_for_wave32;

use core::fmt;

/// SSA value handle within an [`IrProgram`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueId(pub u32);

/// Pure SSA operation in `cp-ir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrOp {
    /// 32-bit IEEE-754 float constant stored as raw bits.
    ConstF32(u32),
    /// 32-bit unsigned integer constant.
    ConstU32(u32),
    /// Current invocation lane index (`GlobalInvocationId.x`).
    LaneId,
    /// Compute workgroup X index (`WorkgroupId.x`).
    WorkgroupIdX,
    /// Compute local invocation X index (`LocalInvocationId.x`).
    LocalIdX,
    /// Vertex shader vertex index (`VertexIndex`).
    VertexId,
    /// Vertex shader instance index (`InstanceIndex`).
    InstanceId,
    /// Load `u32` from storage buffer binding 0 at element index `ValueId`.
    LoadU32(ValueId),
    /// Store `u32` value (`1`) into storage buffer binding 0 at index (`0`).
    StoreU32(ValueId, ValueId),
    /// Load `u32` from Workgroup LDS (`shared u32 lds[1024]`) at dword index `ValueId`.
    LdsLoad(ValueId),
    /// Store `u32` value (`1`) into Workgroup LDS at dword index (`0`).
    LdsStore(ValueId, ValueId),
    /// Atomic `u32` add (`OpAtomicIAdd`) in Workgroup LDS at dword index (`0`).
    LdsAtomicAdd(ValueId, ValueId),
    /// Workgroup execution + memory barrier (`s_barrier` -> `OpControlBarrier`).
    Barrier,
    /// Pixel shader helper-lane demotion (`OpDemoteToHelperInvocation`).
    Demote,
    /// Reinterpret `u32` bits as `f32`.
    BitcastF32(ValueId),
    /// Reinterpret `f32` bits as `u32`.
    BitcastU32(ValueId),
    /// `f32` addition.
    FAdd(ValueId, ValueId),
    /// `f32` subtraction.
    FSub(ValueId, ValueId),
    /// `f32` multiplication.
    FMul(ValueId, ValueId),
    /// `f32` division.
    FDiv(ValueId, ValueId),
    /// `f32` minimum (`a < b ? a : b`).
    FMin(ValueId, ValueId),
    /// `f32` maximum (`b < a ? a : b`).
    FMax(ValueId, ValueId),
    /// `f32` ordered less-than-or-equal (`bool` result).
    FLe(ValueId, ValueId),
    /// Conditional `f32` select (`cond ? when_true : when_false`).
    SelectF32(ValueId, ValueId, ValueId),
    /// `u32` addition.
    IAdd(ValueId, ValueId),
    /// `u32` subtraction.
    ISub(ValueId, ValueId),
    /// `u32` multiplication.
    IMul(ValueId, ValueId),
    /// Logical shift left.
    Shl(ValueId, ValueId),
    /// Logical shift right.
    ShrU(ValueId, ValueId),
    /// Arithmetic shift right.
    ShrS(ValueId, ValueId),
    /// Bitwise AND.
    BitAnd(ValueId, ValueId),
    /// Bitwise OR.
    BitOr(ValueId, ValueId),
    /// Bitwise XOR.
    BitXor(ValueId, ValueId),
    /// IEEE-754 round-to-nearest-even (`v_rndne_f32`).
    FRoundEven(ValueId),
    /// Pack two `f32` values into packed `f16x2` bits (`v_cvt_pkrtz_f16_f32`).
    PackHalf2x16(ValueId, ValueId),
    /// Sum of absolute byte differences + accumulator (`v_sad_u8`).
    SadU8(ValueId, ValueId, ValueId),
    /// Cross-lane 16-lane wave shuffle (`v_permlane16_b32`).
    PermLane16(ValueId, ValueId),
    /// `f32` negation (`OpFNegate`).
    FNeg(ValueId),
    /// `f32` absolute value (`GLSL.std.450 FAbs`).
    FAbs(ValueId),
    /// `f32` square root (`v_sqrt_f32`).
    FSqrt(ValueId),
    /// `f32` reciprocal square root (`v_rsq_f32`).
    FRsq(ValueId),
    /// `f32` reciprocal `1.0 / x` (`v_rcp_f32`).
    FRcp(ValueId),
    /// `f32` floor (`v_floor_f32`).
    FFloor(ValueId),
    /// `f32` fractional part (`v_fract_f32`).
    FFract(ValueId),
    /// `f32` sine (`v_sin_f32`).
    FSin(ValueId),
    /// `f32` cosine (`v_cos_f32`).
    FCos(ValueId),
    /// `f32` base-2 exponential (`v_exp_f32`).
    FExp2(ValueId),
    /// `f32` base-2 logarithm (`v_log_f32`).
    FLog2(ValueId),
    /// `f32` fused multiply-add `a * b + c` (`v_fma_f32`).
    Fma(ValueId, ValueId, ValueId),
    /// Convert `f32` to signed `i32` (`v_cvt_i32_f32`).
    CvtF32ToI32(ValueId),
    /// Convert signed `i32` to `f32` (`v_cvt_f32_i32`).
    CvtI32ToF32(ValueId),
    /// Convert `f32` to unsigned `u32` (`v_cvt_u32_f32`).
    CvtF32ToU32(ValueId),
    /// Convert unsigned `u32` to `f32` (`v_cvt_f32_u32`).
    CvtU32ToF32(ValueId),
    /// Graphics stage export (`EXP` target `0..=7` MRT, `12..=15` POS, 4 `f32` channels).
    Export {
        /// Hardware export target (`0` = `MRT0`, `12` = `POS0`).
        target: u8,
        /// Four `f32` channel SSA values `[x/r, y/g, z/b, w/a]`.
        vals: [ValueId; 4],
    },
    /// Function return (`s_endpgm`).
    Return,
}

/// Complete pure SSA program ready for SPIR-V emission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrProgram {
    /// Ordered SSA operations; index `i` defines `ValueId(i)`.
    pub ops: Vec<IrOp>,
    /// Compute workgroup dimensions `[x, y, z]`.
    pub local_size: [u32; 3],
}

/// Failure returned during GFX10 → IR lifting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrError {
    /// Byte offset of the offending GFX10 instruction.
    pub offset: usize,
    /// Human-readable reason.
    pub reason: &'static str,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IR lift error at {:#x}: {}", self.offset, self.reason)
    }
}

impl std::error::Error for IrError {}
