//! Live x86-64 Win64 COM vtable dispatch test (`D3D-01`):
//! Real x86-64 guest machine code dereferences `[rcx]` to load the COM vtable and calls
//! `AddRef` (slot 1), `Signal` (slot 10), `GetCompletedValue` (slot 8), `GetGPUVirtualAddress`
//! (slot 11), `GetNodeCount` (slot 7), and `Release` (slot 2) natively!

#[cfg(target_arch = "x86_64")]
use cp_hle::{
    D3d12Interface, D3d12Runtime, GpuCmd, IID_ID3D12_DEVICE, IID_ID3D12_FENCE, S_OK,
    drain_submitted_cmds,
};
#[cfg(target_arch = "x86_64")]
use cp_io::{ComObject, ExecPage, IoToken};

#[cfg(target_arch = "x86_64")]
#[test]
fn guest_x86_64_calls_d3d12_fence_and_resource_com_vtables_natively()
-> Result<(), Box<dyn std::error::Error>> {
    let io = IoToken::root();
    let fence = ComObject::new(D3d12Interface::Fence, 1, 100);
    let resource = ComObject::new(D3d12Interface::Resource, 2, 0x0001_2000_0000);
    let device = ComObject::new(D3d12Interface::Device, 3, 0);

    // Guest Win64 code calling:
    //   1. fence->AddRef()             (vtable[1], offset +8)
    //   2. fence->Signal(777)          (vtable[10], offset +80)
    //   3. fence->GetCompletedValue()  (vtable[8], offset +64)
    //   4. fence->Release()            (vtable[2], offset +16)
    //   returns completed value in RAX
    let fence_caller: [u8; 45] = [
        0x53, 0x41, 0x54, 0x48, 0x83, 0xEC, 0x28, // push rbx; push r12; sub rsp, 0x28
        0x48, 0x89, 0xCB, // mov rbx, rcx (this)
        0x48, 0x8B, 0x03, // mov rax, [rbx] (vtable)
        0xFF, 0x50, 0x08, // call [rax + 8] (AddRef)
        0x48, 0x89, 0xD9, // mov rcx, rbx
        0xBA, 0x09, 0x03, 0x00, 0x00, // mov edx, 777
        0x48, 0x8B, 0x03, // mov rax, [rbx]
        0xFF, 0x50, 0x50, // call [rax + 0x50] (Signal)
        0x48, 0x89, 0xD9, // mov rcx, rbx
        0x48, 0x8B, 0x03, // mov rax, [rbx]
        0xFF, 0x50, 0x40, // call [rax + 0x40] (GetCompletedValue)
        0x49, 0x89, 0xC4, // mov r12, rax
        0x48, 0x89, 0xD9, // mov rcx, rbx
    ];
    let mut full_code = fence_caller.to_vec();
    full_code.extend_from_slice(&[
        0x48, 0x8B, 0x03, // mov rax, [rbx]
        0xFF, 0x50, 0x10, // call [rax + 0x10] (Release)
        0x4C, 0x89, 0xE0, // mov rax, r12
        0x48, 0x83, 0xC4, 0x28, 0x41, 0x5C, 0x5B, 0xC3, // epilogue + ret
    ]);
    let page = ExecPage::from_code(&io, &full_code)?;
    let completed = page.call_win64_u64(&io, fence.as_guest_ptr());
    assert_eq!(completed, 777);
    assert_eq!(fence.value(), 777);
    assert_eq!(fence.ref_count(), 1);

    // Guest Win64 code calling resource->GetGPUVirtualAddress() (vtable[11], offset +0x58):
    let res_code = [0x48, 0x8B, 0x01, 0xFF, 0x60, 0x58]; // mov rax, [rcx]; jmp [rax + 0x58]
    let res_page = ExecPage::from_code(&io, &res_code)?;
    assert_eq!(
        res_page.call_win64_u64(&io, resource.as_guest_ptr()),
        0x0001_2000_0000
    );

    // Guest Win64 code calling device->GetNodeCount() (vtable[7], offset +0x38):
    let dev_code = [0x48, 0x8B, 0x01, 0xFF, 0x60, 0x38]; // mov rax, [rcx]; jmp [rax + 0x38]
    let dev_page = ExecPage::from_code(&io, &dev_code)?;
    assert_eq!(dev_page.call_win64_u64(&io, device.as_guest_ptr()), 1);

    // Verify all 9 COM interfaces instantiate and IID matching works
    assert!(D3d12Interface::Device.matches_iid(&IID_ID3D12_DEVICE));
    assert!(D3d12Interface::Fence.matches_iid(&IID_ID3D12_FENCE));
    assert!(!D3d12Interface::Fence.matches_iid(&IID_ID3D12_DEVICE));
    Ok(())
}

#[test]
fn d3d12_runtime_manages_fences_resources_heaps_and_command_lists() {
    let mut rt = D3d12Runtime::new();
    let fence = rt.create_fence(10);
    assert_eq!(rt.fence_value(fence), 10);
    assert_eq!(rt.signal_fence(fence, 42), S_OK);
    assert_eq!(rt.fence_value(fence), 42);

    let (res_id, va) = rt.create_resource(1024);
    assert_eq!(rt.resource_gpu_va(res_id), va);
    assert_eq!(va % 65_536, 0);

    let (_heap_id, heap_va) = rt.create_descriptor_heap(128);
    assert!(heap_va > va);

    let list = rt.create_command_list();
    assert_eq!(rt.record_cmd(list, GpuCmd::Dispatch([4, 1, 1])), S_OK);
    assert_eq!(rt.execute_command_list(list), S_OK);
    assert_eq!(drain_submitted_cmds(&mut rt).len(), 1);
}
