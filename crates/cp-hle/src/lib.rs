//! Pure-Rust modular Xbox Series HLE state machines (`vfs`, `xmem`, `d3d12_xs`, `bridge`).

mod bridge;
mod cmdlist;
mod dstorage;
mod imports;
mod input;
mod resolver;
mod thunks;
mod vfs;
mod win32;
mod xmem;

pub use bridge::{BootSummary, HleLibrary, HostBridge};
pub use cmdlist::{GpuCmd, ThinCommandList, plan_indirect_ordering};
pub use dstorage::{DStorageCompression, DStorageQueue, DStorageRequest};
pub use input::{
    BTN_A, BTN_B, BTN_LB, BTN_MENU, BTN_RB, BTN_X, BTN_Y, DualSenseReport, GamepadState, HostKey,
    InputMapper,
};
pub use resolver::{ImportRoute, classify_dll_route};
pub use thunks::{THUNK_BASE_VA, ThunkEntry, ThunkTable};
pub use vfs::VirtualFs;
pub use win32::{Win32State, Win64Args, dispatch_win32, is_win32_core_dll};
pub use xmem::{XMEM_BASE_VA, XMemArena};
