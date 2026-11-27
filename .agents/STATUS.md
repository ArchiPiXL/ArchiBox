# Workspace Status Dashboard

- **Last Verified:** 2026-11-27
- **Target Primary Host:** CachyOS Linux, Intel Core i9-13900HX, NVIDIA RTX 4090 Laptop (Ada Lovelace / Wave32 / 16 GB VRAM), 30 GiB RAM
- **Gate Status:** `task verify` **PASS** (`79/79` tests, `0` clippy warnings, `118` files / `0` `garde-fou` violations, `0` `unsafe` blocks)

## Crate Inventory (15 Crates)

| Crate | Responsibility | Tests | Live GPU / Validator |
| :--- | :--- | :---: | :--- |
| `cp-core` | Zero-panic LE binary readers, `ParseError`, BLAKE3 hashing | 3 | — |
| `cp-config` | Hardware profiles, 4K `UpscalerPreset` matrix & `AmbientRtBand` RT lighting | 3 | — |
| `cp-pe` | `PE64` parser, `.reloc` mapper & `IAT` patcher, `SGD5`, `DXBC`, `DXIL`, `FSSM`, `PS\0\x09` | 7 | Real `SGD5` + PE64 |
| `cp-gfx10` | Zero-alloc (`Copy` 5-word) GFX10 CFG & far-jump decoder | 6 | 26,698 real shaders |
| `cp-spirv` | Zero-dep SPIR-V 1.6 emitter (Compute + `VS`/`PS`/`Gradient`/`MeshEXT` + `OpAtomicCompareExchange`) | 5 | `spirv-val vulkan1.3` |
| `cp-ir` | Pure SSA IR, GFX10 lifter (`EXP`→`VS`/`PS`, RDNA2 ext ops, `v255` guard), CFG, `OpSwitch`, Wave32 | 16 | `spirv-val vulkan1.3` |
| `cp-bvh` | RDNA 2 `image_bvh` AABB/Box4/Triangle/Shadow-AnyHit oracle + GPU AABB64 & Tri64 kernels | 6 | **RTX 4090M live** |
| `cp-cache` | BLAKE3 sharded SPIR-V cache + fingerprinted `BadCache` (atomic `.tmp` → rename) | 2 | — |
| `cp-formats` | `BCPack` rANS codec, 256B micro-tile & 64 KiB `64KB_S`/`64KB_D` GPU detilers | 5 | **RTX 4090M live** |
| `cp-mem` | 64 KiB dirty-page coalescer, 64-shard `ShardedJournal`, `BudgetPool`, `VramSnapshot`, `FrameTimeStats` | 5 | — |
| `cp-patches` | Atomic, byte-verified `"porting, not emulating"` patch registry | 1 | — |
| `cp-hle` | Pure `VirtualFs`, `XMemArena`, `ThinCommandList` (`ExecuteIndirect` barrier), `ThunkTable`, `InputMapper`, `HostBridge` | 10 | — |
| `cp-gpu` | End-to-end `GpuEngine`, `BootSession`, `UploadPrelude`, `FrameCapture` replay, headless PNG `ScreenshotRecorder` | 7 | **RTX 4090M live** |
| `cp-vk-sys` | 100% safe Vulkan compute, offscreen render pass, `winit` swapchain + live `GameInput`/`p99` HUD | 3 | **RTX 4090M live** |
| `cp-cli` | Native Linux CLI (`profile`, `bridge`, `pe`, `map`, `snapshot`, `window`, `window:gfx10`, `*-corpus`) | 0 | Real `SGD5` corpus |

## Reference Console Title Corpus Benchmarks (Popular Title `SGD5` Archive)

| Metric | Value | Command |
| :--- | :--- | :--- |
| `SGD5` → `DXBC` → `FSSM` parse | **26,503 / 26,503** (`0` errors) in **170.4 ms** | `task corpus` |
| Native GFX10 stage programs | **26,698** (`Wave64 = 24,036`, `Wave32 = 2,662`) | `task corpus` |
| Full GFX10 decode + CFG build | **44,386,798 insts**, **2,299,689 blocks**, **129,122 loops** in **522.6 ms** (`0` failures) | `task decode` |
| Full GFX10 → IR → SPIR-V 1.6 compile | **26,698 / 26,698 (100.00%)** (`VS=2,626`, `PS=12,101`, `CS=11,971`), **326.06M words** in **1.13 s** (`0` failures, `107/107` `spirv-val` valid) | `task compile` |
| Retail console PE64 executable audit | **10 sections**, **68 / 68 DLLs (587 symbols)**: `11` HLE, `57` Proton/Win32, **`0` Missing** | `task pe` |
| Retail PE64 map + `.reloc` + IAT patch | **176 MiB** mapped, **598,282** `DIR64` relocs, **587/587** IAT slots (`109` HLE thunks) in **39.8 ms** | `task map` |
