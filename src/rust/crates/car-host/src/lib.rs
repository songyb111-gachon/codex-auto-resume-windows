//! car-host: `car_core.dll`, the core the C# watcher host `CodexAutoResume.exe` loads.
//!
//! The contracts only. [`abi`] holds the six exports, the closed event and action tables and
//! the panic rule, answering on an empty core; Rust fills the bodies over car-watcher.

pub mod abi;

// The standard edition's six exports (feature `exports`, on by default). The other edition's host crate turns the
// feature off and makes the same six over its own plug, so the two never meet in one DLL.
#[cfg(feature = "exports")]
export_core!(car_watcher::api::null);
