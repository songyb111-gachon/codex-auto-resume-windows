//! INST-6: a purge includes recovery history in pre-conversion backups.

use std::path::Path;
use std::sync::Arc;

use car_config::Links;
use car_config::paths::{OWNER_MARKER, Os, Paths};

#[derive(Debug)]
struct NoLinks;

impl Links for NoLinks {
    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }
}

// Use the writers' literals, not a second copy of the purge list. In particular,
// every new file field constructed by Paths::new is exercised automatically.
fn written_names() -> Vec<String> {
    let mut names: Vec<String> = include_str!("../src/paths.rs")
        .lines()
        .filter_map(|line| line.split_once("under(&state_dir, \""))
        .map(|(_, tail)| tail.split('"').next().unwrap().to_owned())
        .filter(|name| name != "advanced")
        .collect();
    for source in [
        include_str!("../../car-store/src/session.rs"),
        include_str!("../../car-store/src/downgrade.rs"),
    ] {
        for line in source
            .lines()
            .filter(|l| l.contains("state_dir.join(\"") || l.contains("-backup-"))
        {
            let name = line.split('"').nth(1).unwrap();
            names.push(
                name.replace("{version}", "5")
                    .replace("{}", "20261222T101500Z"),
            );
        }
    }
    for (source, writer, suffix) in [
        (
            include_str!("../../../../build/rust_install/install.ps1"),
            "$SignInLeftName = '",
            "",
        ),
        (
            include_str!("../../../../scripts/bootstrap.ps1"),
            "Join-Path $state '",
            "",
        ),
        (
            include_str!("../../../../gui/WindowJson.cs"),
            "\"config\"), \"",
            "",
        ),
        (
            include_str!("../../../../gui/WindowJson.cs"),
            "\"strings-cache.",
            "123.tmp",
        ),
        (
            include_str!("../../../../gui/WindowReopen.cs"),
            "return \"",
            "123.txt",
        ),
        (
            include_str!("../../../../advanced/rust/crates/car-adv/src/compatdata.rs"),
            ": &str = \"compat-advanced.",
            "",
        ),
    ] {
        let mut count = 0;
        for line in source.lines() {
            if let Some((_, tail)) = line.split_once(writer) {
                let name = tail.split(['"', '\'']).next().unwrap();
                if !suffix.is_empty() && !line.contains("ToString(CultureInfo.InvariantCulture)") {
                    continue;
                }
                let prefix = writer
                    .rsplit('"')
                    .next()
                    .filter(|_| writer.contains('"'))
                    .unwrap_or("");
                names.push(format!("{prefix}{name}{suffix}"));
                count += 1;
            }
        }
        assert!(count > 0, "missing writer: {writer}");
    }
    names
}

#[test]
fn a_purge_names_every_file_this_product_writes_in_config() {
    let scratch = std::env::temp_dir().join(format!("car-bughunt-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let config = scratch.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let env = |name: &str| (name == "USERPROFILE").then(|| "C:\\Users\\ExampleUser".to_owned());
    let os = Os::here(false, Arc::new(NoLinks));
    let paths = Paths::new(scratch.to_str(), "C:\\root", &env, os).unwrap();
    std::fs::write(config.join(OWNER_MARKER), "marker").unwrap();
    let written = written_names();
    let unrelated = [
        "state.v5-backup-not-mine.sqlite",
        "state.v-backup-20261222T101500Z.sqlite",
        "state.v5-backup-20261222T101500Z.sqlite.bak",
        "update-unsaved-me.txt",
        "strings-cache.mine.tmp",
    ];
    for name in written.iter().map(String::as_str).chain(unrelated) {
        std::fs::write(config.join(name), "synthetic").unwrap();
    }
    let owned = paths.owned_state_files();
    let left: Vec<String> = written
        .into_iter()
        .filter(|name| {
            !owned
                .iter()
                .any(|path| path.ends_with(&format!("\\{name}")))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(left.is_empty(), "left behind by a purge: {left:?}");
    for name in unrelated {
        assert!(!owned.iter().any(|p| p.ends_with(&format!("\\{name}"))));
    }
}
