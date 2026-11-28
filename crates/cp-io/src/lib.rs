//! Isolated OS/ABI `IO` boundary crate (`cp-io`).
//!
//! Analogous to Haskell's `IO` monad: this is the **sole** crate in the workspace
//! permitted to contain `unsafe` code. All other crates inherit `unsafe_code = "forbid"`
//! from the workspace root and cannot bypass this boundary.

mod exec;
mod image;

pub use exec::{ExecPage, IoError};
pub use image::LiveImage;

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
