//! Xbox Series container and shader archive parsers for `clean-port`.
//!
//! Parses `SGD5` shader archives, `DXBC` containers, `DXIL`
//! headers, `XDAT`/`XBCH` compressed blobs, and `FSSM` native GFX10 records.

pub mod dxbc;
pub mod dxil;
pub mod fssm;
pub mod mapper;
pub mod pe64;
pub mod pe_dirs;
pub mod section;
pub mod sgd5;
pub mod shaderpack;
pub mod xdat;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use fssm::{HwStage, NativeProgram};
pub use mapper::MappedPe64;
pub use pe_dirs::{
    DataDirectory, DelayImportDll, ExportSymbol, LoadConfig, PeDirectories, RuntimeFunction,
    TlsDirectory,
};
pub use pe64::{ImportDll, Pe64Image, PeSection};
pub use sgd5::Sgd5Record;
pub use shaderpack::ShaderPack;
pub use xdat::extract_native_programs;
