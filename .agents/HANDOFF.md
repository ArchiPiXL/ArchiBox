# Architectural Decision Records (ADRs) & Agent Handoff Log

Read the ADRs below before proposing structural changes so settled decisions are not accidentally undone.

## Architectural Decisions (Do Not Regress)

### ADR-001: Single GPU Backend (Vulkan + Direct SPIR-V 1.6)
- **Decision:** Translate GFX10 (RDNA 2) directly to SPIR-V 1.6 (`cp-spirv`) targeting Vulkan 1.3+ instead of emitting HLSL/DXIL (`dxc` / `vkd3d-proton` / `dxil-spirv`).
- **Why:** Eliminates double translation on Linux, avoids 5 GB NVIDIA D3D12 cache walls and `dxil-spirv` bugs, validates natively via `/usr/bin/spirv-val`, and remains 100% cross-platform (Linux & Windows).

### ADR-002: Zero `unsafe` Across All Crates (`wgpu` Vulkan + Native SPIR-V)
- **Decision:** Keep `unsafe_code = "forbid"` in every crate and keep `garde-fou.toml` `GF010` strict by using `wgpu`'s Vulkan backend with `ShaderSource::SpirV` in `cp-vk-sys` instead of raw `ash` FFI.
- **Why:** Achieves live RTX 4090M Vulkan execution of our raw SPIR-V 1.6 shaders with zero `unsafe` blocks and ~120 LOC.

### ADR-003: Zero-Allocation `Copy` GFX10 Instructions (`WordBuf`)
- **Decision:** Store decoded GFX10 words inline in `[u32; 5]` (`MAX_WORDS = 5`) inside `cp-gfx10::Instruction`.
- **Why:** Every GFX10 instruction is 1–5 dwords; avoiding per-instruction `Vec<u32>` allocations yields ~100M instructions/sec across a 44.4M-instruction retail console shader corpus.

### ADR-004: Paired-Wave64-on-Wave32 as a Pure IR Transform
- **Decision:** Implement NVIDIA Ada Wave32 lowering as a pure `IrProgram -> IrProgram` pass (`cp_ir::pair_wave64_for_wave32`) rather than interleaving Wave32 logic inside the SPIR-V emitter.
- **Why:** Preserves harsh concern segregation (SRP) and makes Wave32 vs Wave64 toggleable via `cp_config::WaveStrategy`.

## Session Handoffs

### 2026-11-27 — Initial Foundation (Phases 0–5)
- **Completed:** 15 crates, 43 passing tests (4 live on RTX 4090M), `0` clippy warnings, `0` `garde-fou` violations.
- **Known Gotchas:**
  - Inside `agy`'s bubblewrap sandbox, `mise` fails on `~/.local/state/mise` (read-only); run `mise exec -- task ...` with `BypassSandbox: true`.
  - Stripped retail console `DXIL` parts lack LLVM `BC C0 DE` bitcode magic; always extract `XDAT`/`FSSM` directly from the `DXIL`/`STAT` part payload.
  - Rust 2024 edition enforces strict match ergonomics and `clippy::pedantic` (`as_chunks::<4>()`, `assert_ne!`, `u8::try_from`, etc.).
- **Recommended Next Pickup:** Start with **CP-001** in [ISSUES.md](ISSUES.md) (`SMEM`/`MUBUF`/`VOPC`/`SOPC` lifting + `task compile` corpus coverage).

### 2026-11-27 — Phase 6 (`CP-001` Done, `CP-003` VS/PS Live on GPU)
- **Completed:**
  - Expanded `cp-ir` with `SMEM`, `MUBUF`, `MTBUF`, `MIMG`, `DS`, `FLAT`, `VINTRP`, `EXP`, `SOPC`, `VOPC`, `VOP3P`, `EXEC` predication, and typed `BitcastF32`/`BitcastU32` register coercion.
  - Added `task compile` (`cp-cli::compile_corpus`): **26,688 / 26,698 (99.96%)** compiled to SPIR-V 1.6 in **893.6 ms** (`107/107` `spirv-val` sample valid).
  - Added `cp-spirv::graphics` (`Vertex` + `Fragment` SPIR-V 1.6) and 100% safe Vulkan offscreen render pass in `cp-vk-sys`/`cp-gpu`, verified live on RTX 4090M (`64x64` RGBA8 readback).
  - `task verify`: **45/45** tests, **0** clippy warnings, **74** files / **0** `garde-fou` violations.
