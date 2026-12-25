include!("../car-bin/window_resource.rs");

fn main() {
    let fields = manifest_fields(std::path::Path::new(
        "../../../../.codex-plugin/plugin.json",
    ));
    let stem = "CodexAutoResume";
    let bytes = window(
        stem,
        "CodexAutoResume.exe",
        &fields,
        "Codex Auto Resume watcher host",
        include_str!("../car-bin/host.manifest"),
    );
    link(stem, bytes);
}
