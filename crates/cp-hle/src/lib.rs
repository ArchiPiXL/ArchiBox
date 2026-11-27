//! Pure-Rust modular Xbox Series HLE state machines (`vfs`, `xmem`, `d3d12_xs`, `bridge`).

mod bridge;
mod cmdlist;
mod imports;
mod resolver;
mod thunks;
mod vfs;
mod xmem;

pub use bridge::{BootSummary, HleLibrary, HostBridge};
pub use cmdlist::{GpuCmd, ThinCommandList};
pub use resolver::{ImportRoute, classify_dll_route};
pub use thunks::{THUNK_BASE_VA, ThunkEntry, ThunkTable};
pub use vfs::VirtualFs;
pub use xmem::XMemArena;