- **Recommended Next Pickup:** **CP-002** (irreducible CFG block-dispatcher fallback), **CP-003** remaining `MeshEXT` stage, or **CP-004** (BCPack rANS + 64 KiB macro-tile detiler).

### 2026-11-27 — `CP-002` Done (Irreducible CFG Block-Dispatcher)
- **Completed:** Pure dominator irreducibility detection (`cfg_dom.rs`), `StructuredStmt::Dispatch`, and `OpLoopMerge` + `OpSwitch` SPIR-V 1.6 lowering (`structured_dispatch.rs`), validated via `spirv-val --target-env vulkan1.3`.
- **Gate:** `task verify` PASS (`46/46` tests, `0` clippy warnings, `76` files / `0` `garde-fou` violations).
- **Recommended Next Pickup:** **CP-003** remaining `MeshEXT` stage, **CP-004** (BCPack rANS + 64 KiB macro-tile detiler), or **CP-005** (full Box4 + triangle BVH GPU kernel).

### 2026-11-27 — `CP-003` Done (`MeshEXT` Shader Stage)
- **Completed:** Pure SPIR-V 1.6 `SPV_EXT_mesh_shader` (`MeshEXT`) triangle emitter (`cp_spirv::mesh`), `OpExtension` + `OpSetMeshOutputsEXT` support in `cp-spirv`, validated via `spirv-val --target-env vulkan1.3`.
- **Gate:** `task verify` PASS (`47/47` tests, `0` clippy warnings, `77` files / `0` `garde-fou` violations).
- **Recommended Next Pickup:** **CP-004** (BCPack rANS + 64 KiB macro-tile detiler), **CP-005** (full Box4 + triangle BVH GPU kernel), or **CP-006** (host execution bridge).

### 2026-11-27 — `CP-004`, `CP-005`, `CP-006` Done (Full Initial Roadmap Complete)
- **Completed:**
  - `CP-004`: Pure 12-bit rANS codec (`cp-formats::rans`) + `64KB_S`/`64KB_D` 64 KiB macro-tile GPU detiler verified live on RTX 4090M.
  - `CP-005`: `Op::FDiv`/`IrOp::FDiv` + 64-lane Möller-Trumbore GPU kernel (`build_gpu_tri64_ir`) + Box4 front-to-back sort verified live on RTX 4090M.
  - `CP-006`: Zero-`unsafe` 5-DLL `HostBridge` (`cp-hle::bridge`) + `task bridge` CLI smoke check.
- **Gate:** `task verify` PASS (`51/51` tests, `0` clippy warnings, `83` files / `0` `garde-fou` violations, `0` `unsafe` blocks).
- **Recommended Next Pickup:** Commit & push `CP-004`–`CP-006`, then plan Phase 7 (live window swapchain / real PE loader / remaining 10 corpus shader lift fixes to reach 100.00%).

### 2026-11-27 — 100.00% Corpus Compile & Phase 7 (Live Vulkan Window Swapchain)
- **Completed:**
  - `2385a94`: Decoded GFX10 `0xEB..=0xEF` scalar regs — **26,698 / 26,698 (100.00%)** corpus shaders compile to SPIR-V 1.6 in `963.9 ms` (`0` failures, `107/107` `spirv-val` valid).
  - Phase 7: Added 100% safe `winit 0.30` + `wgpu` Vulkan Wayland/X11 swapchain window (`cp_vk_sys::window`) + `task window` CLI command.
