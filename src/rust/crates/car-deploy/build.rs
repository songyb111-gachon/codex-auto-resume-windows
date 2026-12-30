//! test_upgrade_handover pins these declarations at their window source
//! locations. Compile only those pure items here until the frozen checks
//! can move with them. No window library or generated vocabulary fork.
use std::{env, fs, path::PathBuf};

fn source(relative: &str) -> String {
    let path = PathBuf::from("..").join(relative);
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn item(source: &str, signature: &str, end: &str) -> String {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("missing {signature}"));
    let rest = &source[start..];
    let length = rest.find(end).expect("complete protocol item") + end.len();
    let text = rest[..length].trim_start_matches("pub ");
    format!("pub(crate) {text}\n")
}

fn main() {
    // Use the exact case-sensitive marker already read by the installer.
    let archive = source("car-installer/src/archive.rs");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("archive_names.rs"),
        item(&archive, "pub const ADVANCED_PACKAGE:", ";"),
    )
    .unwrap();
    let update = source("car-window/src/app/update.rs");
    let reopen = source("car-window/src/reopen.rs");
    let mut out = String::from("use car_platform::paths::sha256_hex;\n");
    for header in [
        "fn name(absolute: &str)",
        "fn file(unsaved: bool, pid: u32)",
    ] {
        out += &item(&update, header, "\n}");
    }
    for header in ["pub const PAGES:", "pub const SECTIONS:"] {
        out += &item(&reopen, header, "];");
    }
    for header in ["pub fn page(", "fn theme(", "pub fn focus(", "fn four("] {
        out += &item(&reopen, header, "\n}");
    }
    let brand = source("car-brand/src/tables_gen.rs");
    let designs = brand
        .lines()
        .find(|l| l.starts_with("pub static DESIGNS:"))
        .expect("designs");
    let words = designs.split('"').skip(1).step_by(2).collect::<Vec<_>>();
    assert!(!words.is_empty());
    out += &format!("pub(crate) const DESIGNS:&[&str]=&{words:?};\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dashboard.rs"),
        out,
    )
    .unwrap();
}
