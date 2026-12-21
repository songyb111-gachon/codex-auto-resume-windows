//! The setup program carries a manifest that asks for no elevation (BRIDGE.md section 4): Windows' installer detection
//! would otherwise ask for administrator rights for a program whose name says setup.
//!
//! Every program of this crate that ships carries a version resource made from the manifest, as v0.6.26's C# programs
//! did (build/make_gui.ps1's Get-VersionInfoSource; the tag's tests/test_reproducible.py VersionResourceTests): the
//! core, the setup program, the MCP launcher (seat gate2twin's, first) and the link program (Integration 16, seat
//! relsmoke's alpha blocker). The writer is version_resource.rs, shared with car-host, car-legacy and the other
//! edition's crates; read back from the built programs by tests/mcp_launcher_image.rs and, through Windows' own reader,
//! tests/test_rust_version_resources.py, tests/test_rust_launcher_twins.py and build/rust_smoke_archive.py.
use std::path::PathBuf;

include!("version_resource.rs");

fn main() {
    for argument in ["/MANIFEST:EMBED", "/MANIFESTUAC:level='asInvoker'"] {
        println!("cargo:rustc-link-arg-bin=codex-auto-resume-setup={argument}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=version_resource.rs");
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let fields = manifest_fields(&here.join("../../../../.codex-plugin/plugin.json"));
    for (program, description) in PROGRAMS {
        link_version(&fields, Program::Bin(program), description);
    }
}

/// Each shipped program of this crate and its description (the proof program `car-core-proof` is never shipped).
const PROGRAMS: [(&str, &str); 4] = [
    ("codex-auto-resume", "Codex Auto Resume (standard edition)"),
    (
        "codex-auto-resume-setup",
        "Codex Auto Resume setup (standard edition)",
    ),
    ("codex-auto-resume-mcp", "Codex Auto Resume MCP launcher"),
    ("codex-auto-resume-link", "Codex Auto Resume link handler"),
];
