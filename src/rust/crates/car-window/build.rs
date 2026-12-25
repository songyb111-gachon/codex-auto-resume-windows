include!("../car-bin/window_resource.rs");

fn main() {
    let fields = manifest_fields(std::path::Path::new(
        "../../../../.codex-plugin/plugin.json",
    ));
    let stem = "CodexAutoResumeSettings";
    let bytes = window(
        stem,
        "CodexAutoResumeSettings.exe",
        &fields,
        "Codex Auto Resume settings (Standard edition)",
        include_str!("../car-bin/app.manifest"),
    );
    link(stem, bytes);
}
