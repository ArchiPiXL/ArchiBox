//! Pure-Rust modular Xbox Series HLE state machines (`vfs`, `xmem`, `d3d12_xs`).

mod cmdlist;
mod vfs;
mod xmem;

pub use cmdlist::{GpuCmd, ThinCommandList};
pub use vfs::VirtualFs;
pub use xmem::XMemArena;
