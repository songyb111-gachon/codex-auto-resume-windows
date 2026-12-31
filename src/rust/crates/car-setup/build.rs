include!("../car-bin/window_resource.rs");

/// What Windows would look for beside the program before `main` has said where to look. A program's own static imports are
/// all loaded first, and those DLLs' own imports by the default order whatever /DEPENDENTLOADFLAG says, unless they are
/// KnownDLLs. So everything that is not one is loaded late, once `system32_only` holds (car-platform setup.rs `load_late`).
/// scripts/build/rust_release.py `searched_first` refuses a setup program that imports another one at the start.
const LATE: [&str; 19] = [
    "api-ms-win-appmodel-runtime-l1-1-1.dll",
    "api-ms-win-crt-math-l1-1-0.dll",
    "api-ms-win-shcore-scaling-l1-1-1.dll",
    "bcrypt.dll",
    "bcryptprimitives.dll",
    "crypt32.dll",
    "d2d1.dll",
    "d3d11.dll",
    "dcomp.dll",
    "dwmapi.dll",
    "dwrite.dll",
    "dxgi.dll",
    "icuuc.dll",
    "powrprof.dll",
    "propsys.dll",
    "rstrtmgr.dll",
    "uiautomationcore.dll",
    "wintrust.dll",
    "wtsapi32.dll",
];

fn setting(key: &str) -> Option<String> {
    println!("cargo:rerun-if-env-changed={key}");
    std::env::var(key).ok()
}

fn main() {
    let stem = "car-setup-carrier";
    let mut fields = manifest_fields(std::path::Path::new(
        "../../../../.codex-plugin/plugin.json",
    ));
    let archive = setting("CAR_SETUP_ARCHIVE_PATH");
    let mut filename = format!("{stem}.exe");
    let mut description = format!("{} setup", fields.product);
    if archive.is_some() {
        fields.version = setting("CAR_SETUP_VERSION").expect("setup version");
        fields.numbers = numbers(&fields.version).expect("valid setup version");
        filename = setting("CAR_SETUP_FILENAME").expect("published setup filename");
        let edition = setting("CAR_SETUP_EDITION").expect("setup edition");
        description = format!("{} setup ({edition} edition)", fields.product);
    }
    let mut bytes = window(
        stem,
        &filename,
        &fields,
        &description,
        include_str!("../car-installer/setup.manifest"),
    );
    // A normal workspace build has no ZIP. It must not retain an earlier release's resource.
    if let Some(path) = archive {
        println!("cargo:rerun-if-changed={path}");
        setting("CAR_SETUP_ARCHIVE_SHA256").expect("ZIP digest");
        setting("CAR_SETUP_ARCHIVE_NAME").expect("ZIP basename");
        let data = std::fs::read(&path).expect("read setup ZIP");
        let length = setting("CAR_SETUP_ARCHIVE_LENGTH").expect("ZIP length");
        assert_eq!(data.len().to_string(), length);
        bytes.extend(entry(10, 101, 0x30, &data));
    }
    for dll in LATE {
        println!("cargo:rustc-link-arg-bin={stem}=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bin={stem}=delayimp.lib");
    link(stem, bytes);
}