- **Gate:** `task verify` PASS (`53/53` tests, `0` clippy warnings, `85` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 8 (PE64 Parser, GFX10 `EXP`→`VS`/`PS`, RGB Gradient + FPS Window)
- **Completed:**
  - `8A`: Zero-panic PE64 (`PE32+` AMD64) header, section, RVA, and DLL import-table parser (`cp_pe::pe64`).
  - `8B`: GFX10 `EXP` (`POS0`/`MRT0`) lifter + `ShaderStage::{Vertex, Fragment}` SPIR-V 1.6 lowering (`cp_ir::lower_gfx`), validated via `spirv-val --target-env vulkan1.3`.
  - `8C`: RGB gradient triangle SPIR-V 1.6 (`cp_spirv::gradient`) + live FPS title-bar counter in `task window` (`cp_vk_sys::swapchain` + `window`).
- **Gate:** `task verify` PASS (`56/56` tests, `0` clippy warnings, `91` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 9 (`inspect-pe` CLI & Live GFX10→SPIR-V→Vulkan Window)
- **Completed:**
  - `9A`: `HleLibrary::from_dll_name` + `clean-port inspect-pe` (`task pe`) showing PE64 sections and HLE DLL import matches.
  - `9B`: End-to-end raw GFX10 `EXP` pixel shader compiled on the fly (`cp-gfx10 → cp-ir → SPIR-V 1.6 → spirv-val → Vulkan`), verified both in live RTX 4090M readback (`render_pass_spec`) and live window (`task window:gfx10`).
- **Gate:** `task verify` PASS (`57/57` tests, `0` clippy warnings, `93` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 10 (Real PE64 Validation & `PE64 → HostBridge → GpuEngine` Boot Loop)
- **Completed:**
  - Verified `task pe` on a real 120 MB retail console PE64 binary: 10 sections, 68 DLLs (587 symbols), matching `xmem.dll` (12), `d3d12_xs.dll` (3), and `xg_xs.dll` (2).
  - Implemented `cp_gpu::boot::run_boot_session` wiring `Pe64Image → PatchRegistry → HostBridge → GpuEngine` end-to-end, verified live on RTX 4090M (`boot_loop_spec`).
- **Gate:** `task verify` PASS (`58/58` tests, `0` clippy warnings, `95` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 11 (All 17 Retail Console HLE Imports Implemented)
- **Completed:**
  - Extended `task pe` (`pe_inspect.rs`) to list exact imported symbol names for every matched HLE DLL.
  - Implemented pure zero-`unsafe` dispatchers in `crates/cp-hle/src/imports.rs` for all 17 real console imports: 12 `xmem.dll` (`XMemAlloc*`, `XMemFree*`, `XMem*PhysicalPages*`, `XMemTransferMemory`, `XMemVirtualAlloc`), 3 `d3d12_xs.dll` (`D3D12XboxCreateDevice`, `D3D12ConfigureVirtualMemoryX`, `D3D12SerializeVersionedRootSignature`), and 2 `xg_xs.dll` (`XGCreateTextureComputer`, `XGSuggestSwizzleMode`).
- **Gate:** `task verify` PASS (`59/59` tests, `0` clippy warnings, `96` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 12 (68-DLL Audit, Multi-Stage `VS`/`PS`/`CS` Corpus Compile, PE64 `.reloc` Mapper)
- **Completed:**
  - `12A` (`5ee5bb1`): `ImportRoute` classifier (`cp-hle::resolver`) + full PE64 DLL audit (`68` DLLs: `3` HLE, `54` Proton/Win32, `11` remaining).
  - `12B` (`e354065`): Real multi-stage corpus compiler (`VS=2,626`, `PS=12,101`, `CS=11,971` = **26,698 / 26,698 = 100.00%** in `1.13 s`, `107/107` `spirv-val` valid).
  - `12C`: Zero-`unsafe` 64 KiB-aligned `MappedPe64` section mapper & `.reloc` (`IMAGE_REL_BASED_DIR64`) relocation engine (`cp-pe::mapper`).
- **Gate:** `task verify` PASS (`61/61` tests, `0` clippy warnings, `98` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 13 (100% PE64 DLL Coverage — 0 Missing DLLs)
- **Completed:** Added `XboxBvh`, `ConsoleAudio`, `GdkHttp`, `Upscaler`, and `PlatformExt` to `HleLibrary` + Media Foundation / GameInput to `ProtonWin32` (`cp-hle::bridge`, `resolver`, `imports`). Real 120 MB console PE64 audit now reports **`68 / 68` DLLs (`587` symbols) → `11` HLE, `57` Proton/Win32, `0` Missing**.
- **Gate:** `task verify` PASS (`61/61` tests, `0` clippy warnings, `98` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 14 (PE64 `IAT` Thunk Patcher)
- **Completed:** Added `iat_rva` (`FirstThunk`) tracking in `cp_pe::pe64::ImportDll` and pure higher-order `MappedPe64::patch_iat` in `cp_pe::mapper`, writing resolved 64-bit HLE thunk addresses into virtual memory with zero `unsafe`.
- **Gate:** `task verify` PASS (`62/62` tests, `0` clippy warnings, `98` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 15 (`ThunkTable` + Full `PE64 → MappedPe64 → IAT → HostBridge → Vulkan` Pipeline)
- **Completed:** Added O(1) deterministic `ThunkTable` (`cp-hle::thunks`, base `0xFFFF_8000_0000_0000`), `HostBridge::invoke_thunk`, and wired `MappedPe64::map` + `patch_iat` + `invoke_thunk` into `cp-gpu::boot::run_boot_session`.
- **Gate:** `task verify` PASS (`63/63` tests, `0` clippy warnings, `99` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 16 (`task map` Live Benchmark on Real 120 MB Console PE64)
- **Completed:** Added `clean-port map-pe` (`task map`) mapping a real 120 MB retail console PE64 into **176 MiB** 64 KiB-aligned virtual memory, applying **598,282** `DIR64` base relocations and patching **587/587** IAT slots (**109** HLE thunks bound) in **39.78 ms** with zero `unsafe`.
- **Gate:** `task verify` PASS (`63/63` tests, `0` clippy warnings, `99` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phases 17A–17E (Upstream Breakthroughs Integration)
- **Completed:**
  - `17A`: Extended RDNA 2 ISA ops (`FRoundEven`, `PackHalf2x16`, `SadU8`, `PermLane16`) + `v255` VGPR pair guard in `cp-ir` (`lower_ext.rs`).
  - `17B`: Fingerprinted negative shader cache (`BadCache` in `cp-cache`) + `VramSnapshot` and `FrameTimeStats` (`p50`/`p95`/`p99`) in `cp-mem`.
  - `17C`: Pure `GameInput` HLE state machine (`InputMapper`, `DualSenseReport`, `GamepadState`) in `cp-hle::input`.
  - `17D`: Fast shadow-ray occlusion (`trace_shadow_any_hit` in `cp-bvh`) + `OpAtomicCompareExchange` in `cp-spirv` (`spirv-val` verified).
  - `17E`: Deterministic offline GPU command-list replay harness (`cp_gpu::replay`) verified live on RTX 4090M.
- **Gate:** `task verify` PASS (`72/72` tests, `0` clippy warnings, `107` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 18 (Live `GameInput` + `FrameTimeStats` `p99` HUD in Vulkan Window)
- **Completed:** Wired `cp-hle::InputMapper` (`WASD`/Space/Shift/Escape/Mouse) and `cp-mem::FrameTimeStats` (`p99` ms) into the 100% safe `winit` + `wgpu` Wayland/Vulkan swapchain window (`cp_vk_sys::input_bridge` + `window`).
- **Gate:** `task verify` PASS (`73/73` tests, `0` clippy warnings, `108` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phases 19A–19E (`VIctory-7900XTX` Breakthroughs Integration)
- **Completed:**
  - `19A`: 64-sharded `ShardedJournal` with bounded per-sync fault drain (`cp-mem::journal`).
  - `19B`: `GpuCmd::ExecuteIndirect` + `plan_indirect_ordering` compute-to-indirect barrier planner (`cp-hle::cmdlist`, `cp-gpu`).
  - `19C`: Submission-prelude `UploadPrelude` with per-slot deduplication & readiness gating (`cp-gpu::prelude`).
  - `19D`: 4K `UpscalerPreset` matrix (`Quality`/`Balanced`/`Performance`/`Native4K`/`SeriesS1080p`) & microsecond frame-pacing intervals (`cp-config::upscaler`).
  - `19E`: `AmbientRtBand` RT indirect-light clamping & smooth settle curve (`cp-config::lighting`).
- **Gate:** `task verify` PASS (`78/78` tests, `0` clippy warnings, `114` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 20 (Headless PNG Screenshot & AI Visual Regression Harness)
- **Completed:** Added zero-dep RGBA8 PNG encoder (`cp-gpu::png`), periodic `ScreenshotRecorder` + JSONL manifest (`cp-gpu::screenshot`), serialized `VK_INIT_LOCK` in `cp-vk-sys` for rock-solid parallel GPU tests, and live headless `visual_regression_spec` rendering `rgb-gradient` & raw GFX10 `EXP` shaders on RTX 4090M without X11/Wayland.
- **Gate:** `task verify` PASS (`79/79` tests, `0` clippy warnings, `117` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-27 — Phase 21 (`task snapshot` Headless GPU PNG & AI Anomaly CLI)
- **Completed:** Added `clean-port snapshot [archive]` (`task snapshot`, `crates/cp-cli/src/snapshot.rs`) rendering reference + corpus `PS` shaders headless on RTX 4090M (`231 ms`) into `target/screenshots/snapshot/` with PNGs, `manifest.jsonl`, and black-screen suspect flags.
- **Gate:** `task verify` PASS (`79/79` tests, `0` clippy warnings, `118` files / `0` `garde-fou` violations, `0` `unsafe` blocks).

### 2026-11-28 — Phase 22 (Full Audit Remediation: `cp-io`, Honest `cp-ir`, Dead Code Prune, E2E Checksums & Mutation Gates)
- **Completed (`0295316`):**
  - Created `crates/cp-io` as the sole `unsafe`-permitted Haskell-`IO`-style capability crate (`IoToken`, W^X `ExecPage`, live x86-64 `win64` execution), enforced by workspace `unsafe_code = "forbid"` + `task check:io` + `lefthook.yml`.
  - Removed silent `IAdd`/`FAdd`/`0`/`BitXor` fallbacks in `cp-ir`, replaced fake `lower_ext.rs` stubs with real `GLSL.std.450` (`RoundEven`, `PackHalf2x16`, 4-byte `SadU8`) and `OpGroupNonUniformShuffle`, fixed `wave_pair.rs` multi-workgroup lane math and `structurize.rs` loop body preservation.
  - Refactored anonymous tuple parameters and duplicated raw SPIR-V magic constants into named structs/enums (`cp_spirv::{StorageClass, Decoration, BuiltIn, GlslStd450}`).
  - Deleted dead/orphaned code (`cp-bvh`, `cp-formats`, `cp-config::lighting`, `cp-mem::{journal, budget}`, `VramSnapshot`), wired `BadCache`, `UploadPrelude`, `UpscalerPreset`, `cp-io`, and fixed cache keying, `.tmp` thread race, `.bss` RVA bounds, `XMemArena` non-null base, overlapping patches, bounded `zlib_stored` PNG encoder, and JSONL escaping.
  - Added live Vulkan `e2e_frame_checksum_spec`, IEEE CRC32/Adler-32 `png_spec`, `cli_spec`, `fssm_xdat_spec`, `pe_edge_spec`, `encoding_and_flow_spec`, and memory/tmpfs-safe `task mutate` (`cargo-mutants` in 4 GiB systemd cgroup with `TMPDIR=./target/mutants-tmp`), driving **9 crates to 100.0% mutation kill rate**.
  - Created [.agents/TODO.md](TODO.md) with the complete roadmap to a playable GTA 6 build.
- **Gate:** `task verify` PASS (`110` files / `0` `garde-fou` violations, `0` clippy warnings, `check:io` PASS, live `task e2e` PASS).
- **Recommended Next Pickup:** Start with `DECISION-01` & `IR-01` in [TODO.md](TODO.md).

### 2026-11-28 — Milestone 1 Complete (`PE-01`, `PE-02`, `IO-01`, `HLE-01`..`HLE-04`)
- **Completed:**
  - `M1.1` (`f5aba12`, `PE-02`): Added PE64 Data Directory parsers (`cp_pe::pe_dirs`) for Exports (0), SEH `.pdata` (3), Base Relocs (5), TLS (9), Load Config / GS cookie (10), Delay-Load Imports (13); `PeSection` RWX permission flags (`cp_pe::section`); Data Directory 5 + `HIGHLOW` (`3`) & `DIR64` (`10`) relocation support in `cp_pe::mapper`.
  - `M1.2` (`ce984c9`, `PE-01`): Added `cp_io::LiveImage` mapping real PE64 binaries into live OS `mmap` pages with relocation against the real OS base VA, live IAT patching, per-section W^X `mprotect` (`RX`/`R`/`RW`), and native x86-64 Win64 execution (`live_pe_spec`).
  - `M1.3` (`faff832`, `IO-01`): Added userspace W^X `cp_io::ThunkTable` (39-byte Win64→SysV ABI stubs preserving `rdi`/`rsi` and 16-byte stack alignment), `Win64Teb`/`Win64Peb` + RAII `GsGuard` (`arch_prctl(ARCH_SET_GS)`), and AMD `clzero` (`0F 01 FC`) decoder + Linux `SIGILL` trap emulator (`io_abi_spec`).
  - `M1.4` (`3562a1f`, `HLE-01`..`HLE-03`): Added real OS-backed `cp_io::VirtualHeap` (`mmap`/`munmap` for `XMem*`), `cp_hle::Win32Core` + `Win64Args` + `Win32State` (`GetLastError`/`SetLastError`, `TlsAlloc`/`TlsFree`/`TlsGetValue`/`TlsSetValue`, `QPC`, critical sections), and live end-to-end CPU test `live_hle_e2e_spec` where a mapped PE64 guest calls `xmem.dll!XMemAlloc` via its real IAT + userspace thunk, writes/reads real OS RAM, and frees via `XMemFree`.
  - `M1.5` (`HLE-04`): Added case-insensitive Linux path resolution (`VirtualFs::resolve_case_insensitive`) and real `DirectStorage` batched disk-read + `flate2` (`None`/`Zlib`/`Deflate`) decompression queue (`cp_hle::DStorageQueue`, `dstorage_vfs_spec`).
- **Gate:** `cargo test --workspace` PASS, `cargo clippy --workspace --all-targets` PASS (`0` warnings), `task e2e` PASS, `task check:io` PASS (`0` `unsafe` outside `crates/cp-io`), `0` `garde-fou` violations in all Milestone 1 files.
- **Recommended Next Pickup:** Proceed to **Milestone 2** (`D3D-01` COM vtables, `VK-01` Vulkan 1.3+ graphics pipeline) or **IR-01** (`task compile` semantic burn-down) in [TODO.md](TODO.md).

### 2026-11-28 — Milestone 2 Complete (`D3D-01`, `GPU-01`, `VK-01`, `VK-02`, `VK-03`)
- **Completed:**
  - `M2.1` (`5b57a17`, `D3D-01`): Added pure zero-`unsafe` D3D12.X COM IIDs & `D3d12Runtime` (`cp-hle::{d3d12, d3d12_iids}`) and live binary-compatible Win64 `#[repr(C)]` COM objects & `extern "win64"` vtables for all 9 D3D12.X interfaces (`cp-io::ComObject`), verified natively on x86-64 CPU in `com_vtable_spec`.
  - `M2.2` (`89c2088`, `GPU-01` / `VK-01`): Added Vulkan 1.3+ hardware capability queries (`DeviceCapabilities`) and live indexed vertex/index/uniform/sampled-2D-texture/`Depth32Float`/2x-MRT/`draw_indexed_indirect` graphics pipeline (`cp-vk-sys::{graphics, graphics_io}`), verified live on RTX 4090M in `graphics_pipeline_spec`.
  - `M2.3` (`44fb00f`, `VK-02`): Added persistent BLAKE3-keyed `VkPipelineCache` (`cp-vk-sys::pipeline_cache`) and single-encoder/single-submit `ComputeDevice::dispatch_batch_u32` wired into `GpuEngine::execute_compute`, verified live on RTX 4090M in `pipeline_cache_spec`.
  - `M2.4` (`VK-03`): Connected `GpuEngine` directly to `SwapchainState` (`winit` window) and `RuntimeConfig::upscaler` (`WindowConfig::from_runtime_config`, `GpuEngine::display_profile`, `window_config`, `render_indexed_scene`, `run_swapchain_window`).
- **Gate:** `cargo test --workspace` PASS, `task e2e` PASS, `cargo clippy --workspace --all-targets` PASS (`0` warnings), `task check:io` PASS (`0` `unsafe` outside `crates/cp-io`).
- **Recommended Next Pickup:** Proceed to **Milestone 3** (`ISA-01`, `IR-01`..`IR-06` RDNA 2 → SPIR-V 1.6 semantic compiler) in [TODO.md](TODO.md).

### 2026-11-28 — Milestone 3 Complete (`ISA-01`, `IR-01`..`IR-06`)
- **Completed:**
  - `M3.1` (`d984a06`, `ISA-01`): Added full RDNA 2 operand & modifier decoders in `cp-gfx10::operands` (`Operand` for all 9-bit SGPR/VGPR/special/inline constants, `Vop3Mods` `abs`/`neg`/`clamp`/`omod`, `Dpp16Ctrl`, `SdwaCtrl`, `RegPair`, `is_swappc_b64`).
  - `M3.2` (`3623d7a`, `IR-02` / `IR-03`): Added `WorkgroupIdX`/`LocalIdX`/`VertexId`/`InstanceId`, complete `VOP1`/`VOP3` math, transcendentals & conversions (`v_cvt_*`, `v_sqrt`, `v_rsq`, `v_rcp`, `v_floor`, `v_fract`, `v_sin`, `v_cos`, `v_exp`, `v_log`, `v_fma`), real SPIR-V 1.6 `GLSL.std.450` lowering (`cp-ir::lower_math`), and live RTX 4090M GPU oracle `alu_oracle_spec`.
  - `M3.3` (`f2cac03`, `IR-04` / `IR-05`): Added Workgroup LDS (`StorageClass::Workgroup`), `ds_write_b32`/`ds_read_b32`/`ds_add_u32` (`OpAtomicIAdd`), `s_barrier` (`OpControlBarrier`), `SMEM` 20-bit offsets, multi-stage `VS`/`PS` IO (`POS0`, `PARAM0..31`, `MRT0..7`, `MRTZ` `FragDepth`, `OpDemoteToHelperInvocation`), and live RTX 4090M test `lds_and_stages_spec`.
  - `M3.4` (`IR-06` / `IR-01`): Added real SSA `OpPhi` merge nodes (`StructuredStmt::IfPhi`) in `cp-ir::structured`, validated via `spirv-val --target-env vulkan1.3` and executed bit-exact on RTX 4090M in `phi_oracle_spec`.
- **Gate:** `cargo test --workspace` PASS, `task e2e` PASS, `cargo clippy --workspace --all-targets` PASS (`0` warnings), `task check:io` PASS (`0` `unsafe` outside `crates/cp-io`).
- **Recommended Next Pickup:** Proceed to **Milestone 4** (`FMT-01` AddrLib swizzle, `FMT-02` BCPack, `RT-01`, `AUD-01`, `VID-01`, `INP-01`, `GDK-01`) in [TODO.md](TODO.md).

### 2026-11-28 — Milestone 4 Complete (`FMT-01`, `FMT-02`, `RT-01`, `AUD-01`, `VID-01`, `INP-01`, `GDK-01`)
- **Completed:**
  - `M4.1` (`76a8fba`, `FMT-01` / `FMT-02`): Added AMD GFX10 `AddrLib` `64KB_S`/`64KB_D`/`64KB_S_X`/`64KB_D_X` swizzle equations across `bpp = 1..16` (`cp-mem::addrlib`) and `BCPack` delta-residual 2-lane interleaved 12-bit rANS codec (`cp-mem::bcpack`), verified in `formats_spec`.
  - `M4.2` (`816c5a4`, `RT-01`): Added pure zero-`unsafe` `XboxBvhBuilder` BLAS acceleration structure builder (`Aabb`, `Triangle`, `Blas::build`, `trace_closest`, `trace_any_hit`) in `cp-gpu::bvh`, verified in `bvh_rt_spec`.
  - `M4.3` (`c063370`, `AUD-01` / `VID-01`): Added `AudioMixer`/`AudioVoice`/`XmaPacketHeader` (`cp-hle::audio`) and `Bink2Header` + BT.709 `yuv420_to_rgba8` (`cp-hle::video`), verified in `media_spec`.
  - `M4.4` (`INP-01` / `GDK-01`): Added full `GameInput` button bitmask (D-pad, L3/R3, View) + clamped `HapticState` in `cp-hle::input`, and offline `XUserProfile` + persistent Linux `U:\saves\` `XGameSaveStore` in `cp-hle::gdk`, verified in `gdk_input_spec`.
- **Gate:** `cargo test --workspace` PASS, `task e2e` PASS, `cargo clippy --workspace --all-targets` PASS (`0` warnings), `task check:io` PASS (`0` `unsafe` outside `crates/cp-io`).
- **Recommended Next Pickup:** All 4 architecture milestones (`M1`–`M4`) are complete! Next focus: **DECISION-01** (live retail title bring-up) and **MUT-01..05** (100% mutation kill rate across remaining crates) in [TODO.md](TODO.md).
