//! Pure PE64 DLL import routing (`ArchiBox HLE` vs `Proton/Win32` vs `MissingXbox`).

use crate::HleLibrary;

const WIN32_STEMS: &[&str] = &[
    "kernel32",
    "kernelbase",
    "ntdll",
    "ucrtbase",
    "ws2_32",
    "winhttp",
    "bcrypt",
    "crypt32",
    "advapi32",
    "user32",
    "ole32",
    "rpcrt4",
    "shell32",
    "shlwapi",
    "mmdevapi",
    "winmm",
    "dbghelp",
    "version",
    "iphlpapi",
    "secur32",
    "imm32",
    "gdi32",
    "combase",
    "oleaut32",
    "mfplat",
    "mfreadwrite",
    "gameinput",
];

/// Resolution target for an imported guest DLL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportRoute {
    /// Intercepted natively by an `ArchiBox` HLE module.
    Hle(HleLibrary),
    /// Standard Windows / UCRT / API-set DLL supplied by Wine/Proton.
    ProtonWin32,
    /// Console-specific DLL that still needs an `ArchiBox` HLE stub.
    MissingXbox,
}

/// Classifies a guest DLL filename into its host resolution route.
#[must_use]
pub fn classify_dll_route(dll_name: &str) -> ImportRoute {
    if let Some(lib) = HleLibrary::from_dll_name(dll_name) {
        return ImportRoute::Hle(lib);
    }
    let lower = dll_name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".dll").unwrap_or(&lower);
    if is_proton_win32(stem) {
        ImportRoute::ProtonWin32
    } else {
        ImportRoute::MissingXbox
    }
}

fn is_proton_win32(stem: &str) -> bool {
    stem.starts_with("api-ms-win-")
        || stem.starts_with("ext-ms-win-")
        || stem.starts_with("vcruntime")
        || stem.starts_with("msvcp")
        || stem.starts_with("xaudio2")
        || WIN32_STEMS.contains(&stem)
}
