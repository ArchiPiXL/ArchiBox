//! Pure-Rust modular Xbox Series HLE state machines (`vfs`, `xmem`, `d3d12_xs`, `bridge`).

mod audio;
mod bridge;
mod cmdlist;
mod d3d12;
mod d3d12_iids;
mod dstorage;
mod gdk;
mod imports;
mod input;
mod resolver;
mod thunks;
mod vfs;
mod video;
mod win32;
mod xmem;

pub use audio::{AudioMixer, AudioVoice, XBOX_SAMPLE_RATE, XmaPacketHeader};
pub use bridge::{BootSummary, HleLibrary, HostBridge};
pub use cmdlist::{GpuCmd, ThinCommandList, plan_indirect_ordering};
pub use d3d12::{D3d12Runtime, drain_submitted_cmds};
pub use d3d12_iids::{
    D3d12Interface, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_POINTER, HResult,
    IID_ID3D12_COMMAND_ALLOCATOR, IID_ID3D12_COMMAND_QUEUE, IID_ID3D12_DESCRIPTOR_HEAP,
    IID_ID3D12_DEVICE, IID_ID3D12_FENCE, IID_ID3D12_GRAPHICS_COMMAND_LIST,
    IID_ID3D12_PIPELINE_STATE, IID_ID3D12_RESOURCE, IID_ID3D12_ROOT_SIGNATURE, IID_IUNKNOWN, Iid,
    S_OK, guid,
};
pub use dstorage::{DStorageCompression, DStorageQueue, DStorageRequest};
pub use gdk::{XGameSaveStore, XUserProfile};
pub use input::{
    BTN_A, BTN_B, BTN_DPAD_DOWN, BTN_DPAD_LEFT, BTN_DPAD_RIGHT, BTN_DPAD_UP, BTN_L3, BTN_LB,
    BTN_MENU, BTN_R3, BTN_RB, BTN_VIEW, BTN_X, BTN_Y, DualSenseReport, GamepadState, HapticState,
    HostKey, InputMapper,
};
pub use resolver::{ImportRoute, classify_dll_route};
pub use thunks::{THUNK_BASE_VA, ThunkEntry, ThunkTable};
pub use vfs::VirtualFs;
pub use video::{Bink2Header, yuv420_to_rgba8};
pub use win32::{Win32State, Win64Args, dispatch_win32, is_win32_core_dll};
pub use xmem::{XMEM_BASE_VA, XMemArena};
