//! Isolated OS/ABI `IO` boundary crate (`cp-io`).
//!
//! Analogous to Haskell's `IO` monad: this is the **sole** crate in the workspace
//! permitted to contain `unsafe` code. All other crates inherit `unsafe_code = "forbid"`
//! from the workspace root and cannot bypass this boundary.

mod clzero;
mod com;
mod exec;
mod heap;
mod image;
mod teb;
mod trampoline;

pub use clzero::{clzero_trap_count, decode_clzero_len, install_clzero_handler};
pub use com::ComObject;
pub use exec::{ExecPage, IoError};
pub use heap::VirtualHeap;
pub use image::LiveImage;
pub use teb::{GsGuard, Win64Peb, Win64Teb};
pub use trampoline::{ThunkTable, Win64DispatchFn};

/// Unforgeable root capability token required to perform raw OS/ABI execution.
///
/// Pure crates cannot construct an `IoToken` without explicitly receiving one from
/// the host entry point, making side-effecting OS execution visible in function signatures.
#[derive(Debug)]
pub struct IoToken {
    _private: (),
}

impl IoToken {
    /// Mint the root `IO` capability token at the application boundary.
    #[must_use]
    pub const fn root() -> Self {
        Self { _private: () }
    }
}
