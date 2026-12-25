include!("../../../../rust/crates/car-bin/window_resource.rs");

fn main() {
    let fields = manifest_fields(std::path::Path::new(
        "../../../../../.codex-plugin/plugin.json",
    ));
    let stem = "CodexAutoResumeSettingsAdvanced";
    let bytes = window(
        stem,
        "CodexAutoResumeSettings.exe",
        &fields,
        "Codex Auto Resume settings (Advanced edition)",
        include_str!("../../../../rust/crates/car-bin/app.manifest"),
    );
    link(stem, bytes);
}
