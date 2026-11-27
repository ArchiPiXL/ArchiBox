# Credits & Attributions

`clean-port` is a clean-room, native Linux-first Rust rewrite targeting Vulkan 1.3+ and direct RDNA 2 (GFX10) → SPIR-V 1.6 compilation under strict `garde-fou` and `unsafe_code = "forbid"` guardrails.

Its design builds directly on the research, format documentation, profiling, and open-source engineering of the Xbox Series compatibility community:

## Upstream Research & Reference Projects

| Project / Author | Key Contributions & Insights Referenced |
| :--- | :--- |
| **Marvisak** (`Marvisak/VIctory`) | Foundational Xbox Series HLE architecture, `DXBC`/`XDAT`/`XBCH`/`FSSM`/`SGD5`/`PS\0\x09` container layouts, GFX10 ISA decoding & CFG traversal, and inline BVH ray-intersection methodology. |
| **avatarmanz** (`avatarmanz/VIctory-7900XTX`) | "Porting, not emulating" renderer patch architecture (patches 1–7), thin command lists, and CPU/GPU unified-memory bottleneck profiling. |
| **Belobug** (`Belobug/VIctory-Belobug-AMD`) | Submission-prelude texture uploads, 16 GB VRAM budget capping, and AMD RDNA4 compatibility findings. |
| **DexNom** (`DexNom/VIctory` / RayTime) | High-coverage GFX10 decoding & CFG analysis, Intel `clzero` trap-caching design, and ray-tracing BVH traversal validation. |
| **LooperSalty & contributors** (`LooperSalty/AnyXboxX`, `codec-d/cool_fox`) | NVIDIA Wave32 lowering research (`VICTORY_WAVE32_NVIDIA`), stutter root-cause profiling (heap-scan and readback overhead breakdown). |
| **brcly & contributors** (`brcly/TuxBox`) | Linux-first Xbox Series execution insights, Paired-Wave64-on-Wave32 validation (`paired_wave64`), and irreducible-CFG block-dispatcher strategies. |
| **Valve / Mesa ACO** | AMD GFX10 (RDNA 2) hardware ISA encoding tables (`aco_opcodes.py`). |
| **Khronos Group** | SPIR-V 1.6 specification, Vulkan 1.3 specification, and `spirv-val`. |
| **wgpu-rs / naga contributors** | Safe Rust Vulkan backend and validated SPIR-V ingestion (`unsafe_code = "forbid"`). |
| **ArchiPiXL** (`garde-fou`) | Automated complexity, modularity, clone-detection, and safety guardrails. |

## `ArchiBox` (`clean-port`) Contributor Log

Append an entry here when landing a milestone or crate:

