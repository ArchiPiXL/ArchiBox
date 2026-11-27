# Workspace Status Dashboard

- **Last Verified:** 2026-11-27
- **Target Primary Host:** CachyOS Linux, Intel Core i9-13900HX, NVIDIA RTX 4090 Laptop (Ada Lovelace / Wave32 / 16 GB VRAM), 30 GiB RAM
- **Gate Status:** `task verify` **PASS** (`45/45` tests, `0` clippy warnings, `74` files / `0` `garde-fou` violations, `0` `unsafe` blocks)

## Crate Inventory (15 Crates)

| Crate | Responsibility | Tests | Live GPU / Validator |
| :--- | :--- | :---: | :--- |
| `cp-core` | Zero-panic LE binary readers, `ParseError`, BLAKE3 hashing | 3 | — |
| `cp-config` | Typed hardware profiles (`linux_nvidia_ada_30g`, `amd_rdna_native`) | 1 | — |
| `cp-pe` | `SGD5`, `DXBC`, `DXIL`, `XDAT`/`XBCH`, `FSSM`, `PS\0\x09` shader packs | 4 | Real `SGD5` corpus |
| `cp-gfx10` | Zero-alloc (`Copy` 5-word) GFX10 CFG & far-jump decoder | 6 | 26,698 real shaders |
| `cp-spirv` | Zero-dep SPIR-V 1.6 emitter (Compute + `VS`/`PS` Graphics) + `spirv-val` | 2 | `spirv-val vulkan1.3` |
| `cp-ir` | Pure SSA IR, GFX10 lifter (`SMEM`/`MUBUF`/`MIMG`/`VOPC`/`SOPC`/`EXEC`), CFG, Wave32 | 12 | `spirv-val vulkan1.3` |
| `cp-bvh` | RDNA 2 `image_bvh` AABB/Box4/Triangle oracle + GPU AABB64 kernel | 4 | **RTX 4090M live** |
| `cp-cache` | BLAKE3 sharded on-disk SPIR-V cache (atomic `.tmp` → rename) | 1 | — |
| `cp-formats` | Xbox 256B Morton micro-tile CPU reference + GPU compute detiler | 3 | **RTX 4090M live** |
| `cp-mem` | 64 KiB dirty-page bitset coalescer + LRU `BudgetPool` | 2 | — |
| `cp-patches` | Atomic, byte-verified `"porting, not emulating"` patch registry | 1 | — |
| `cp-hle` | Pure `VirtualFs`, `XMemArena`, and `ThinCommandList` state machines | 3 | — |
| `cp-gpu` | End-to-end `GpuEngine` (Compute + Graphics render pass + `SpirvCache`) | 2 | **RTX 4090M live** |
| `cp-vk-sys` | 100% safe Vulkan compute & graphics render-pass runner (`wgpu` + SPIR-V) | 1 | **RTX 4090M live** |
| `cp-cli` | Native Linux CLI (`profile`, `inspect-corpus`, `decode-corpus`, `compile-corpus`) | 0 | Real `SGD5` corpus |

## Reference Console Title Corpus Benchmarks (Popular Title `SGD5` Archive)

| Metric | Value | Command |
| :--- | :--- | :--- |
| `SGD5` → `DXBC` → `FSSM` parse | **26,503 / 26,503** (`0` errors) in **170.4 ms** | `task corpus` |
| Native GFX10 stage programs | **26,698** (`Wave64 = 24,036`, `Wave32 = 2,662`) | `task corpus` |
| Full GFX10 decode + CFG build | **44,386,798 insts**, **2,299,689 blocks**, **129,122 loops** in **522.6 ms** (`0` failures) | `task decode` |
| Full GFX10 → IR → SPIR-V 1.6 compile | **26,688 / 26,698 (99.96%)**, **342.99M SPIR-V words** in **893.6 ms** (`107/107` `spirv-val` sample valid) | `task compile` |
