//! Pure zero-`unsafe` Win64 ABI argument marshaling and Win32 core HLE state (`HLE-01` / `HLE-02`).

const MAX_TLS_SLOTS: usize = 64;
const TLS_OUT_OF_INDEXES: u64 = 0xFFFF_FFFF;

/// First four integer/pointer arguments passed in the x86-64 Win64 ABI (`rcx, rdx, r8, r9`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Win64Args {
    /// First argument register (`RCX`).
    pub rcx: u64,
    /// Second argument register (`RDX`).
    pub rdx: u64,
    /// Third argument register (`R8`).
    pub r8: u64,
    /// Fourth argument register (`R9`).
    pub r9: u64,
}

/// Pure per-process/per-thread Win32 core state for `kernel32` / `api-ms-win-core-*` HLE.
#[derive(Debug)]
pub struct Win32State {
    last_error: u32,
    thread_id: u64,
    process_heap: u64,
    qpc_ticks: u64,
    tls_in_use: [bool; MAX_TLS_SLOTS],
    tls_values: [u64; MAX_TLS_SLOTS],
}

impl Default for Win32State {
    fn default() -> Self {
        Self::new()
    }
}

impl Win32State {
    /// Creates a fresh Win32 core state with default thread ID `1` and process heap handle `0x1000`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_error: 0,
            thread_id: 1,
            process_heap: 0x1000,
            qpc_ticks: 10_000,
            tls_in_use: [false; MAX_TLS_SLOTS],
            tls_values: [0; MAX_TLS_SLOTS],
        }
    }

    /// Returns the current Win32 `LastError` code.
    #[must_use]
    pub const fn last_error(&self) -> u32 {
        self.last_error
    }

    /// Allocates the lowest unused TLS index (`0..64`), or `TLS_OUT_OF_INDEXES`.
    pub fn tls_alloc(&mut self) -> u64 {
        for (idx, used) in self.tls_in_use.iter_mut().enumerate() {
            if !*used {
                *used = true;
                self.tls_values[idx] = 0;
                return idx as u64;
            }
        }
        TLS_OUT_OF_INDEXES
    }

    /// Frees a previously allocated TLS index, returning `1` on success or `0` on invalid index.
    pub fn tls_free(&mut self, idx: u64) -> u64 {
        let Ok(slot) = usize::try_from(idx) else {
            return 0;
        };
        if let Some(used) = self.tls_in_use.get_mut(slot)
            && *used
        {
            *used = false;
            self.tls_values[slot] = 0;
            return 1;
        }
        0
    }

    /// Reads the TLS slot value for `idx`, or `0` if invalid/unused.
    #[must_use]
    pub fn tls_get(&self, idx: u64) -> u64 {
        let Ok(slot) = usize::try_from(idx) else {
            return 0;
        };
        if self.tls_in_use.get(slot).copied().unwrap_or(false) {
            self.tls_values[slot]
        } else {
            0
        }
    }

    /// Writes `val` to TLS slot `idx`, returning `1` on success or `0` if invalid/unused.
    pub fn tls_set(&mut self, idx: u64, val: u64) -> u64 {
        let Ok(slot) = usize::try_from(idx) else {
            return 0;
        };
        if self.tls_in_use.get(slot).copied().unwrap_or(false) {
            self.tls_values[slot] = val;
            1
        } else {
            0
        }
    }
}

fn dispatch_win32_tls(state: &mut Win32State, symbol: &str, args: Win64Args) -> Option<u64> {
    match symbol {
        "TlsAlloc" => Some(state.tls_alloc()),
        "TlsFree" => Some(state.tls_free(args.rcx)),
        "TlsGetValue" => Some(state.tls_get(args.rcx)),
        "TlsSetValue" => Some(state.tls_set(args.rcx, args.rdx)),
        _ => None,
    }
}

/// Dispatches core Win32 (`kernel32.dll` / `kernelbase.dll` / `api-ms-win-core-*`) imports.
///
/// # Errors
/// Returns an error string if the symbol is not implemented in `Win32Core`.
pub fn dispatch_win32(
    state: &mut Win32State,
    symbol: &str,
    args: Win64Args,
) -> Result<u64, String> {
    if let Some(val) = dispatch_win32_tls(state, symbol, args) {
        return Ok(val);
    }
    match symbol {
        "GetLastError" => Ok(u64::from(state.last_error)),
        "SetLastError" => {
            state.last_error = u32::try_from(args.rcx & 0xFFFF_FFFF).unwrap_or(0);
            Ok(0)
        }
        "GetCurrentThreadId" => Ok(state.thread_id),
        "GetCurrentProcess" => Ok(u64::MAX),
        "GetProcessHeap" => Ok(state.process_heap),
        "QueryPerformanceCounter" | "GetTickCount64" => {
            state.qpc_ticks = state.qpc_ticks.saturating_add(1);
            Ok(state.qpc_ticks)
        }
        "GetCurrentProcessId"
        | "QueryPerformanceFrequency"
        | "InitializeCriticalSection"
        | "InitializeCriticalSectionAndSpinCount"
        | "EnterCriticalSection"
        | "LeaveCriticalSection"
        | "DeleteCriticalSection" => Ok(1),
        _ => Err(format!("unhandled Win32Core symbol: {symbol}")),
    }
}

/// Returns `true` if `stem` (lowercase, without `.dll`) belongs to Win32 / Wine core DLLs.
#[must_use]
pub fn is_win32_core_dll(stem: &str) -> bool {
    matches!(
        stem,
        "kernel32"
            | "kernelbase"
            | "ntdll"
            | "user32"
            | "advapi32"
            | "ole32"
            | "ucrtbase"
            | "vcruntime140"
            | "msvcp140"
            | "ws2_32"
            | "bcrypt"
            | "crypt32"
    ) || stem.starts_with("api-ms-win-")
        || stem.starts_with("ext-ms-win-")
}
