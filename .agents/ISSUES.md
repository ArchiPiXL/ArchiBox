# Issue & Task Tracker

Use status tags: `[OPEN]`, `[IN_PROGRESS:<agent>]`, `[BLOCKED]`, `[DONE]`.
Always claim an issue before editing its target crate(s).

## Active Backlog

### [DONE] CP-001 — Expand `cp-ir` Lifter to `SMEM`, `MUBUF`, `VOPC`, `SOPC`, and `EXEC` Masks
- **Priority:** P0 | **Crates:** `cp-ir`, `cp-spirv`, `cp-cli`
- **Result:** Implemented `lift_mem.rs` (`SMEM`, `MUBUF`, `MTBUF`, `MIMG`, `DS`, `FLAT`, `VINTRP`, `EXP`), `lift_cmp.rs` (`SOPC`, `VOPC`, `VOP3P`), `EXEC` mask tracking (`s_and_saveexec_*`), typed `BitcastF32`/`BitcastU32` register coercion, and `task compile`. Real corpus compiles **26,688 / 26,698 (99.96%)** in **893.6 ms** with **107/107** `spirv-val` sample valid.

### [DONE] CP-002 — Irreducible CFG Block-Dispatcher Fallback in `cp-ir::structurize`
- **Priority:** P1 | **Crates:** `cp-ir`, `cp-spirv`
- **Result:** Added pure dominator irreducibility detector (`cp_ir::cfg::is_irreducible` in `cfg_dom.rs`), `StructuredStmt::Dispatch`, and `OpLoopMerge` + `OpSwitch` SPIR-V 1.6 lowering (`structured_dispatch.rs`). Irreducible 2-entry loop TDD spec passes `spirv-val --target-env vulkan1.3`.

### [DONE] CP-003 — Graphics & Mesh Shader SPIR-V Stages (`VS`, `PS`, `MS`) + Render Pass in `cp-gpu`
- **Priority:** P1 | **Crates:** `cp-spirv`, `cp-ir`, `cp-gpu`, `cp-vk-sys`
- **Result:** `Vertex` + `Fragment` SPIR-V 1.6 (`cp_spirv::graphics`), `SPV_EXT_mesh_shader` `MeshEXT` (`cp_spirv::mesh`), and 100% safe Vulkan `Rgba8Unorm` render pass (`cp_vk_sys::render`, `GpuEngine::render_triangle`) all validated by `spirv-val` and verified live on RTX 4090M.

### [DONE] CP-004 — BCPack (rANS BC1–BC7) Decoder & 64 KiB Macro-Tile Detiler
- **Priority:** P2 | **Crates:** `cp-formats`
- **Result:** Implemented pure 12-bit rANS codec (`cp_formats::rans`) and `64KB_S`/`64KB_D` 64 KiB macro-tile CPU & GPU compute detilers (`cp_formats::macro_tile`), verified bit-exact on RTX 4090M (`bcpack_and_macrotile_spec`).

### [DONE] CP-005 — Full Triangle & Box4 Traversal in `cp-bvh` GPU Kernel
- **Priority:** P2 | **Crates:** `cp-bvh`, `cp-ir`, `cp-spirv`
- **Result:** Added `Op::FDiv`/`IrOp::FDiv`, 64-lane Möller-Trumbore GPU kernel (`build_gpu_tri64_ir`), and front-to-back `sort_box4_hits`, verified bit-exact against CPU oracle on RTX 4090M (`gpu_bvh_spec`).

### [DONE] CP-006 — Host Execution Bridge (Proton + Vulkan / Native Linux PE Loader)
- **Priority:** P2 | **Crates:** `cp-hle`, `cp-patches`, `cp-cli`
- **Result:** Implemented zero-`unsafe` `HostBridge` (`cp_hle::bridge`) routing `d3d12_xs`, `xmem`, `xg_xs`, `xgameruntime`, and `dstorage` + atomic `PatchRegistry` verification and `task bridge` CLI check (`bridge_spec`).

## Completed Milestones

- `[DONE]` **Phase 0:** Workspace foundation, `cp-core`, `cp-config`, `cp-pe`, console `SGD5` corpus scanner.
- `[DONE]` **Phase 1:** Zero-alloc `cp-gfx10` (100% corpus decode), `cp-spirv`, `cp-ir`, Paired-Wave64-on-Wave32, 100% safe `cp-vk-sys` live on RTX 4090M.
- `[DONE]` **Phase 2:** Extended `cp-ir`, `cp-cache`, `cp-formats` GPU detiler, `cp-mem`, `cp-patches`.
- `[DONE]` **Phase 3–5:** `cp-ir::cfg` (2.3M real blocks), `cp-ir::structurize`, `cp-bvh` + live GPU AABB64 kernel, `cp-hle`, `cp-gpu`, `PS\0\x09` parser.
