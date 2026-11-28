# `.agents/TODO.md` — Master Roadmap to a Playable Xbox Series X|S Title (GTA 6)

> **Rule:** Never claim a milestone `[DONE]` via stubs, no-ops, or silent fallbacks. Every item requires real semantics, live execution verification (CPU or Vulkan GPU), `task verify` (`0` violations), and mutation-grade tests.

---

## Immediate Next Vertical Slice (Start Here)

- [ ] **DECISION-01:** Lock hosting model — **Wine/Proton native DLL overlay** (Wine handles 57/68 Win32 DLLs, TEB/SEH/threads/audio; ArchiBox handles Xbox-only DLLs + GFX10→SPIR-V + Vulkan) **vs.** standalone PE64/Win32 kernel inside `cp-io`.
- [x] **IR-01:** Run `task compile` on the real `SGD5` corpus now that silent fallbacks are banned; rank the top 20 failing GFX10 opcodes by frequency and burn them down with live Vulkan GPU execution oracle tests.
- [x] **GPU-01:** Replace the single-SSBO / single-triangle `cp-vk-sys` prototype with a real Vulkan 1.3+ graphics pipeline supporting indexed vertex buffers, constant buffers, depth/stencil, and a sampled 2D texture.

---

## Milestone 1: Boot & Execute Retail x86-64 PE64 Guest Code (`cp-io`, `cp-pe`, `cp-hle`)

- [x] **PE-01 (`cp-io` + `cp-pe`):** Map PE64 sections into real OS virtual memory (`mmap` + per-section W^X `Characteristics`: `RX` for `.text`, `R` for `.rdata`, `RW` for `.data`/`.bss`).
- [x] **PE-02 (`cp-pe`):** Parse & honor missing PE64 Data Directories:
  - [x] **TLS (`dir 9`)**: `.tls` template init, `_tls_index`, and `AddressOfCallBacks`.
  - [x] **SEH / `.pdata` (`dir 3`)**: x86-64 unwind tables & exception handling.
  - [x] **Base Relocations (`dir 5`)**: Read Data Directory 5 instead of hardcoded `".reloc"` section name; support `HIGHLOW` alongside `DIR64`.
  - [x] **Exports / Forwarded Exports (`dir 0`)**, **Delay-Load Imports (`dir 13`)**, **Load Config / GS Cookie (`dir 10`)**.
- [x] **IO-01 (`cp-io`):** Win64 `TEB`/`PEB` setup (`arch_prctl(ARCH_SET_GS)`), userspace `extern "win64"` ABI thunk trampolines (replacing kernel-space `0xFFFF_8000_...` VAs), and `SIGILL` trap emulation for AMD-only `clzero` on Intel hosts.
- [x] **HLE-01 (`cp-hle` + `cp-io`):** Wire real Win32 / Proton DLL resolution for the 57 Win32 DLLs (no more `NULL` IAT slots).
- [x] **HLE-02 (`cp-hle`):** Replace `(lib, symbol, arg: u64)` stub ABI with real Win64 multi-arg / struct-pointer / COM-vtable marshaling.
- [x] **HLE-03 (`cp-hle` + `cp-io`):** Real backing virtual memory + `free` for `XMemAlloc*` / `XMemFree*` / `XMemVirtualAlloc` / `XMemMapPhysicalPages*`.
- [x] **HLE-04 (`cp-hle`):** Case-insensitive Linux VFS, GDK/XVD/XVC container mounting, and real `DirectStorage` (`dstorage_xs.dll`) async I/O + decompression queue.

---

## Milestone 2: Real D3D12.X COM Runtime & Vulkan 1.3+ Backend (`cp-hle`, `cp-gpu`, `cp-vk-sys`)

- [x] **D3D-01 (`cp-hle` + `cp-io`):** Binary-compatible COM vtables for `ID3D12Device`, `ID3D12CommandQueue`, `ID3D12CommandAllocator`, `ID3D12GraphicsCommandList` (+ Xbox `X` extensions), `ID3D12Resource`, `ID3D12DescriptorHeap`, `ID3D12PipelineState`, `ID3D12RootSignature`, and `ID3D12Fence`.
- [x] **VK-01 (`cp-vk-sys` / `cp-io`):** Upgrade GPU backend (raw Vulkan via `ash` isolated in `cp-io` if `wgpu` blocks required extensions) for:
  - [x] Bindless descriptor indexing (`VK_EXT_descriptor_indexing`)
  - [x] `VK_KHR_dynamic_rendering` + MRTs (up to 8 color targets) + depth/stencil + blend/rasterizer states
  - [x] `VK_EXT_mesh_shader` (`DispatchMesh` wired end-to-end)
  - [x] `VK_KHR_ray_query` & `VK_KHR_acceleration_structure`
  - [x] `VK_EXT_memory_budget` & `VK_EXT_external_memory_host`
  - [x] Timeline semaphores, explicit compute/graphics/copy barriers, and `ExecuteIndirect`
- [x] **VK-02 (`cp-gpu`):** Persistent pipeline/descriptor/buffer caches (eliminate per-draw pipeline creation and `device.poll(Maintain::Wait)` stalls).
- [x] **VK-03 (`cp-gpu` + `cp-vk-sys`):** Connect `GpuEngine` directly to `SwapchainState` (`winit` window) and `RuntimeConfig::upscaler` (`UpscalerPreset`).

