//! Binary-compatible Win64 D3D12.X COM objects and `extern "win64"` vtables (`D3D-01`).

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use cp_hle::{D3d12Interface, E_NOINTERFACE, E_NOTIMPL, E_POINTER, HResult, Iid, S_OK};

/// Binary-compatible Win64 COM object header (`[this + 0x00]` = vtable pointer).
#[repr(C)]
#[derive(Debug)]
pub struct ComObject {
    vtable: *const *const (),
    kind: D3d12Interface,
    id: u32,
    refs: AtomicU32,
    /// Interface-specific 64-bit state (fence value, resource GPU VA, or descriptor start).
    value: AtomicU64,
}

// SAFETY: `vtable` points to immutable `'static` function pointer tables; all mutable fields are atomic.
unsafe impl Sync for ComObject {}
// SAFETY: `ComObject` holds only static vtable pointers and atomic primitives.
unsafe impl Send for ComObject {}

#[repr(transparent)]
struct VTable<const N: usize>([*const (); N]);

// SAFETY: VTable contains only immutable function addresses.
unsafe impl<const N: usize> Sync for VTable<N> {}

impl ComObject {
    /// Constructs a live binary-compatible COM object for `kind` with refcount `1`.
    #[must_use]
    pub fn new(kind: D3d12Interface, id: u32, initial_value: u64) -> Box<Self> {
        Box::new(Self {
            vtable: vtable_for(kind),
            kind,
            id,
            refs: AtomicU32::new(1),
            value: AtomicU64::new(initial_value),
        })
    }

    /// Returns the COM interface kind of this object.
    #[must_use]
    pub const fn kind(&self) -> D3d12Interface {
        self.kind
    }

    /// Returns the logical runtime object ID.
    #[must_use]
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// Returns the current COM reference count.
    #[must_use]
    pub fn ref_count(&self) -> u32 {
        self.refs.load(Ordering::Acquire)
    }

    /// Returns the current 64-bit state value (fence value or GPU virtual address).
    #[must_use]
    pub fn value(&self) -> u64 {
        self.value.load(Ordering::Acquire)
    }

    /// Returns the raw `this` pointer (`*const ComObject` as `u64`) for passing to guest code.
    #[must_use]
    pub fn as_guest_ptr(&self) -> u64 {
        core::ptr::from_ref(self) as usize as u64
    }
}

