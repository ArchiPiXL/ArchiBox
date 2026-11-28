# Workspace Status Dashboard

- **Last Verified:** 2026-11-28
- **Target Primary Host:** CachyOS Linux, Intel Core i9-13900HX, NVIDIA RTX 4090 Laptop (Ada Lovelace / Wave32 / 16 GB VRAM), 30 GiB RAM
- **Gate Status:** `task verify` **PASS** (`cargo test --workspace`, live Vulkan `task e2e`, `0` clippy warnings, `task check:io` PASS, `110` files / `0` `garde-fou` violations)
- **Unsafe Boundary:** `unsafe_code = "forbid"` in all 13 pure crates; `unsafe` strictly isolated to `crates/cp-io` (Haskell `IO`-style `IoToken` capability boundary).

## Crate Inventory (14 Crates)

| Crate | Responsibility | Mutation Kill Rate | Notes |
| :--- | :--- | :---: | :--- |
| `cp-core` | Zero-panic LE binary readers, `ParseError`, BLAKE3 hashing | **100.0%** | Verified via `task mutate` |
| `cp-config` | Hardware profiles & 4K `UpscalerPreset` matrix | **100.0%** | Wired into `RuntimeConfig` |
| `cp-cache` | BLAKE3 sharded SPIR-V cache + fingerprinted `BadCache` | **100.0%** | Thread-safe `.tmp` + magic validation |
| `cp-io` | Isolated `unsafe` OS/ABI boundary (`IoToken`, W^X `ExecPage`, Win64 call) | **100.0%** | Live x86-64 Win64 execution verified |
| `cp-mem` | 64 KiB `PageTracker` coalescer & `FrameTimeStats` | **100.0%** | Dead `journal`/`budget`/`VramSnapshot` pruned |
| `cp-patches` | Atomic, byte-verified, overlap-checked patch registry | **100.0%** | Verified via `task mutate` |
| `cp-hle` | `VirtualFs`, non-null `XMemArena`, `ThinCommandList`, `ThunkTable`, `InputMapper`, `HostBridge` | **100.0%** | Stub HLE dispatchers; real Win64 ABI next (see `TODO.md`) |
| `cp-spirv` | Zero-dep SPIR-V 1.6 emitter + `GLSL.std.450` + typed `StorageClass`/`Decoration`/`BuiltIn` | **100.0%** | Validated via `spirv-val vulkan1.3` |
| `cp-gpu` | `GpuEngine` (`SpirvCache` + `BadCache` + `UploadPrelude`), `BootSession`, `FrameCapture`, PNG + E2E checksums | **100.0%** | Live RTX 4090M + IEEE CRC32/Adler-32 PNG tests |
| `cp-pe` | `PE64` parser/mapper/IAT patcher + `SGD5`, `DXBC`, `DXIL`, `XDAT`, `FSSM`, `PS\0\x09` | **~97.5%+** | Added `fssm_xdat_spec` & `pe_edge_spec` |
| `cp-gfx10` | Zero-alloc (`Copy` 5-word) GFX10 encoding & CFG/far-jump decoder | **55.9%+** | Added `encoding_and_flow_spec` (re-measure next) |
| `cp-ir` | Pure SSA IR, honest GFX10 lifter (no silent fallbacks), real `GLSL.std.450` ext ops, Wave32 pairing | **50.7%** | Semantic burn-down tracked in `TODO.md` |
| `cp-vk-sys` | Safe Vulkan compute/triangle pass, `winit` swapchain + live `GameInput`/`p99` HUD | **19.4%** | GUI event loop; real Vulkan 1.3 renderer next |
| `cp-cli` | Native Linux CLI (`profile`, `bridge`, `pe`, `map`, `snapshot`, `window`, `*-corpus`) | *E2E added* | Added `cli_spec.rs` covering all 9 subcommands |

> See [TODO.md](TODO.md) for the honest gap analysis and prioritized milestones required to run GTA 6.
