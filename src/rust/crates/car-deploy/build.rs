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

/// Code that can fail says where it stands, and a file included as it is stands in this build's own folder: that path
/// went into the setup program and the Dashboard whenever the optimiser kept one such place, so two builds of one source
/// differed. What a macro brings stands where the macro is called, in the source (tests/made_code.rs).
fn as_macro(name: &str, items: &str) -> String {
    assert!(!items.contains('$'), "{name}: a macro reads $ as its own");
    format!("macro_rules! {name} {{\n() => {{\n{items}}};\n}}\n")
}

fn main() {
    // The core and the kept uninstaller must accept exactly the same
    // generated names, including counter overflows and calendar dates.
    // As with the Dashboard protocol below, use only the pure predicates.
    let paths = source("car-config/src/paths.rs");
    let left = source("car-bin/src/left.rs");
    let mut purge = String::new();
    for name in [
        "fn utc_stamp(",
        "fn backup(",
        "fn pid(",
        "pub fn settings_backup(",
        "fn temporary_or_aside(",
        "fn log_name(",
    ] {
        purge += &item(&paths, name, "\n}");
    }
    for name in [
        "fn named(",
        "fn interruption_id(",
        "fn temporary(",
        "fn beside_the_state(",
        "fn a_request(",
    ] {
        purge += &item(&left, name, "\n}");
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("purge.rs"),
        as_macro("purge", &purge),
    )
    .unwrap();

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
        as_macro("dashboard", &out),
    )
    .unwrap();
}
