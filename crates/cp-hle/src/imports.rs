//! Per-DLL Xbox Series HLE import dispatchers (`xmem`, `d3d12_xs`, `xg_xs`, `xgameruntime`, `dstorage`).

use crate::{GpuCmd, HleLibrary, ThinCommandList, XMemArena};

const D3D12_DEVICE_HANDLE: u64 = 0x1200_0001;
const XG_COMPUTER_HANDLE: u64 = 0x1600_0001;
const XG_TILE_MODE_64KB_S: u64 = 9;

pub(crate) fn dispatch_xmem(
    arena: &mut XMemArena,
    symbol: &str,
    arg: u64,
) -> Result<u64, String> {
    match symbol {
        "XMemAlloc"
        | "XMemAllocDefault"
        | "XMemVirtualAlloc"
        | "XMemAllocatePhysicalPages" => arena
            .alloc(arg)
            .map(|r| r.start)
            .ok_or_else(|| format!("{symbol} out of memory for {arg} bytes")),
        "XMemFree" | "XMemFreeDefault" | "XMemFreePhysicalPages" => Ok(1),
        "XMemMapPhysicalPages"
        | "XMemMapPhysicalPagesScatter"
        | "XMemTransferMemory"
        | "XMemGetWorkingSetStatistics"
        | "XMemIsToolsMemAvailable" => Ok(0),
        _ => Err(format!("unimplemented HLE import {:?}::{symbol}", HleLibrary::XMem)),
    }
}

pub(crate) fn dispatch_d3d12_xs(
    cmdlist: &mut ThinCommandList,
    frame_index: &mut u64,
    symbol: &str,
    arg: u64,
) -> Result<u64, String> {
    match symbol {
        "D3D12XboxCreateDevice" => Ok(D3D12_DEVICE_HANDLE),
        "D3D12ConfigureVirtualMemoryX" | "D3D12SerializeVersionedRootSignature" => Ok(0),
        "DispatchMesh" => {
            *frame_index += 1;
            let x = u32::try_from(arg.max(1)).unwrap_or(1);
            cmdlist.record(GpuCmd::DispatchMesh([x, 1, 1]));
            Ok(*frame_index)
        }
        _ => Err(format!(
            "unimplemented HLE import {:?}::{symbol}",
            HleLibrary::D3d12Xs
        )),
    }
}

pub(crate) fn dispatch_xg_xs(symbol: &str, arg: u64) -> Result<u64, String> {
    match symbol {
        "XGCreateTextureComputer" => Ok(XG_COMPUTER_HANDLE),
        "XGSuggestSwizzleMode" => Ok(XG_TILE_MODE_64KB_S),
        "Compute64KbAlignedSize" => Ok(arg.max(1).div_ceil(65_536) * 65_536),
        _ => Err(format!("unimplemented HLE import {:?}::{symbol}", HleLibrary::XgXs)),
    }
}

pub(crate) fn dispatch_runtime(lib: HleLibrary, symbol: &str) -> Result<u64, String> {
    match (lib, symbol) {
        (HleLibrary::XGameRuntime, "XGameRuntimeInitialize") => Ok(0),
        (HleLibrary::DStorage, "DStorageCreateQueue") => Ok(1),
        (
            HleLibrary::XboxBvh
            | HleLibrary::ConsoleAudio
            | HleLibrary::GdkHttp
            | HleLibrary::Upscaler
            | HleLibrary::PlatformExt,
            sym,
        ) => Ok(dispatch_ext_stub(lib, sym)),
        _ => Err(format!("unimplemented HLE import {lib:?}::{symbol}")),
    }
}

fn dispatch_ext_stub(lib: HleLibrary, symbol: &str) -> u64 {
    let lower = symbol.to_ascii_lowercase();
    if lower.contains("create") || lower.contains("open") || lower.contains("alloc") {
        let tag = match lib {
            HleLibrary::XboxBvh => 0xB000_0001,
            HleLibrary::ConsoleAudio => 0xA000_0001,
            HleLibrary::GdkHttp => 0xC000_0001,
            HleLibrary::Upscaler => 0xF000_0001,
            _ => 0xE000_0001,
        };
        return tag;
    }
    0
}
