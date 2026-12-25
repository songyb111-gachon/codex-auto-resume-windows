include!("../car-bin/window_resource.rs");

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
        include_str!("setup.manifest"),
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
    link(stem, bytes);
}
