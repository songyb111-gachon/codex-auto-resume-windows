use super::*;
use crate::records::journal::Tree;
use crate::records::pick::{PICK, Pick};
const DB: &str = r"home\config\state.sqlite";
const BACK: &str = r"home\config\state.v5-backup-20261212T121212Z.sqlite";
pub(super) fn state(form: u8, change: u8) -> [u8; 72] {
    let mut bytes = [0; 72];
    bytes[..15].copy_from_slice(b"SQLite format 3");
    bytes[18..20].copy_from_slice(&[1, 1]);
    bytes[63] = form;
    bytes[27] = change;
    bytes
}

fn history(s: &Scratch, mode: &str) -> (Vec<u8>, Vec<u8>) {
    let config = s.path("source");
    fs::create_dir(&config).unwrap();
    let db_path = config.join("state.sqlite");
    let db = car_store::session::connect(&db_path).unwrap();
    car_store::schema::create_schema(&db).unwrap();
    db.execute_batch(
        "INSERT INTO threads(thread_id,enabled) VALUES ('12345678-1234-4234-8234-123456789abc',1)",
    )
    .unwrap();
    drop(db);
    let backup = fs::read(&db_path).unwrap();
    car_store::downgrade::downgrade_state(&config, 4, &worker::Plain).unwrap();
    let mut current = fs::read(&db_path).unwrap();
    assert!(car_store::pick::readable(&db_path, 4));
    let count = u32::from_be_bytes(current[24..28].try_into().unwrap());
    let change = count.wrapping_sub(if mode == "changed" { 2 } else { 1 });
    let pick = Pick::new("1.1.0", true, vec![], Some((5, change))).unwrap();
    s.put(&format!(r"home\{PICK}"), pick.bytes().unwrap());
    if mode == "newer" {
        current[63] = 7;
    }
    s.put(DB, &current);
    s.put(BACK, &backup);
    (current, backup)
}

#[test]
fn interrupted_pick_rechecks_counter_and_writers() {
    for mode in [
        "original", "changed", "busy", "unknown", "newer", "foreign", "cut",
    ] {
        let s = seed(false);
        let (before, backup) = if mode == "foreign" {
            // Keep the original collision case with two header-only files.
            let pick = Pick::new("1.1.0", true, vec![], Some((5, 10))).unwrap();
            s.put(&format!(r"home\{PICK}"), pick.bytes().unwrap());
            s.put(BACK, state(5, 10));
            s.put(DB, state(4, 11));
            (state(4, 11).to_vec(), state(5, 10).to_vec())
        } else {
            history(&s, mode)
        };
        let temp = format!("{DB}.writing");
        if mode == "foreign" {
            s.put(&temp, b"foreign");
        }
        if mode == "cut" {
            s.put(&temp, &backup[..100]);
        }
        if mode == "busy" {
            s.put(&format!("{DB}-wal"), "held");
        }
        let mut case = Case {
            recover: true,
            running: if mode == "unknown" { 2 } else { 1 },
            ..Default::default()
        };
        let answer = case.run_install(&s, &[], false);
        assert!(answer.is_err());
        if mode == "foreign" {
            assert_eq!(fs::read(s.path(&temp)).unwrap(), b"foreign");
        }
        assert_eq!(
            case.restored,
            matches!(mode, "original" | "changed" | "cut"),
            "{mode} {answer:?}"
        );
        assert_eq!(
            fs::read(s.path(DB)).unwrap(),
            if matches!(mode, "original" | "cut") {
                backup.clone()
            } else {
                before.to_vec()
            }
        );
        assert_eq!(mapped(&s, "home", PICK).exists(), !case.restored);
        assert_eq!(fs::read(s.path(BACK)).unwrap(), backup);
    }
}

#[test]
fn interrupted_journal_restores_the_two_originals() {
    for partial in [true, false] {
        let s = seed(false);
        let plan = Journal::new(
            Stamp::parse("20260101121314").unwrap(),
            &[Tree::App, Tree::Runtime],
            WHEN,
            false,
        )
        .unwrap();
        s.put(
            &format!(r"home\{JOURNAL}"),
            plan.bytes(s.path("home").to_str().unwrap()).unwrap(),
        );
        for tree in plan.trees() {
            fs::rename(
                mapped(&s, "home", tree.name()),
                mapped(&s, "home", &plan.aside(*tree)),
            )
            .unwrap();
        }
        if partial {
            s.put(&format!(r"home\{}", records::TAG), "");
            s.put(r"home\app\personal", "unrelated");
        }
        let case = super::recover::recovered(&s, false);
        assert!(case.restored);
        if partial {
            let mut later = scenario(false);
            later.problem = "later";
            later.run_install(&s, ARGS, false).unwrap();
            // The half-copied tree goes with the next installation, as today's installer lets it go.
            assert_eq!(super::recover::leftovers(&s), [""; 0]);
        }
    }
}

