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

#[test]
fn interrupted_pick_rechecks_counter_and_writers() {
    for mode in ["original", "changed", "busy", "unknown", "newer", "foreign"] {
        let s = seed(false);
        let pick = Pick::new("1.1.0", true, vec![], Some((5, 10))).unwrap();
        s.put(&format!(r"home\{PICK}"), pick.bytes().unwrap());
        s.put(BACK, state(5, 10));
        let before = state(
            if mode == "newer" { 7 } else { 4 },
            if mode == "changed" { 12 } else { 11 },
        );
        s.put(DB, before);
        let temp = format!("{DB}.writing");
        if mode == "foreign" {
            s.put(&temp, b"foreign");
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
            matches!(mode, "original" | "changed"),
            "{mode} {answer:?}"
        );
        assert_eq!(
            fs::read(s.path(DB)).unwrap(),
            if mode == "original" {
                state(5, 10)
            } else {
                before
            }
        );
        assert_eq!(mapped(&s, "home", PICK).exists(), !case.restored);
        assert_eq!(fs::read(s.path(BACK)).unwrap(), state(5, 10));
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
        }
        let case = super::recover::recovered(&s, false);
        assert!(case.restored);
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
        let _guard = crate::points::observe(move |action, name| {
            if action == "convert" {
                assert_eq!(name, target.to_string());
                fs::write(&path, state(target, 13)).unwrap();
            }
            Ok(())
        });
        let mut case = Case {
            recover: true,
            running: 1,
            ..Default::default()
        };
        let result = case.run_install(&s, ARGS, false);
        assert!(case.restored, "{version} {result:?} {:?}", case.lines);
        assert_eq!(fs::read(s.path(DB)).unwrap(), state(target, 13));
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
