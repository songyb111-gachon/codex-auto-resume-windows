//! The setup program carries a manifest that asks for no elevation (BRIDGE.md section 4): Windows' installer detection
//! would otherwise ask for administrator rights for a program whose name says setup.
//!
//! Every program of this crate carries a version resource made from the manifest (Integration 16, seat relsmoke's alpha
//! blocker): the standard workspace's car-bin version_resource.rs, as every shipped program of ours.
use std::path::PathBuf;

include!("../../../../rust/crates/car-bin/version_resource.rs");

fn main() {
    for argument in ["/MANIFEST:EMBED", "/MANIFESTUAC:level='asInvoker'"] {
        println!("cargo:rustc-link-arg-bin=codex-auto-resume-setup={argument}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../../../rust/crates/car-bin/version_resource.rs");
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let fields = manifest_fields(&here.join("../../../../../.codex-plugin/plugin.json"));
    for (program, description) in [
        ("codex-auto-resume", "Codex Auto Resume (advanced edition)"),
        (
            "codex-auto-resume-setup",
            "Codex Auto Resume setup (advanced edition)",
        ),
        (
            "codex-auto-resume-hook",
            "Codex Auto Resume Stop hook launcher",
        ),
        (
            "codex-auto-resume-measure",
            "Codex Auto Resume measuring helper",
        ),
    ] {
        link_version(&fields, Program::Bin(program), description);
    }
}