| Date | Contributor | Contribution |
| :--- | :--- | :--- |
| 2026-11-27 | **ArchiPiXL** | Phases 0–5: 15-crate zero-`unsafe` workspace (`cp-core` through `cp-gpu`), 100% console shader corpus decode + CFG (26,698 programs / 44.4M insts in 522 ms on a popular console title), direct GFX10 → IR → SPIR-V 1.6 compiler, Paired-Wave64-on-Wave32, live RTX 4090M GPU execution (compute, Morton detiler, 64-box ray-AABB, cached `GpuEngine`). |
| 2026-11-27 | **ArchiPiXL** | Phase 6 (`CP-001` & `CP-003`): Expanded `cp-ir` lifter (`SMEM`/`MUBUF`/`MIMG`/`VOPC`/`SOPC`/`EXEC` + typed bitcast coercion), `task compile` corpus benchmark (**26,688 / 26,698** = 99.96% SPIR-V 1.6 in 893.6 ms, 107/107 `spirv-val` valid), and `VS`/`PS` SPIR-V graphics render pass verified live on RTX 4090M. |
| 2026-11-27 | **ArchiPiXL** | `CP-002`: Pure dominator irreducibility detector (`cp_ir::cfg::is_irreducible`) and single-loop `OpSwitch` block-dispatcher SPIR-V 1.6 lowering (`structured_dispatch.rs`), validated via `spirv-val`. |
| 2026-11-27 | **ArchiPiXL** | `CP-003`: Completed `SPV_EXT_mesh_shader` (`MeshEXT`) SPIR-V 1.6 emitter (`cp_spirv::mesh`) with `OpExtension` & `OpSetMeshOutputsEXT`, validated via `spirv-val --target-env vulkan1.3`. |
| 2026-11-27 | **ArchiPiXL** | `CP-004`, `CP-005`, `CP-006`: Pure 12-bit rANS codec & 64 KiB `64KB_S`/`64KB_D` GPU macro-tile detiler, 64-lane Möller-Trumbore + Box4 GPU BVH kernel (live RTX 4090M), and zero-`unsafe` 5-DLL `HostBridge` (`task bridge`). |
| 2026-11-27 | **ArchiPiXL** | **100.00% Shader Corpus Milestone**: Added GFX10 `0xEB..=0xEF` (`SRC_SHARED_BASE`..`SRC_POPS_EXITING_WAVE_ID`) special scalar operands — **26,698 / 26,698 (100.00%)** console shaders compile to SPIR-V 1.6 in **963.9 ms** (`0` failures, `107/107` `spirv-val` valid). |
| 2026-11-27 | **ArchiPiXL** | **Phase 7**: Added 100% safe Linux Vulkan Wayland/X11 window swapchain (`cp_vk_sys::window` via `winit` + `wgpu` surface) and `task window` launcher. |
| 2026-11-27 | **ArchiPiXL** | **Phase 8**: Zero-panic `PE64` (`PE32+` AMD64) section/import parser (`cp-pe`), GFX10 `EXP` → validated `VS`/`PS` SPIR-V 1.6 lowering (`cp-ir`), and RGB gradient triangle + live FPS counter in `task window`. |
| 2026-11-27 | **ArchiPiXL** | **Phase 9**: `inspect-pe` CLI (`task pe`) with HLE DLL import matching and end-to-end raw GFX10 `EXP` pixel shader compiled & rendered live on RTX 4090M (`task window:gfx10`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 10**: Validated `task pe` against a real 120 MB console PE64 executable (68 DLLs / 587 symbols) and wired `PE64 → PatchRegistry → HostBridge → GpuEngine` (`cp_gpu::boot`) verified live on RTX 4090M. |
| 2026-11-27 | **ArchiPiXL** | **Phase 11**: Implemented pure zero-`unsafe` HLE dispatchers (`cp-hle::imports`) for all 17 real console imports across `xmem.dll` (12), `d3d12_xs.dll` (3), and `xg_xs.dll` (2), plus HLE symbol listing in `task pe`. |
| 2026-11-27 | **ArchiPiXL** | **Phase 12**: Added `ImportRoute` 68-DLL audit (`cp-hle::resolver`), 100.00% multi-stage corpus SPIR-V 1.6 compilation (`VS=2,626`, `PS=12,101`, `CS=11,971` in 1.13 s), and zero-`unsafe` PE64 `.reloc` (`DIR64`) virtual mapper (`cp-pe::mapper`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 13**: Achieved **100% PE64 DLL routing coverage (`68/68` DLLs, `0` missing)** by adding `XboxBvh`, `ConsoleAudio`, `GdkHttp`, `Upscaler`, and `PlatformExt` HLE modules in `cp-hle`. |
| 2026-11-27 | **ArchiPiXL** | **Phase 14**: Added `FirstThunk` `iat_rva` parsing and zero-`unsafe` `MappedPe64::patch_iat` in `cp-pe` to bind resolved 64-bit HLE thunk addresses in virtual memory. |
| 2026-11-27 | **ArchiPiXL** | **Phase 15**: Added O(1) deterministic `ThunkTable` (`cp-hle::thunks`), `HostBridge::invoke_thunk`, and end-to-end `PE64 → MappedPe64 → IAT Thunks → HostBridge → Vulkan` boot loop (`cp-gpu::boot`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 16**: Added `task map` (`clean-port map-pe`) — mapped a real 120 MB console PE64 (**176 MiB** virtual, **598,282** `DIR64` relocs, **587/587** IAT slots, **109** HLE thunks) in **39.78 ms** with zero `unsafe`. |
| 2026-11-27 | **ArchiPiXL** | **Phases 17A–17E**: Added extended RDNA 2 ISA ops (`FRoundEven`/`PackHalf2x16`/`SadU8`/`PermLane16`) + `v255` pair guard (`cp-ir`), fingerprinted `BadCache` (`cp-cache`), `VramSnapshot` & `FrameTimeStats` (`cp-mem`), pure `GameInput` HLE (`cp-hle`), shadow `any-hit` (`cp-bvh`) + `OpAtomicCompareExchange` (`cp-spirv`), and deterministic offline `FrameCapture` GPU replay (`cp-gpu`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 18**: Wired live `GameInput` (`InputMapper`) + `FrameTimeStats` `p99` HUD into the 100% safe Wayland/Vulkan `winit` swapchain window (`cp-vk-sys`). |
| 2026-11-27 | **ArchiPiXL** | **Phases 19A–19E**: Integrated `VIctory-7900XTX` breakthroughs — 64-sharded bounded `ShardedJournal` (`cp-mem`), `ExecuteIndirect` in-place barrier planner (`cp-hle`/`cp-gpu`), submission-prelude `UploadPrelude` (`cp-gpu`), 4K `UpscalerPreset` matrix (`cp-config`), and `AmbientRtBand` RT indirect-light settle band (`cp-config`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 20**: Added zero-dependency pure-Rust PNG encoder (`cp-gpu::png`), periodic headless `ScreenshotRecorder` + JSONL manifest (`cp-gpu::screenshot`), `VK_INIT_LOCK` Vulkan init serialization (`cp-vk-sys`), and AI-inspectable headless GPU visual regression test (`visual_regression_spec`). |
| 2026-11-27 | **ArchiPiXL** | **Phase 21**: Added `task snapshot` (`clean-port snapshot`) headless GPU PNG & AI shader-anomaly CLI (`231 ms` on RTX 4090M without X11/Wayland). |
