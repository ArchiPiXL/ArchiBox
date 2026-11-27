# Workspace Status Dashboard

- **Last Verified:** 2026-11-27
- **Target Primary Host:** CachyOS Linux, Intel Core i9-13900HX, NVIDIA RTX 4090 Laptop (Ada Lovelace / Wave32 / 16 GB VRAM), 30 GiB RAM
- **Gate Status:** `task verify` **PASS** (`61/61` tests, `0` clippy warnings, `98` files / `0` `garde-fou` violations, `0` `unsafe` blocks)

## Crate Inventory (15 Crates)

| Crate | Responsibility | Tests | Live GPU / Validator |
| :--- | :--- | :---: | :--- |
| `cp-core` | Zero-panic LE binary readers, `ParseError`, BLAKE3 hashing | 3 | — |
| `cp-config` | Typed hardware profiles (`linux_nvidia_ada_30g`, `amd_rdna_native`) | 1 | — |
| `cp-pe` | `PE64` parser & `.reloc` mapper, `SGD5`, `DXBC`, `DXIL`, `XDAT`/`XBCH`, `FSSM`, `PS\0\x09` | 6 | Real `SGD5` + PE64 |
| `cp-gfx10` | Zero-alloc (`Copy` 5-word) GFX10 CFG & far-jump decoder | 6 | 26,698 real shaders |
| `cp-spirv` | Zero-dep SPIR-V 1.6 emitter (Compute + `VS`/`PS`/`Gradient`/`MeshEXT`) | 4 | `spirv-val vulkan1.3` |
| `cp-ir` | Pure SSA IR, GFX10 lifter (`EXP`→`VS`/`PS`), CFG dominators, `OpSwitch`, Wave32 | 15 | `spirv-val vulkan1.3` |
| `cp-bvh` | RDNA 2 `image_bvh` AABB/Box4/Triangle oracle + GPU AABB64 & Tri64 kernels | 5 | **RTX 4090M live** |
| `cp-cache` | BLAKE3 sharded on-disk SPIR-V cache (atomic `.tmp` → rename) | 1 | — |
| `cp-formats` | `BCPack` rANS codec, 256B micro-tile & 64 KiB `64KB_S`/`64KB_D` GPU detilers | 5 | **RTX 4090M live** |
| `cp-mem` | 64 KiB dirty-page bitset coalescer + LRU `BudgetPool` | 2 | — |
| `cp-patches` | Atomic, byte-verified `"porting, not emulating"` patch registry | 1 | — |
| `cp-hle` | Pure `VirtualFs`, `XMemArena`, `ThinCommandList`, `HostBridge` (17 HLE imports + DLL audit) | 6 | — |
| `cp-gpu` | End-to-end `GpuEngine` + `PE64→HostBridge→Vulkan` `BootSession` | 4 | **RTX 4090M live** |
| `cp-vk-sys` | 100% safe Vulkan compute, offscreen render pass & `winit` swapchain window | 2 | **RTX 4090M live** |
| `cp-cli` | Native Linux CLI (`profile`, `bridge`, `pe`, `window`, `window:gfx10`, `*-corpus`) | 0 | Real `SGD5` corpus |

## Reference Console Title Corpus Benchmarks (Popular Title `SGD5` Archive)

| Metric | Value | Command |
| :--- | :--- | :--- |
| `SGD5` → `DXBC` → `FSSM` parse | **26,503 / 26,503** (`0` errors) in **170.4 ms** | `task corpus` |
| Native GFX10 stage programs | **26,698** (`Wave64 = 24,036`, `Wave32 = 2,662`) | `task corpus` |
| Full GFX10 decode + CFG build | **44,386,798 insts**, **2,299,689 blocks**, **129,122 loops** in **522.6 ms** (`0` failures) | `task decode` |
| Full GFX10 → IR → SPIR-V 1.6 compile | **26,698 / 26,698 (100.00%)** (`VS=2,626`, `PS=12,101`, `CS=11,971`), **326.06M words** in **1.13 s** (`0` failures, `107/107` `spirv-val` valid) | `task compile` |
| Retail console PE64 executable audit | **10 sections**, **68 DLLs (587 symbols)**: `3` HLE (`17` syms), `54` Proton/Win32, `11` remaining | `task pe` |
