//! Pure zero-`unsafe` D3D12.X runtime object table (`D3D-01`).

use crate::cmdlist::{GpuCmd, ThinCommandList};
use crate::d3d12_iids::{E_INVALIDARG, HResult, S_OK};
use std::collections::BTreeMap;

/// Pure-Rust D3D12.X runtime object table tracking fences, resources, heaps, and command lists.
#[derive(Debug, Default)]
pub struct D3d12Runtime {
    next_id: u32,
    next_gpu_va: u64,
    fences: BTreeMap<u32, u64>,
    resource_vas: BTreeMap<u32, (u64, u64)>,
    descriptor_heaps: BTreeMap<u32, (u64, u32)>,
    cmd_lists: BTreeMap<u32, ThinCommandList>,
    submitted: Vec<GpuCmd>,
}

fn next_handle(counter: &mut u32) -> u32 {
    let id = *counter;
    *counter = counter.saturating_add(1);
    id
}

impl D3d12Runtime {
    /// Creates a fresh D3D12.X runtime with GPU virtual addresses starting at `0x1000_0000`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_id: 1,
            next_gpu_va: 0x1000_0000,
            fences: BTreeMap::new(),
            resource_vas: BTreeMap::new(),
            descriptor_heaps: BTreeMap::new(),
            cmd_lists: BTreeMap::new(),
            submitted: Vec::new(),
        }
    }

    /// Creates a new `ID3D12Fence` initialized to `initial_value`, returning its object ID.
    pub fn create_fence(&mut self, initial_value: u64) -> u32 {
        let id = next_handle(&mut self.next_id);
        self.fences.insert(id, initial_value);
        id
    }

    /// Returns the completed value of fence `id`, or `0` if unknown.
    #[must_use]
    pub fn fence_value(&self, id: u32) -> u64 {
        self.fences.get(&id).copied().unwrap_or(0)
    }

    /// Signals fence `id` to `value`, returning `S_OK` or `E_INVALIDARG`.
    pub fn signal_fence(&mut self, id: u32, value: u64) -> HResult {
        if let Some(slot) = self.fences.get_mut(&id) {
            *slot = value;
            S_OK
        } else {
            E_INVALIDARG
        }
    }

    /// Allocates a new `ID3D12Resource` of `size_bytes` (64 KiB aligned), returning `(id, gpu_va)`.
    pub fn create_resource(&mut self, size_bytes: u64) -> (u32, u64) {
        let id = next_handle(&mut self.next_id);
        let aligned = size_bytes.max(65_536).div_ceil(65_536) * 65_536;
        let va = self.next_gpu_va;
        self.next_gpu_va = self.next_gpu_va.saturating_add(aligned);
        self.resource_vas.insert(id, (va, aligned));
        (id, va)
    }

    /// Returns the GPU virtual address of resource `id`, or `0` if unknown.
    #[must_use]
    pub fn resource_gpu_va(&self, id: u32) -> u64 {
        self.resource_vas.get(&id).map_or(0, |&(va, _)| va)
    }

    /// Creates a new `ID3D12DescriptorHeap` with `num_descriptors`, returning `(id, gpu_start)`.
    pub fn create_descriptor_heap(&mut self, num_descriptors: u32) -> (u32, u64) {
        let id = next_handle(&mut self.next_id);
        let start = self.next_gpu_va;
        let span = u64::from(num_descriptors).saturating_mul(64).max(4096);
        self.next_gpu_va = self.next_gpu_va.saturating_add(span);
        self.descriptor_heaps.insert(id, (start, num_descriptors));
        (id, start)
    }

    /// Creates a new `ID3D12GraphicsCommandList`, returning its object ID.
    pub fn create_command_list(&mut self) -> u32 {
        let id = next_handle(&mut self.next_id);
        self.cmd_lists.insert(id, ThinCommandList::new());
        id
    }

    /// Records a [`GpuCmd`] onto command list `id`, or closes and submits when `cmd` is `None`.
    pub fn record_cmd(&mut self, id: u32, cmd: GpuCmd) -> HResult {
        if let Some(list) = self.cmd_lists.get_mut(&id) {
            list.record(cmd);
            S_OK
        } else {
            E_INVALIDARG
        }
    }

    /// Closes, submits command list `id`, and returns the total submitted command count (or `E_INVALIDARG`).
    pub fn execute_command_list(&mut self, id: u32) -> HResult {
        let Some(list) = self.cmd_lists.get_mut(&id) else {
            return E_INVALIDARG;
        };
        let cmds = list.close().to_vec();
        self.submitted.extend(cmds);
        list.reset();
        S_OK
    }
}

/// Drains all submitted GPU commands from `runtime` for execution by `cp-gpu`.
#[must_use]
pub fn drain_submitted_cmds(runtime: &mut D3d12Runtime) -> Vec<GpuCmd> {
    std::mem::take(&mut runtime.submitted)
}
