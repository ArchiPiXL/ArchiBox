//! Live GPU execution TDD spec: compiles Wave64 IR -> Paired Wave32 SPIR-V
//! and executes it on the host Vulkan 1.3 GPU (RTX 4090 Laptop).

use cp_ir::{IrOp, IrProgram, ValueId, emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::ComputeDevice;

#[test]
fn executes_paired_wave64_compute_shader_bit_exact_on_gpu() -> Result<(), String> {
    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    assert_ne!(dev.info().name, "");
    assert!(dev.info().subgroup_size >= 16);

    // Console Wave64 shader: out[i] = in[i] * 2.0 + 1.0 for i in 0..64
    let wave64 = IrProgram {
        local_size: [64, 1, 1],
        ops: vec![
            IrOp::LaneId,                           // 0
            IrOp::LoadU32(ValueId(0)),              // 1
            IrOp::BitcastF32(ValueId(1)),           // 2
            IrOp::ConstF32(2.0_f32.to_bits()),      // 3
            IrOp::FMul(ValueId(2), ValueId(3)),     // 4
            IrOp::ConstF32(1.0_f32.to_bits()),      // 5
            IrOp::FAdd(ValueId(4), ValueId(5)),     // 6
            IrOp::BitcastU32(ValueId(6)),           // 7
            IrOp::StoreU32(ValueId(0), ValueId(7)), // 8
            IrOp::Return,                           // 9
        ],
    };

    // Lower Wave64 -> Paired Wave32 (local_size = [32, 1, 1]) for NVIDIA Ada
    let paired = pair_wave64_for_wave32(&wave64);
    let spirv = emit_spirv(&paired);

    let input: Vec<u32> = (0u8..64).map(|i| f32::from(i).to_bits()).collect();
    let output = dev
        .dispatch_u32(&spirv, &input, 1)
        .map_err(|e| e.to_string())?;

    assert_eq!(output.len(), 64);
    for (idx, &raw) in output.iter().enumerate() {
        let got = f32::from_bits(raw);
        let lane = u8::try_from(idx).map_err(|e| e.to_string())?;
        let expected = f32::from(lane) * 2.0 + 1.0;
        assert_eq!(
            got.to_bits(),
            expected.to_bits(),
            "lane {idx}: expected {expected}, got {got}"
        );
    }
    Ok(())
}
