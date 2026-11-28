//! D3D12.X COM `HRESULT` codes, `IID` GUIDs, and interface classification (`D3D-01`).

/// Win32 / COM status code (`HRESULT`).
pub type HResult = i32;

/// Operation succeeded.
pub const S_OK: HResult = 0;
/// Interface not supported (`0x80004002`).
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32.cast_signed();
/// Null output pointer (`0x80004003`).
pub const E_POINTER: HResult = 0x8000_4003_u32.cast_signed();
/// Invalid argument (`0x80070057`).
pub const E_INVALIDARG: HResult = 0x8007_0057_u32.cast_signed();
/// Method not implemented (`0x80004001`).
pub const E_NOTIMPL: HResult = 0x8000_4001_u32.cast_signed();

/// 128-bit COM Interface Identifier (`IID` / `GUID` in memory order).
pub type Iid = [u8; 16];

/// Constructs a COM `IID` from its canonical `(Data1, Data2, Data3, Data4)` fields.
#[must_use]
pub const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> Iid {
    let a = a.to_le_bytes();
    let b = b.to_le_bytes();
    let c = c.to_le_bytes();
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6],
        d[7],
    ]
}

/// `IUnknown` IID (`00000000-0000-0000-C000-000000000046`).
pub const IID_IUNKNOWN: Iid = guid(0x0000_0000, 0x0000, 0x0000, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
/// `ID3D12Device` IID (`189819F1-1DB6-4B57-BE54-1821339B85F7`).
pub const IID_ID3D12_DEVICE: Iid = guid(
    0x1898_19F1,
    0x1DB6,
    0x4B57,
    [0xBE, 0x54, 0x18, 0x21, 0x33, 0x9B, 0x85, 0xF7],
);
/// `ID3D12CommandQueue` IID (`0EC870A6-5D7E-4C22-8CFC-5BAAE07616ED`).
pub const IID_ID3D12_COMMAND_QUEUE: Iid = guid(
    0x0EC8_70A6,
    0x5D7E,
    0x4C22,
    [0x8C, 0xFC, 0x5B, 0xAA, 0xE0, 0x76, 0x16, 0xED],
);
/// `ID3D12CommandAllocator` IID (`6102DEE4-AF59-4B09-B999-B44D73F09B24`).
pub const IID_ID3D12_COMMAND_ALLOCATOR: Iid = guid(
    0x6102_DEE4,
    0xAF59,
    0x4B09,
    [0xB9, 0x99, 0xB4, 0x4D, 0x73, 0xF0, 0x9B, 0x24],
);
/// `ID3D12GraphicsCommandList` IID (`5B160D0F-AC1B-4185-8BA8-B3AE42A5A455`).
pub const IID_ID3D12_GRAPHICS_COMMAND_LIST: Iid = guid(
    0x5B16_0D0F,
    0xAC1B,
    0x4185,
    [0x8B, 0xA8, 0xB3, 0xAE, 0x42, 0xA5, 0xA4, 0x55],
);
/// `ID3D12Resource` IID (`696442BE-A72E-4059-BC79-5B5C98040FAD`).
pub const IID_ID3D12_RESOURCE: Iid = guid(
    0x6964_42BE,
    0xA72E,
    0x4059,
    [0xBC, 0x79, 0x5B, 0x5C, 0x98, 0x04, 0x0F, 0xAD],
);
/// `ID3D12DescriptorHeap` IID (`8EFB471D-616C-4F49-90F7-127BB763FA51`).
pub const IID_ID3D12_DESCRIPTOR_HEAP: Iid = guid(
    0x8EFB_471D,
    0x616C,
    0x4F49,
    [0x90, 0xF7, 0x12, 0x7B, 0xB7, 0x63, 0xFA, 0x51],
);
/// `ID3D12PipelineState` IID (`765A30F3-F624-4C6F-A828-ACE948622445`).
pub const IID_ID3D12_PIPELINE_STATE: Iid = guid(
    0x765A_30F3,
    0xF624,
    0x4C6F,
    [0xA8, 0x28, 0xAC, 0xE9, 0x48, 0x62, 0x24, 0x45],
);
/// `ID3D12RootSignature` IID (`C54A6B66-72DF-4EE8-8BE5-A946A1429214`).
pub const IID_ID3D12_ROOT_SIGNATURE: Iid = guid(
    0xC54A_6B66,
    0x72DF,
    0x4EE8,
    [0x8B, 0xE5, 0xA9, 0x46, 0xA1, 0x42, 0x92, 0x14],
);
/// `ID3D12Fence` IID (`0A753DCF-C4D8-4B91-ADF6-BE5A60D95A76`).
pub const IID_ID3D12_FENCE: Iid = guid(
    0x0A75_3DCF,
    0xC4D8,
    0x4B91,
    [0xAD, 0xF6, 0xBE, 0x5A, 0x60, 0xD9, 0x5A, 0x76],
);

/// Concrete D3D12.X COM interface kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum D3d12Interface {
    /// `ID3D12Device` / `ID3D12Device1..11`.
    Device = 1,
    /// `ID3D12CommandQueue`.
    CommandQueue = 2,
    /// `ID3D12CommandAllocator`.
    CommandAllocator = 3,
    /// `ID3D12GraphicsCommandList` (+ Xbox `X` extensions).
    GraphicsCommandList = 4,
    /// `ID3D12Resource`.
    Resource = 5,
    /// `ID3D12DescriptorHeap`.
    DescriptorHeap = 6,
    /// `ID3D12PipelineState`.
    PipelineState = 7,
    /// `ID3D12RootSignature`.
    RootSignature = 8,
    /// `ID3D12Fence`.
    Fence = 9,
}

impl D3d12Interface {
    /// Returns the primary COM `IID` for this interface.
    #[must_use]
    pub const fn iid(self) -> Iid {
        match self {
            Self::Device => IID_ID3D12_DEVICE,
            Self::CommandQueue => IID_ID3D12_COMMAND_QUEUE,
            Self::CommandAllocator => IID_ID3D12_COMMAND_ALLOCATOR,
            Self::GraphicsCommandList => IID_ID3D12_GRAPHICS_COMMAND_LIST,
            Self::Resource => IID_ID3D12_RESOURCE,
            Self::DescriptorHeap => IID_ID3D12_DESCRIPTOR_HEAP,
            Self::PipelineState => IID_ID3D12_PIPELINE_STATE,
            Self::RootSignature => IID_ID3D12_ROOT_SIGNATURE,
            Self::Fence => IID_ID3D12_FENCE,
        }
    }

    /// Returns `true` if `QueryInterface` for `iid` succeeds on this interface.
    #[must_use]
    pub fn matches_iid(self, iid: &Iid) -> bool {
        *iid == IID_IUNKNOWN || *iid == self.iid()
    }
}
