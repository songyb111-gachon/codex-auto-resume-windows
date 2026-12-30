use super::*;

fn update(problem: &'static str) -> (Scratch, Case) {
    let s = Scratch::new();
    prepare(&s, "update");
    s.put(&format!(r"home\{}", REQUIRED[4]), "old");
    s.put(&format!(r"home\{}", WATCHER[0]), "old");
    s.put(&format!(r"home\{}", WATCHER[1]), "old");
    let case = Case {
        problem,
        interactive: problem != "notes",
        running: 1,
        ..Default::default()
    };
    (s, case)
}
#[test]
fn stop_scan_error_keeps_the_debt() {
    for issue in ["stop", "unknown"] {
        let (s, mut case) = update(issue);
        let error = case.run_install(&s, &[], false).unwrap_err();
        assert_eq!(error.code, 1);
        assert!(case.calls.contains(&Role::Stop));
        let known = issue == "stop";
        assert!(
            case.lines.contains(
                &if known {
                    M::Restarted
                } else {
                    M::RestartFailed
                }
                .line()
                .text
            ),
            "{:?}",
            case.lines
        );
        assert_eq!(
            case.calls.iter().any(|r| matches!(r, Role::Setup { .. })),
            known
        );
    }
}
#[test]
fn closing_step_precedes_signal() {
    let (s, mut case) = update("timing");
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = events.clone();
    let _guard = crate::points::observe(move |what, name| {
        if name == "window" {
            log.borrow_mut().push(what.to_string());
        }
        Ok(())
    });
    case.run_install(&s, &[], false).unwrap();
    assert_eq!(events.borrow().first().unwrap(), "closing step");
}
#[test]
fn stale_notes_need_visible_generated_names() {
    let (s, mut case) = update("notes");
    let names = [
        "reopen-after-update-notes.txt",
        "reopen-after-update-42.txt",
        "update-unsaved-42.txt",
        "reopen-after-update-43.txt",
    ];
    for name in names {
        s.put(&format!(r"home\config\{name}"), "private");
    }
    use std::os::windows::fs::OpenOptionsExt;
    for name in &names[1..3] {
        let path = s.path(&format!(r"home\config\{name}"));
        fs::remove_file(&path).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .attributes(2)
            .open(&path)
            .unwrap();
    }
    case.run_install(&s, &[], false).unwrap();
    for name in names {
        assert!(s.path(&format!(r"home\config\{name}")).exists(), "{name}");
    }
}