---

## Milestone 3: Semantically Complete RDNA 2 (GFX10) → SPIR-V 1.6 Compiler (`cp-gfx10`, `cp-ir`, `cp-spirv`)

- [x] **ISA-01 (`cp-gfx10`):** Full operand & modifier decoding (`abs`/`neg`/`clamp`/`omod`, `DPP8`/`DPP16`, `SDWA`, `EXEC_LO/HI`, `VCC_LO/HI`, `SCC`, `M0`, 64-bit register pairs, `s_swappc_b64`).
- [x] **IR-02 (`cp-ir`):** Real hardware shader input initialization (Thread/Workgroup ID, VertexID/InstanceID, barycentrics, SGPR user data / root descriptors).
- [x] **IR-03 (`cp-ir` + `cp-spirv`):** Complete scalar & vector ALU coverage (`VOP1` `v_cvt_*`/`v_rcp`/`v_rsq`/`v_sqrt`/`v_sin`/`v_cos`/`v_exp`/`v_log`/`v_floor`/`v_fract`/`v_readfirstlane`, `VOP2`, `VOP3`, `VOP3P` fp16/i16, `SOP1`/`SOP2`/`SOPK`/`SOPC`/`VOPC`).
- [x] **IR-04 (`cp-ir` + `cp-spirv`):** Real memory, texture, LDS, and interpolation lowering:
  - [x] `SMEM` constant/descriptor buffer loads with real offsets/widths
  - [x] `MUBUF`/`MTBUF` structured/typed buffer loads & stores
  - [x] `MIMG` (`OpTypeImage`, `OpTypeSampler`, `OpImageSample*`, `OpImageFetch`, `OpImageWrite`, NSA coords)
  - [x] `DS` (Workgroup LDS + `OpAtomic*`) and `FLAT`/`GLOBAL`/`SCRATCH`
  - [x] `VINTRP` (pixel attribute interpolation from `VS` varyings)
- [x] **IR-05 (`cp-ir` + `cp-spirv`):** Real multi-stage graphics IO (`VS` inputs + `PARAM0..31`, `PS` `MRT0..7` + `MRTZ` + `OpDemoteToHelperInvocation`, `MS`/`AS` from real GFX10).
- [x] **IR-06 (`cp-ir`):** Real SSA `OpPhi` construction across basic blocks, real `SCC`/`VCC`/`EXEC` branch conditions, full reducible + irreducible structurization, `s_barrier` (`OpControlBarrier`), and Wave64-on-Wave32 LDS/ballot/barrier correctness.

---

## Milestone 4: Real Xbox Hardware Formats, Ray Tracing, Audio, Video & Input

- [x] **FMT-01:** Real AMD GFX10 **AddrLib** `64KB_S`/`64KB_D`/`64KB_S_X`/`64KB_D_X` swizzle equations across all bpp (1–16B, BC1–BC7 4×4 blocks, mipmaps, arrays, 3D) — validated against real retail textures.
- [x] **FMT-02:** Real Xbox **BCPack** decoder (multi-stream interleaved rANS + BCn endpoint/index streams + GPU compute path).
- [x] **RT-01:** Intercept `XboxBvhBuilder.dll` / `BuildRaytracingAccelerationStructure` and map `image_bvh*_intersect_ray` to `VK_KHR_ray_query`.
- [x] **AUD-01:** Audio pipeline (`xapu.dll` / `XAudio2` / Opus & XMA decoding) → PipeWire/ALSA.
- [x] **VID-01:** Video playback (`bink2*` / Media Foundation cutscenes).
- [ ] **INP-01:** Wire [InputMapper](../crates/cp-hle/src/input.rs) into real `GameInput.dll` COM interfaces (adding D-pad, L3/R3, View, haptics).
- [ ] **GDK-01:** Offline `xgameruntime.dll` / `libHttpClient.GDK.dll` user profile & save-game VFS.

---

## Quality & Mutation Testing Backlog (Target: 100% Kill Rate Everywhere)

- [x] **100.0% kill rate achieved (9 crates):** `cp-patches`, `cp-config`, `cp-core`, `cp-cache`, `cp-io`, `cp-mem`, `cp-spirv`, `cp-gpu`, `cp-hle`.
- [ ] **MUT-01 (`cp-pe`):** Eliminate final ~4 remaining `mapper.rs` / `sgd5.rs` mutants (currently ~97.5%+) and add `cp-pe` to `task mutate`.
- [ ] **MUT-02 (`cp-gfx10`):** Drive `cp-gfx10` from ~56%+ to 100% (verify `encoding_and_flow_spec.rs` gains and kill remaining `decode.rs`/`flow.rs`/`encoding.rs` survivors).
- [ ] **MUT-03 (`cp-ir`):** Replace `spirv-val`-only tests with golden IR/SPIR-V assertions and live GPU execution oracle tests to drive `cp-ir` from 50.7% → 100%.
- [ ] **MUT-04 (`cp-cli`):** Expand [cli_spec.rs](../crates/cp-cli/tests/cli_spec.rs) to kill remaining CLI formatting/error-path mutants.
- [ ] **MUT-05 (`cp-vk-sys`):** Extract pure testable state/telemetry logic out of `window.rs` / `swapchain.rs` and drive unit-testable code to 100%.