/// Each state in which a released installer can lose power, or stop, between its
/// journal and the end of its own put-back.
#[test]
fn a_released_installers_journal_never_blocks_an_installation() {
    let stamp = "20251231121314";
    // copied, app, runtime. Each tree: in place, aside, both, or new aside.
    let states = [
        (false, "here", "here"),
        (false, "aside", "here"),
        (false, "aside", "aside"),
        (false, "both", "aside"),
        (false, "both", "both"),
        (false, "here", "aside"),
        (false, "here", "both"),
        (false, "both", "here"),
        (true, "both", "both"),
        (true, "aside", "both"),
        (true, "aside", "aside"),
        (true, "here", "aside"),
        (true, "here", "here"),
        (false, "aside", "none"),
        (false, "both", "none"),
        (false, "none", "aside"),
        (true, "both", "new"),
    ];
    for (copied, app, runtime) in states {
        for (copies, python) in [(false, false), (true, false), (true, true)] {
            // The root files are replaced only after the copy.
            if copies && !copied || python && runtime == "new" {
                continue;
            }
            let what = format!("{copied} {app} {runtime} {copies} {python}");
            let s = seed(false);
            if python {
                fs::remove_file(mapped(&s, "home", REQUIRED[0])).unwrap();
            }
            let both = [(Tree::App, app), (Tree::Runtime, runtime)];
            let trees: Vec<_> = both
                .iter()
                .filter(|(_, at)| !matches!(*at, "none" | "new"))
                .map(|(tree, _)| *tree)
                .collect();
            let plan = Journal::new(Stamp::parse(stamp).unwrap(), &trees, WHEN, copied).unwrap();
            for (tree, at) in both {
                let path = mapped(&s, "home", tree.name());
                match at {
                    "aside" | "both" => {
                        fs::rename(&path, mapped(&s, "home", &plan.aside(tree))).unwrap();
                    }
                    "none" | "new" => fs::remove_dir_all(&path).unwrap(),
                    _ => {}
                }
                if matches!(at, "both" | "new") {
                    if copied {
                        copy_tree(&s.path("payload").join(tree.name()), &path);
                    } else if tree == Tree::App {
                        s.put(&format!(r"home\{}", records::TAG), "");
                    } else {
                        fs::create_dir(&path).unwrap();
                    }
                }
            }
            // Restored from a backup, or under a folder of another name.
            let root = if app == "aside" {
                r"C:\elsewhere\.codex-auto-resume".to_owned()
            } else {
                s.path("home").to_str().unwrap().to_owned()
            };
            s.put(&format!(r"home\{JOURNAL}"), plan.bytes(&root).unwrap());
            s.put(
                &format!(r"home\{}", records::PENDING),
                "advanced running off 1.1.0",
            );
            if python {
                let saved = format!(r"home\{}\advanced.sqlite", records::backup::SETTINGS_BACKUP);
                s.put(&saved, b"history");
            }
            if copies {
                for root in [REQUIRED[4], REQUIRED[5]] {
                    let path = mapped(&s, "home", root);
                    fs::rename(
                        &path,
                        path.with_extension(format!(
                            "{}.migrating",
                            path.extension().unwrap().to_string_lossy()
                        )),
                    )
                    .unwrap();
                    s.put(&format!(r"home\{root}"), b"content");
                }
            }
            let mut case = Case {
                recover: true,
                running: 1,
                ..Default::default()
            };
            let first = case.run_install(&s, ARGS, false);
            assert!(
                first.is_ok() || case.restored,
                "{what} {first:?} {:?}",
                case.lines
            );
            assert!(!mapped(&s, "home", JOURNAL).exists(), "{what}");
            assert_eq!(fs::read(settings_db(&s)).unwrap(), b"history", "{what}");
            // No program runs from them here, so nothing is left for a later sweep.
            let left = super::recover::leftovers(&s);
            assert!(
                !left
                    .iter()
                    .any(|name| name.contains(".exe.old-") || name.contains(".ico.old-")),
                "{what} {left:?}"
            );
            if case.restored && !python {
                super::recover::consistent(&s, false, true);
            }
            let mut case = Case {
                recover: true,
                running: 1,
                problem: "later",
                ..Default::default()
            };
            let again = case.run_install(&s, ARGS, false);
            assert!(again.is_ok(), "{what} {again:?} {:?}", case.lines);
            assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
            assert_eq!(fs::read(s.path(r"home\config\keep")).unwrap(), b"data");
        }
    }
}

