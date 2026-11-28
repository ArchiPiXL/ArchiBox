//! Native Linux PE64 guest launcher (`clean-port launch <path-to-exe>`).
//!
//! Zero-`unsafe` orchestration layer over `cp-io` (`LiveImage`, `ThunkTable`, `Win64Teb`/`GsGuard`,
//! `install_clzero_handler`, `VirtualHeap`, `ComObject`) and `cp-hle` (`Win32State`, `HostBridge`).

use cp_hle::{D3d12Interface, HleLibrary, Win32State, Win64Args, dispatch_win32};
use cp_io::{
    ComObject, GsGuard, IoToken, LiveImage, ThunkTable, VirtualHeap, Win64Peb, Win64Teb,
    clzero_trap_count, install_clzero_handler,
};
use cp_pe::Pe64Image;
use std::fs;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct GuestSlot {
    dll: String,
    symbol: String,
}

struct LaunchRuntime {
    heap: VirtualHeap,
    win32: Win32State,
    d3d_device: Box<ComObject>,
}

static IMPORT_SLOTS: OnceLock<Vec<GuestSlot>> = OnceLock::new();
static RUNTIME: Mutex<Option<LaunchRuntime>> = Mutex::new(None);
static CALL_COUNT: AtomicU64 = AtomicU64::new(0);

#[cfg(target_arch = "x86_64")]
extern "sysv64" fn guest_import_dispatch(id: u64, rcx: u64, rdx: u64, r8: u64, r9: u64) -> u64 {
    let call_no = CALL_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    let slot = IMPORT_SLOTS
        .get()
        .and_then(|v| usize::try_from(id).ok().and_then(|i| v.get(i)));
    let (dll, sym) = slot.map_or(("<unknown>", "<unknown>"), |s| {
        (s.dll.as_str(), s.symbol.as_str())
    });
    if call_no <= 60 {
        eprintln!("[GUEST #{call_no:04}] {dll}!{sym}(rcx={rcx:#x}, rdx={rdx:#x}, r8={r8:#x}, r9={r9:#x})");
    }
    let io = IoToken::root();
    let Ok(mut guard) = RUNTIME.lock() else {
        return 0;
    };
    let rt = guard.get_or_insert_with(|| LaunchRuntime {
        heap: VirtualHeap::new(),
        win32: Win32State::new(),
        d3d_device: ComObject::new(D3d12Interface::Device, 1, 0),
    });
    dispatch_live_call(&io, rt, dll, sym, Win64Args { rcx, rdx, r8, r9 })
}

fn dispatch_live_call(
    io: &IoToken,
    rt: &mut LaunchRuntime,
    dll: &str,
    sym: &str,
    args: Win64Args,
) -> u64 {
    match sym {
        "XMemAlloc" | "XMemAllocDefault" | "XMemVirtualAlloc" => {
            rt.heap.alloc(io, args.rcx.max(4096)).unwrap_or(0)
        }
        "VirtualAlloc" => rt.heap.alloc(io, args.rdx.max(4096)).unwrap_or(0),
        "HeapAlloc" => rt.heap.alloc(io, args.r8.max(64)).unwrap_or(0),
        "XMemFree" | "XMemFreeDefault" | "VirtualFree" => u64::from(rt.heap.free(io, args.rcx)),
        "HeapFree" => u64::from(rt.heap.free(io, args.r8)),
        "D3D12XboxCreateDevice" => rt.d3d_device.as_guest_ptr(),
        "GetModuleHandleW" | "GetModuleHandleA" => 0x0001_4000_0000,
        "IsDebuggerPresent" | "GetSystemTimeAsFileTime" | "GetStartupInfoW" => 0,
        _ => {
            if HleLibrary::from_dll_name(dll) == Some(HleLibrary::Win32Core) {
                dispatch_win32(&mut rt.win32, sym, args).unwrap_or(0)
            } else {
                0
            }
        }
    }
}

/// Maps and executes a retail Xbox Series / Win64 PE64 executable natively on Linux x86-64.
pub fn run_launch(path: Option<&str>) -> ExitCode {
    let Some(exe_path) = path else {
        eprintln!("error: missing path to PE64 executable");
        return ExitCode::FAILURE;
    };
    #[cfg(not(target_arch = "x86_64"))]
    {
        eprintln!("error: native PE64 launch requires x86_64 host ({exe_path})");
        return ExitCode::FAILURE;
    }
    #[cfg(target_arch = "x86_64")]
    match launch_x86_64(exe_path) {
        Ok(code) => {
            println!(
                "Guest exited with RAX={code:#x} ({} API calls, {} clzero traps)",
                CALL_COUNT.load(Ordering::Relaxed),
                clzero_trap_count()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("launch failed: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn launch_x86_64(exe_path: &str) -> Result<u64, String> {
    let t0 = Instant::now();
    let raw = fs::read(exe_path).map_err(|e| format!("failed to read {exe_path}: {e}"))?;
    let pe = Pe64Image::parse(&raw).map_err(|e| format!("PE64 parse failed: {e}"))?;

    let mut slots = Vec::new();
    for dll in &pe.imports {
        for sym in &dll.symbols {
            slots.push(GuestSlot {
                dll: dll.name.clone(),
                symbol: sym.clone(),
            });
        }
    }
    println!(
        "ArchiBox Launch: {exe_path}\n  sections={} imports={} DLLs ({} symbols) pdata={} exports={} tls={} load_config={}",
        pe.sections.len(),
        pe.imports.len(),
        slots.len(),
        pe.pdata.len(),
        pe.exports.len(),
        pe.tls.is_some(),
        pe.load_config.is_some(),
    );

    let io = IoToken::root();
    install_clzero_handler(&io).map_err(|e| format!("clzero SIGILL setup failed: {e}"))?;
    let slot_count = slots.len().max(1);
    let _ = IMPORT_SLOTS.set(slots);
    let thunks = ThunkTable::build(&io, slot_count, guest_import_dispatch)
        .map_err(|e| format!("ThunkTable build failed: {e}"))?;

    let mut image = LiveImage::map_rw(&io, &raw, &pe).map_err(|e| format!("LiveImage map failed: {e}"))?;
    let mut next_id = 0usize;
    let patched = image.patch_iat(&pe, |_dll, _sym| {
        let va = thunks.slot_va(next_id).unwrap_or(0);
        next_id += 1;
        va
    });
    image
        .protect_sections(&pe)
        .map_err(|e| format!("W^X mprotect failed: {e}"))?;

    let mut tls_heap = VirtualHeap::new();
    let tls_block = tls_heap.alloc(&io, 65_536).unwrap_or(0);
    let tls_slots = [tls_block];
    let peb = Win64Peb {
        image_base_address: image.base_va(),
        ..Win64Peb::default()
    };
    let mut teb = Win64Teb {
        process_id: 1,
        thread_id: 1,
        ..Win64Teb::default()
    };
    teb.bind_pointers(&peb, &tls_slots);
    let _gs = GsGuard::install(&io, &teb).map_err(|e| format!("GS TEB install failed: {e}"))?;

    println!(
        "  mapped base={:#x} entry={:#x} relocs={} iat_patched={} in {:.2} ms — jumping to guest entry!",
        image.base_va(),
        image.entry_va(),
        image.relocs_applied(),
        patched,
        t0.elapsed().as_secs_f64() * 1000.0,
    );
    image
        .call_entry_win64_u64(&io, 0)
        .map_err(|e| format!("guest entry call failed: {e}"))
}
