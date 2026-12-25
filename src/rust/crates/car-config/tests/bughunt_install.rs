//! INST-6: a purge includes recovery history in pre-conversion backups. What the other edition adds is held by a
//! test of its own workspace.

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
            if name.contains("-backup-") {
                // Migration backs up schemas 1..SCHEMA_VERSION, downgrade accepts 3..=5.
                let versions = if source.contains("fn downgrade_open(") {
                    3..=5
                } else {
                    1..=4
                };
                for version in versions {
                    names.push(
                        name.replace("{version}", &version.to_string())
                            .replace("{}", "20240229T235959Z"),
                    );
                }
                continue;
            }
            names.push(name.to_owned());
        }
    }
    for (source, writer, suffix) in [
        (
            include_str!("../../../../../src/setup/rust/install.ps1"),
            "$SignInLeftName = '",
            "",
        ),
        (
            include_str!("../../../../../scripts/bootstrap.ps1"),
            "Join-Path $state '",
            "",
        ),
        (
            include_str!("../../../../gui/WindowJson.cs"),
            "\"config\"), \"",
            "",
        ),
        (
            include_str!("../../../../advanced/gui/AdvancedPage.cs"),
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
    let mut written = written_names();
    written.extend(
        [
            "settings.az09_abc.json.tmp",
            "status.abcd_123.json.tmp",
            "compat-cache.42420.json.tmp",
            "compatibility.abcd0123.json.tmp",
            "selfcheck.12301.json.tmp",
            "failure-seen.abc_1234.tmp",
            "once-words.abcd0123.tmp",
            "power-action.abcd0123.tmp",
            "split-chains.123.tmp",
            "codex-layout.123.tmp",
            "edition-left.123.tmp",
            "advanced-words-cache.123.tmp",
            "settings.unreadable-20261222T101500Z.json",
            "settings.unreadable-20261222T101500Z-99.json",
        ]
        .map(str::to_owned),
    );
    let unrelated = [
        "state.v999-backup-20261345T296199Z.sqlite",
        "state.v999-backup-20261222T101500Z.sqlite",
        "state.v05-backup-20261222T101500Z.sqlite",
        "state.v0-backup-20261222T101500Z.sqlite",
        "state.v5-backup-20260229T101500Z.sqlite",
        "state.v5-backup-19000229T101500Z.sqlite",
        "state.v5-backup-20260431T101500Z.sqlite",
        "state.v5-backup-20261222T240000Z.sqlite",
        "state.v5-backup-20261222T236000Z.sqlite",
        "state.v5-backup-20261222T235960Z.sqlite",
        "strings-cache.0001.tmp",
        "update-unsaved-0.txt",
        "reopen-after-update-9999999999.txt",
        "state.v5-backup-not-mine.sqlite",
        "state.v-backup-20261222T101500Z.sqlite",
        "state.v5-backup-20261222T101500Z.sqlite.bak",
        "update-unsaved-me.txt",
        "strings-cache.mine.tmp",
        "settings.mine.tmp",
        "status.private.json.tmp",
        "selfcheck.01.json.tmp",
        "failure-seen.1.tmp",
        "edition-left.1234notes.tmp",
        "settings.unreadable-draft.json",
        "settings.unreadable-20261222T101500Z-100.json",
        "settings.unreadable-20260229T101500Z.json",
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
        assert!(
            !owned.iter().any(|p| p.ends_with(&format!("\\{name}"))),
            "{name}"
        );
    }
}