fn vtable_for(kind: D3d12Interface) -> *const *const () {
    match kind {
        D3d12Interface::Device => DEVICE_VT.0.as_ptr(),
        D3d12Interface::CommandQueue => QUEUE_VT.0.as_ptr(),
        D3d12Interface::CommandAllocator => ALLOCATOR_VT.0.as_ptr(),
        D3d12Interface::GraphicsCommandList => CMDLIST_VT.0.as_ptr(),
        D3d12Interface::Resource => RESOURCE_VT.0.as_ptr(),
        D3d12Interface::DescriptorHeap => HEAP_VT.0.as_ptr(),
        D3d12Interface::PipelineState => PSO_VT.0.as_ptr(),
        D3d12Interface::RootSignature => ROOTSIG_VT.0.as_ptr(),
        D3d12Interface::Fence => FENCE_VT.0.as_ptr(),
    }
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_query_interface(
    this: *const ComObject,
    riid: *const Iid,
    ppv: *mut *mut c_void,
) -> HResult {
    if this.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    // SAFETY: Caller passed non-null COM `this` and `riid` pointers.
    let (obj, iid) = unsafe { (&*this, &*riid) };
    if obj.kind.matches_iid(iid) {
        obj.refs.fetch_add(1, Ordering::AcqRel);
        // SAFETY: `ppv` is non-null output pointer per COM contract.
        unsafe { *ppv = this.cast_mut().cast::<c_void>() };
        S_OK
    } else {
        // SAFETY: COM requires zeroing `*ppv` on `E_NOINTERFACE`.
        unsafe { *ppv = core::ptr::null_mut() };
        E_NOINTERFACE
    }
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_add_ref(this: *const ComObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: Non-null `ComObject` pointer.
    unsafe { &*this }.refs.fetch_add(1, Ordering::AcqRel) + 1
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_release(this: *const ComObject) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: Non-null `ComObject` pointer.
    let refs = &unsafe { &*this }.refs;
    let prev = refs.try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1));
    prev.map_or(0, |n| n.saturating_sub(1))
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_ok(_this: *const ComObject) -> HResult {
    S_OK
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_not_impl(_this: *const ComObject) -> HResult {
    E_NOTIMPL
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_get_node_count(_this: *const ComObject) -> u32 {
    1
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_get_value(this: *const ComObject) -> u64 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: Non-null `ComObject` pointer.
    unsafe { &*this }.value.load(Ordering::Acquire)
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_fence_signal(this: *const ComObject, value: u64) -> HResult {
    if this.is_null() {
        return E_POINTER;
    }
    // SAFETY: Non-null `ComObject` pointer.
    unsafe { &*this }.value.store(value, Ordering::Release);
    S_OK
}

#[cfg(target_arch = "x86_64")]
extern "win64" fn com_queue_signal(
    _this: *const ComObject,
    fence: *const ComObject,
    value: u64,
) -> HResult {
    com_fence_signal(fence, value)
}

#[cfg(target_arch = "x86_64")]
const fn fn_ptr<T>(f: T) -> *const () {
    // SAFETY: Function pointers have the same layout as `*const ()` on x86-64.
    let ptr: *const () = unsafe { core::mem::transmute_copy(&f) };
    core::mem::forget(f);
    ptr
}

#[cfg(target_arch = "x86_64")]
macro_rules! base_iunknown {
    () => {
        [
            fn_ptr(com_query_interface as extern "win64" fn(*const ComObject, *const Iid, *mut *mut c_void) -> HResult),
            fn_ptr(com_add_ref as extern "win64" fn(*const ComObject) -> u32),
            fn_ptr(com_release as extern "win64" fn(*const ComObject) -> u32),
            fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult), // GetPrivateData
            fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult),       // SetPrivateData
            fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult),       // SetPrivateDataInterface
            fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult),       // SetName
            fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult), // GetDevice / GetNodeCount
        ]
    };
}

#[cfg(target_arch = "x86_64")]
static DEVICE_VT: VTable<16> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 16];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 7 {
        t[i] = base[i];
        i += 1;
    }
    t[7] = fn_ptr(com_get_node_count as extern "win64" fn(*const ComObject) -> u32);
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static FENCE_VT: VTable<12> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 12];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    t[8] = fn_ptr(com_get_value as extern "win64" fn(*const ComObject) -> u64);
    t[9] = fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult);
    t[10] = fn_ptr(com_fence_signal as extern "win64" fn(*const ComObject, u64) -> HResult);
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static RESOURCE_VT: VTable<12> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 12];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    t[8] = fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult);
    t[9] = fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult);
    t[11] = fn_ptr(com_get_value as extern "win64" fn(*const ComObject) -> u64);
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static HEAP_VT: VTable<12> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 12];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    t[9] = fn_ptr(com_get_value as extern "win64" fn(*const ComObject) -> u64);
    t[10] = fn_ptr(com_get_value as extern "win64" fn(*const ComObject) -> u64);
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static QUEUE_VT: VTable<16> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 16];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    t[10] = fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult);
    t[14] = fn_ptr(
        com_queue_signal as extern "win64" fn(*const ComObject, *const ComObject, u64) -> HResult,
    );
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static ALLOCATOR_VT: VTable<10> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 10];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    t[8] = fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult);
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static CMDLIST_VT: VTable<16> = {
    let mut t = [fn_ptr(com_ok as extern "win64" fn(*const ComObject) -> HResult); 16];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static PSO_VT: VTable<10> = {
    let mut t = [fn_ptr(com_not_impl as extern "win64" fn(*const ComObject) -> HResult); 10];
    let base = base_iunknown!();
    let mut i = 0;
    while i < 8 {
        t[i] = base[i];
        i += 1;
    }
    VTable(t)
};

#[cfg(target_arch = "x86_64")]
static ROOTSIG_VT: VTable<8> = VTable(base_iunknown!());