/// v0.6.30 named the trees of a cut that it put back `-new`, and a run after that left them. One run over its finished copy
/// takes them, the version that was replaced and its own half-made trees.
#[test]
fn a_run_over_a_released_installers_finished_copy_leaves_no_tree_behind() {
    let s = seed(false);
    let plan = Journal::new(
        Stamp::parse("20251231121314").unwrap(),
        &[Tree::App, Tree::Runtime],
        WHEN,
        true,
    )
    .unwrap();
    for tree in [Tree::App, Tree::Runtime] {
        let path = mapped(&s, "home", tree.name());
        for earlier in ["20251231121314", "20251230121314"] {
            let name = format!(r"home\{}.old-{earlier}-new\half", tree.name());
            s.put(&name, b"made");
        }
        fs::rename(&path, mapped(&s, "home", &plan.aside(tree))).unwrap();
        copy_tree(&s.path("payload").join(tree.name()), &path);
    }
    let here = s.path("home");
    s.put(
        &format!(r"home\{JOURNAL}"),
        plan.bytes(here.to_str().unwrap()).unwrap(),
    );
    s.put(
        &format!(r"home\{}", records::PENDING),
        "advanced running off 1.1.0",
    );
    let mut case = Case {
        recover: true,
        goes_on: true,
        running: 1,
        ..Default::default()
    };
    let answer = case.run_install(&s, ARGS, false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    assert_eq!(super::recover::leftovers(&s), [""; 0]);
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

fn failed_setup(version: &str, refused: bool) -> Scratch {
    let s = seed(false);
    s.put(
        &format!(r"home\{MANIFEST}"),
        format!(r#"{{"version":"{version}"}}"#),
    );
    let mut case = scenario(false);
    case.refused = refused.then_some(5);
    case.setup = 1;
    assert!(case.run_install(&s, ARGS, false).is_err());
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
    s.put(DB, state(6, 12));
    s
}

#[test]
fn conversion_uses_the_previous_reader_and_rechecks_the_result() {
    let versions = [
        "0.5.7",
        "0.6.0",
        "0.6.11-alpha.2",
        "0.6.11-beta",
        "0.6.15-beta",
        "0.6.15",
        "0.6.16-beta",
        "0.6.20",
    ];
    let oracle = Scratch::new().script(&format!(
        r#"
{}
foreach ($v in '{}') {{
    $form = Get-SinceValue $v $StateSchemaSince
    if ($null -eq $form) {{ $form = $StateSchemaBefore }}
    Write-Output $form
}}
"#,
        part("$StateSchemaSince = @(", "function Convert-StateForPutBack"),
        versions.join("','")
    ));
    let forms: Vec<_> = oracle.lines().map(|v| v.parse::<u8>().unwrap()).collect();
    assert_eq!(forms.len(), versions.len());
    for (version, target) in versions.into_iter().zip(forms) {
        let s = failed_setup(version, false);
        let path = s.path(DB);
        fs::remove_file(&path).unwrap();
        let config = path.parent().unwrap();
        let mut store = car_store::Store::open(config, std::sync::Arc::new(worker::Plain)).unwrap();
        store.prepare_folders().unwrap();
        store.close();
        let db = car_store::session::connect(&path).unwrap();
        db.execute_batch("INSERT INTO threads(thread_id,enabled) VALUES ('retained',1)")
            .unwrap();
        drop(db);
        assert!(car_store::pick::readable(&path, 6));
        let _guard = crate::points::observe(move |action, name| {
            if action == "convert" {
                assert_eq!(name, target.to_string());
            }
            Ok(())
        });
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.problem = "database";
        let result = case.run_install(&s, ARGS, false);
        assert!(case.restored, "{version} {result:?} {:?}", case.lines);
        assert!(car_store::pick::readable(&path, target));
        let db = car_store::session::connect(&path).unwrap();
        let enabled: i64 = db
            .query_row(
                "SELECT enabled FROM threads WHERE thread_id='retained'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(enabled, 1);
    }
}

#[test]
fn an_unproven_conversion_never_registers_the_old_reader() {
    for mode in [
        "no change",
        "duplicate",
        "unknown",
        "changed manifest",
        "refused",
    ] {
        let s = failed_setup("1.1.0", mode == "refused");
        if mode == "changed manifest" {
            s.put(
                r"home\app.old-20260101121314\.codex-plugin\plugin.json",
                NEW,
            );
        }
        let path = s.path(DB);
        let _guard = crate::points::observe(move |action, _| {
            if action == "convert" && mode == "duplicate" {
                fs::write(&path, state(5, 13)).unwrap();
            }
            Ok(())
        });
        let mut case = Case {
            recover: true,
            running: if mode == "unknown" { 2 } else { 1 },
            problem: mode,
            ..Default::default()
        };
        let answer = case.run_install(&s, ARGS, false);
        assert_eq!(
            case.calls.contains(&Role::Convert { schema: 5 }),
            matches!(mode, "no change" | "duplicate"),
            "{mode} {answer:?} {:?}",
            case.calls
        );
        assert_eq!(case.restored, mode == "refused", "{mode} {:?}", case.lines);
        assert_eq!(
            fs::read(mapped(&s, "home", MANIFEST)).unwrap(),
            if case.restored { OLD } else { NEW }
        );
    }
}

#[test]
fn a_pick_before_the_first_state_does_not_require_a_database() {
    for state_before in [None, Some((5, 10))] {
        let s = seed(false);
        let pick = Pick::new("1.1.0", true, vec![], state_before).unwrap();
        s.put(&format!(r"home\{PICK}"), pick.bytes().unwrap());
        assert!(!s.path(DB).exists());
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(case.restored, state_before.is_none());
        assert_eq!(mapped(&s, "home", PICK).exists(), state_before.is_some());
    }
}

#[test]
fn missing_tables_cannot_displace_history() {
    let s = seed(false);
    let (current, _) = history(&s, "original");
    let db = car_store::session::connect(&s.path(BACK)).unwrap();
    db.execute_batch("DROP TABLE threads").unwrap();
    drop(db);
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, &[], false).unwrap_err();
    assert_eq!(fs::read(s.path(DB)).unwrap(), current);
    assert!(!case.restored);
}

#[test]
fn a_short_backup_cannot_displace_history() {
    let s = seed(false);
    let (current, backup) = history(&s, "original");
    s.put(BACK, &backup[..72]);
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, &[], false).unwrap_err();
    assert_eq!(fs::read(s.path(DB)).unwrap(), current);
    assert!(!case.restored);
}

#[test]
fn an_added_runtime_never_joins_an_old_app() {
    let s = seed(false);
    let plan = Journal::new(
        Stamp::parse("20260101121314").unwrap(),
        &[Tree::App],
        WHEN,
        false,
    )
    .unwrap();
    s.put(
        &format!(r"home\{JOURNAL}"),
        plan.bytes(s.path("home").to_str().unwrap()).unwrap(),
    );
    fs::rename(
        s.path("home\\app"),
        mapped(&s, "home", &plan.aside(Tree::App)),
    )
    .unwrap();
    s.put(&format!(r"home\{}", records::TAG), "");
    s.put(&format!(r"home\{}", REQUIRED[1]), "added");
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    // That pair is never started or called restored. An installation goes over it.
    case.run_install(&s, ARGS, false).unwrap();
    assert!(!case.restored);
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
    assert_eq!(
        fs::read(mapped(&s, "home", REQUIRED[1])).unwrap(),
        b"content"
    );
}

#[test]
fn a_complete_historical_copy_with_root_backups_can_retry() {
    for matching in [false, true] {
        let s = super::recover::interrupt(false, "exit");
        fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
        if !matching {
            s.put(
                &format!(r"home\{}", records::PENDING),
                "advanced running off 1.0.0",
            );
        }
        let before = collect(&s.path("home"));
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        let result = case.run_install(&s, ARGS, false);
        if matching {
            assert!(case.restored, "{result:?} {:?}", case.lines);
            super::recover::consistent(&s, false, true);
        } else {
            assert!(result.is_err() && !case.restored);
            assert_eq!(collect(&s.path("home")), before);
            assert!(case.lines.contains(&M::PreserveJournal.line().text));
        }
    }
}

#[test]
fn torn_legacy_stage_is_never_promoted_or_needed_for_recovery() {
    let s = seed(false);
    let (_, backup) = history(&s, "original");
    let temp = format!("{DB}.writing");
    s.put(&temp, b"unrelated or torn");
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    use std::os::windows::fs::OpenOptionsExt;
    let writer = fs::OpenOptions::new()
        .write(true)
        .share_mode(0)
        .open(s.path(&temp))
        .unwrap();
    let before = fs::read(s.path(DB)).unwrap();
    case.run_install(&s, &[], false).unwrap_err();
    assert!(!case.restored);
    assert_eq!(fs::read(s.path(DB)).unwrap(), before);
    drop(writer);
    case.run_install(&s, &[], false).unwrap_err();
    assert_eq!(fs::read(s.path(&temp)).unwrap(), b"unrelated or torn");
    assert!(case.restored);
    assert_eq!(fs::read(s.path(DB)).unwrap(), backup);
    assert!(
        case.lines
            .iter()
            .any(|line| line.contains("state.sqlite.writing"))
    );
}

#[test]
fn malformed_columns_and_extra_tables_cannot_replace_history() {
    for form in [4, 3, 2, 5, 6] {
        let s = seed(false);
        let (current, _) = history(&s, "original");
        let dir = s.path("candidate");
        let path = dir.join("state.sqlite");
        let mut store = car_store::Store::open(&dir, std::sync::Arc::new(worker::Plain)).unwrap();
        if form == 6 {
            store.prepare_folders().unwrap();
        }
        store.close();
        if form < 5 {
            car_store::downgrade::downgrade_state(&dir, i64::from(form), &worker::Plain).unwrap();
        }
        assert!(car_store::pick::readable(&path, form));
        let db = car_store::session::connect(&path).unwrap();
        db.execute_batch(if form < 5 {
            "ALTER TABLE interruptions RENAME COLUMN ordinal TO missing"
        } else {
            "CREATE TABLE extra (a INTEGER)"
        })
        .unwrap();
        drop(db);
        let bytes = fs::read(&path).unwrap();
        assert!(!car_store::pick::readable(&path, form), "{form}");
        assert_eq!(fs::read(&path).unwrap(), bytes);
        if form == 5 {
            s.put(BACK, bytes);
            let mut case = Case {
                recover: true,
                running: 1,
                ..Default::default()
            };
            case.run_install(&s, &[], false).unwrap_err();
            assert!(!case.restored);
            assert_eq!(fs::read(s.path(DB)).unwrap(), current);
        }
    }
}

#[test]
fn a_missing_runtime_aside_needs_a_recorded_exchange() {
    let s = super::recover::interrupt(false, "exit");
    fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
    fs::rename(s.path(r"home\runtime.old-20260101121314"), s.path("away")).unwrap();
    let before = collect(&s.path("home"));
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(!case.restored);
    assert_eq!(collect(&s.path("home")), before);
    assert!(!case.calls.iter().any(|r| matches!(r, Role::Setup { .. })));
    assert!(case.lines.iter().any(|s| s.contains("archive")));
}

#[test]
fn a_recorded_exchange_can_finish_after_another_cut() {
    for tree in ["app", "runtime"] {
        let s = super::recover::interrupt(false, "exit");
        fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
        let guard = crate::points::observe(move |action, name| {
            if action == "reversed" && name == tree {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        case.run_install(&s, ARGS, false).unwrap_err();
        assert!(!case.restored);
        assert!(!s.path(&format!(r"home\{tree}.old-20260101121314")).exists());
        drop(guard);
        let resumed = super::recover::recovered(&s, false);
        assert!(resumed.restored);
    }
}

#[test]
fn an_abandoned_exchange_note_does_not_block_a_verified_pair() {
    let s = super::recover::interrupt(false, "exit");
    fs::remove_file(mapped(&s, "home", PHASE)).unwrap();
    let note = ".restoring-20260101121314-app.writing";
    s.put(&format!(r"home\{note}"), "left");
    let mut case = Case {
        recover: true,
        running: 1,
        ..Default::default()
    };
    case.run_install(&s, ARGS, false).unwrap_err();
    assert!(case.restored, "{:?}", case.lines);
    assert!(
        collect(&s.path("home"))
            .iter()
            .any(|(p, data)| p.to_string_lossy().contains(note) && data == b"left")
    );
    assert!(case.lines.iter().any(|l| l.contains(note)));
}
