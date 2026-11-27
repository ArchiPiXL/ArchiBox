# ArchiBox

**ArchiBox** is a clean-room, native Linux-first, cross-platform Xbox Series X|S compatibility and game preservation runtime written in pure Rust (`unsafe_code = "forbid"`), targeting **Vulkan 1.3+** and **direct RDNA 2 (GFX10) → SPIR-V 1.6** shader translation.

Authored by **ArchiPiXL**.

## Architecture Principles

- **Native Linux-First, Cross-Platform by Design:** Single Vulkan 1.3+ GPU backend and direct SPIR-V 1.6 emitter (eliminating D3D12/DXIL/`vkd3d-proton`/`dxil-spirv` double translation on Linux while remaining natively portable to Windows, AMD, NVIDIA, and Intel).
- **Zero `unsafe` Workspace:** `unsafe_code = "forbid"`, `clippy::pedantic = "deny"`, `missing_docs = "deny"`, and `garde-fou` architectural guardrails enforced across all crates.
- **Wave32 & Wave64 First-Class:** Pure IR `pair_wave64_for_wave32` lowering for 32-lane hardware (e.g., NVIDIA Ada Lovelace) alongside native Wave64 support for AMD RDNA.
- **Modular & Test-Driven:** 15 single-responsibility crates (`cp-core` through `cp-gpu`) validated against `/usr/bin/spirv-val --target-env vulkan1.3` and live Vulkan GPU compute tests.

## Quick Start

```bash
# Run unit/integration tests, clippy::pedantic, and garde-fou checks
task verify

# Inspect or decode a console SGD5 shader archive
task corpus SHADER_ARCHIVE=/path/to/archive.sgd5
task decode SHADER_ARCHIVE=/path/to/archive.sgd5
```

## Contributing & Agent Hub

- See [CREDITS.md](CREDITS.md) for upstream research attributions and contributor history.
- See [.agents/README.md](.agents/README.md), [.agents/STATUS.md](.agents/STATUS.md), [.agents/ISSUES.md](.agents/ISSUES.md), and [.agents/HANDOFF.md](.agents/HANDOFF.md) for the live crate map, issue tracker, and ADRs.

## License

Licensed under **GPL-3.0-or-later**. ArchiBox contains no proprietary console SDKs, keys, or game assets; users must supply legally owned, decrypted software.
