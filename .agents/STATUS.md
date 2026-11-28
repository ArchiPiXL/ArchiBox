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
| `cp-io` | Isolated `unsafe` OS/ABI boundary (`IoToken`, W^X `ExecPage`, `LiveImage`, `ThunkTable`, `Win64Teb`/`GsGuard`, `clzero` `SIGILL`, `VirtualHeap`) | **100.0%** | Live x86-64 PE64 + IAT-thunk + `XMemAlloc` OS execution verified |
| `cp-mem` | 64 KiB `PageTracker`, `FrameTimeStats`, AMD GFX10 `AddrLib` (`64KB_S/D/S_X/D_X`) & `BCPack` interleaved rANS codec | **100.0%** | Milestone 4 complete (`FMT-01`, `FMT-02`) |
| `cp-patches` | Atomic, byte-verified, overlap-checked patch registry | **100.0%** | Verified via `task mutate` |
| `cp-hle` | Case-insensitive `VirtualFs`, `DStorageQueue`, `Win32Core`/`Win64Args`, `D3d12Runtime`, `AudioMixer`/`XMA2`, `Bink2`/`YUV420`, full `InputMapper`+haptics, offline `XUser`/`XGameSave` | **100.0%** | Milestones 1–4 complete |
| `cp-spirv` | Zero-dep SPIR-V 1.6 emitter + `GLSL.std.450` + typed `StorageClass`/`Decoration`/`BuiltIn` | **100.0%** | Validated via `spirv-val vulkan1.3` |
| `cp-gpu` | `GpuEngine` (`SpirvCache` + `BadCache` + `UploadPrelude` + batched `VkPipelineCache` + `UpscalerPreset` swapchain bridge), `Blas` BVH ray-query oracle, `BootSession`, `FrameCapture`, PNG + E2E checksums | **100.0%** | Milestones 2–4 complete (`VK-02`, `VK-03`, `RT-01`) |
| `cp-pe` | `PE64` parser/Data Directories (`0/3/5/9/10/13`)/section perms/reloc mapper (`DIR64`+`HIGHLOW`) + `SGD5`, `DXBC`, `DXIL`, `XDAT`, `FSSM`, `PS\0\x09` | **~97.5%+** | Milestone 1 complete (`PE-02`) |
| `cp-gfx10` | Zero-alloc (`Copy` 5-word) GFX10 encoding, CFG/far-jump decoder, full `Operand`/`Vop3Mods`/`DPP16`/`SDWA`/`RegPair`/`s_swappc_b64` | **55.9%+** | Milestone 3 complete (`ISA-01`) |
| `cp-ir` | Pure SSA IR, `VOP1`/`VOP3` math & conversions, Workgroup LDS + `OpAtomicIAdd` + `OpControlBarrier`, multi-stage `VS`/`PS` (`PARAM0..31`, `MRT0..7`, `MRTZ`, `Demote`), `OpPhi` structured CF, Wave32 pairing | **50.7%** | Milestone 3 complete (`IR-01`..`IR-06`) |
| `cp-vk-sys` | Safe Vulkan 1.3+ indexed/textured/depth/2x-MRT/indirect graphics pipeline, `VkPipelineCache`, `DeviceCapabilities`, `winit` swapchain + `UpscalerPreset` HUD | **19.4%** | Milestone 2 complete (`GPU-01`, `VK-01`..`VK-03`) |
| `cp-cli` | Native Linux CLI (`profile`, `bridge`, `pe`, `map`, `snapshot`, `window`, `*-corpus`) | *E2E added* | Added `cli_spec.rs` covering all 9 subcommands |

> See [TODO.md](TODO.md) for the honest gap analysis and prioritized milestones required to run GTA 6.
