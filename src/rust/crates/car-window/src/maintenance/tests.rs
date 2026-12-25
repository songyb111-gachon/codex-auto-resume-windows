//! No live starts or writes. The simulated child owns one reply channel per run.
use super::*;
use crate::{
    data::{Data, tests::golden},
    pages::statistics::audit::matrix,
};
use car_ui::audit::Checks;
use std::{path::Path, sync::mpsc};

fn fake(job: Job) -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    let event = match job {
        Job::Repair => Event::Repaired(Repair::parse(2, "state: kept", "")),
        Job::Check => Event::Checked(Update::parse(
            10,
            "compatibility: refreshed 23\nupdate: available 1 2",
            "",
        )),
        Job::Install {
            version,
            preview,
            locale,
        } => {
            assert_eq!(version, "2");
            assert_eq!(locale, "en");
            assert!(!preview);
            Event::Checked(Update::parse(0, "update: available 1 2", ""))
        }
    };
    tx.send(event).unwrap();
    rx
}
struct Page {
    d: Data,
    work: Maintenance,
    compat: Compatibility,
    reads: Supplements,
}
impl Page {
    fn new() -> Self {
        let mut d = Data::new();
        d.now = 1800000000.;
        d.still_shift = Some(0.);
        Self {
            d,
            work: Maintenance {
                launch: Some(fake),
                ..Default::default()
            },
            compat: Default::default(),
            reads: Default::default(),
        }
    }
    fn send(&mut self, m: Message) -> Vec<Effect> {
        let mut out = vec![];
        self.work.receive(
            m,
            &Words {
                locale: "en",
                data: &self.d,
            },
            &mut self.compat,
            &mut self.reads,
            &mut out,
        );
        out
    }
}
fn answer(k: Key, yes: bool) -> Message {
    Message::Answered(
        k,
        ResultOf::Dialog(
            if yes {
                Outcome::Accept
            } else {
                Outcome::Cancel
            },
            None,
        ),
    )
}
#[test]
fn save_asks_once_and_never_overwrites() {
    let mut p = Page::new();
    let open = || Message::Press("action.export");
    let path = || {
        Message::Answered(
            "export",
            ResultOf::Windows(Picked::File(r"Example Folder\diagnostics.json".into())),
        )
    };
    let effects = p.send(open());
    assert!(
        matches!(&effects[..],[Effect::Ask("export",Ask::Windows(Native::File{save_as:Some(s),folder:false,..}))]
        if s=="codex-auto-resume-diagnostics-20270115-080000.json")
    );
    assert!(p.send(open()).is_empty());
    assert!(
        p.send(Message::Answered(
            "export",
            ResultOf::Windows(Picked::Cancelled)
        ))
        .is_empty()
    );
    assert!(p.send(path()).is_empty());
    p.send(open());
    let existing = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(matches!(
        &p.send(Message::Answered(
            "export",
            ResultOf::Windows(Picked::File(existing))
        ))[..],
        [Effect::Ask("maintenance-notice", _)]
    ));
    p.send(open());
    assert!(
        matches!(&p.send(path())[..],[Effect::Call("export",call,Work::Action)]
        if call.command=="diagnostics" && call.mode==Mode::Normal && call.argument==r#"{"path":"Example Folder\\diagnostics.json"}"#)
    );
    assert!(p.send(path()).is_empty());
    assert!(matches!(
        &p.send(Message::Reply("export", golden("diagnostics")))[..],
        [Effect::Ask("maintenance-notice", _)]
    ));
}
#[test]
fn stop_and_repair_cancel_accept_reread_and_refuse_inside() {
    let mut p = Page::new();
    for (key, tag) in [("action.stop_watcher", "stop"), ("action.repair", "repair")] {
        let open = || Message::Press(key);
        assert!(matches!(&p.send(open())[..],[Effect::Ask(k,_)] if *k==tag));
        assert!(p.send(answer(tag, false)).is_empty());
        assert!(p.send(answer(tag, true)).is_empty());
        p.send(open());
        let effects = p.send(answer(tag, true));
        assert!(p.send(answer(tag, true)).is_empty());
        let done = if tag == "stop" {
            assert!(
                matches!(&effects[..],[Effect::Call("stop",call,Work::Action)] if call==&Call::read("stop-watcher"))
            );
            p.send(Message::Reply("stop", golden("stop-watcher")))
        } else {
            assert!(effects.is_empty() && p.work.busy());
            assert!(p.send(open()).is_empty());
            p.send(Message::Tick)
        };
        assert!(matches!(
            &done[..],
            [Effect::Ask("maintenance-notice", _), Effect::AfterChange]
        ));
        assert!(!p.work.busy())
    }
    assert!(matches!(
        &p.send(Message::Reply("stop", Err(crate::bridge::Error::Lost)))[..],
        [Effect::Ask("report", _), Effect::AfterChange]
    ));
    p.d.stuck = Some("Example".into());
    assert!(matches!(
        &p.send(Message::Press("action.repair"))[..],
        [Effect::Ask("maintenance-notice", _)]
    ));
    assert!(p.send(answer("repair", true)).is_empty());
    p.d.busy.managed = true;
    assert!(p.send(Message::Press("action.check_updates")).is_empty());
    assert!(!p.work.busy())
}
#[test]
fn live_once_four_reads_then_offer_install_status_and_dashboard() {
    let mut p = Page::new();
    for _ in 0..2 {
        assert!(p.send(Message::Press("action.check_updates")).is_empty());
    }
    assert!(p.work.busy() && p.work.checking);
    assert!(
        matches!(&p.send(Message::Tick)[..],[Effect::Call("live",c,Work::Read)] if c.mode==Mode::Once && c.command=="compatibility" && c.argument==r#"{"live":true}"#)
    );
    assert!(p.work.checking);
    assert!(p.send(Message::Tick).is_empty());
    let live = || Message::Reply("live", golden("compatibility"));
    let list = p.send(live());
    assert!(!p.work.checking);
    assert!(matches!(
        &list[..],
        [Effect::Supplements, Effect::Ask("update", _)]
    ));
    let mut data = Data::new();
    assert_eq!(
        data.drain(),
        [(crate::data::Read::Strings, Call::read("strings"))]
    );
    data.diagnostics();
    let calls = data.drain();
    assert_eq!(calls.len(), 4);
    for ((_, call), k) in
        calls
            .into_iter()
            .zip(["plugin-copy", "state-access", "host-app", "compatibility"])
    {
        assert_eq!(call, Call::read(k));
    }
    assert!(p.send(live()).is_empty());
    assert!(matches!(
        &p.send(answer("update", true))[..],
        [Effect::Ask("install-wait", _)]
    ));
    assert!(p.work.busy());
    assert!(
        p.send(Message::Answered("install-wait", ResultOf::Unavailable))
            .is_empty()
    );
    assert!(p.send(answer("update", true)).is_empty());
    assert!(
        matches!(&p.send(Message::Tick)[..],[Effect::Call("installed",c,Work::Read)] if c==&Call::read("status"))
    );
    assert!(matches!(
        &p.send(Message::Reply("installed", golden("status")))[..],
        [Effect::Ask("maintenance-notice", _), Effect::AfterChange]
    ));
    assert!(!p.work.busy());
}
#[test]
fn prerelease_is_strict_and_never_displaces_a_stable_offer() {
    let mut p = Page::new();
    for version in ["v0.0.0-alpha", "v1.2.3-beta.2", "v999999.0.1-alpha.999"] {
        let u = Update::parse(
            0,
            &format!("prerelease: {version}\nupdate: current 1 1"),
            "",
        );
        assert_eq!(u.preview.as_deref(), Some(&version[1..]));
        let (tx, rx) = mpsc::channel();
        p.work.worker = Some(rx);
        tx.send(Event::Checked(u)).unwrap();
        assert!(matches!(
            &p.send(Message::Tick)[..],
            [Effect::Ask("preview", _)]
        ));
        assert!(p.send(answer("preview", false)).is_empty());
    }
    for bad in [
        "1.0.0-beta",
        "v01.2.3-alpha",
        "v1.2.3-beta.1",
        "v1.2.3-alpha.02",
        "v1.2.3-alpha.1000",
        "v1.2.3-alpha -Force",
        "v1.2.3-rc",
        "v1.2.3-beta.2.2",
    ] {
        assert!(
            Update::parse(
                0,
                &format!("prerelease: v1.0.0-beta\nprerelease: {bad}"),
                ""
            )
            .preview
            .is_none()
        )
    }
    let (tx, rx) = mpsc::channel();
    p.work.worker = Some(rx);
    tx.send(Event::Checked(Update::parse(
        10,
        "prerelease: v2.0.1-beta\nupdate: available 1 2",
        "",
    )))
    .unwrap();
    assert!(matches!(
        &p.send(Message::Tick)[..],
        [Effect::Ask("update", _)]
    ));
    assert!(matches!(
        &p.send(answer("update", false))[..],
        [Effect::Ask("maintenance-notice", _)]
    ));
}
#[test]
fn last_line_and_exit_code_agree_or_fail_closed() {
    for (code, line, expected) in [
        (0, "current", "current"),
        (10, "available", "available"),
        (11, "newer-local", "newer-local"),
        (12, "unavailable", "unavailable"),
        (16, "later", "later"),
        (0, "available", "installed"),
        (10, "current", "failed"),
        (0, "later", "failed"),
    ] {
        let result = Update::parse(code, &format!("update: later\nupdate: {line} 1 2"), "");
        assert_eq!(result.outcome, expected);
        assert_eq!(result.latest, "2");
    }
    for (tail, result) in [
        ("0", "handover"),
        ("00", "handover-unfinished"),
        ("-1", "handover-unfinished"),
        ("0 0", "failed"),
    ] {
        assert_eq!(
            Update::parse(17, &format!("update: handover 1 2 {tail}"), "").outcome,
            result
        )
    }
    let p = Page::new();
    let w = Words {
        locale: "en",
        data: &p.d,
    };
    for (limited, key) in [
        ("unread", "diag.github_try_later"),
        ("rate-limited unknown", "diag.github_rate_limited_unknown"),
        ("rate-limited 1800000060", "diag.github_rate_limited"),
    ] {
        let u = Update::parse(
            0,
            &format!("update: current 1 1\nreleases: {limited}\ncompatibility: refused bad_source"),
            "",
        );
        assert_eq!(u.compat.as_deref(), Some("refused bad_source"));
        assert!(u.words(&w).ends_with(&w.field(key, "time", "08:01")));
    }
    for bad in [
        "refreshed -1",
        "refused bad-code",
        "refreshed 2 3",
        "refused A",
        "unavailable 9",
    ] {
        let u = Update::parse(
            12,
            &format!("compatibility: {bad}\nreleases: rate-limited +123456789"),
            "",
        );
        assert!(u.compat.is_none() && u.releases.is_none())
    }
    assert_eq!(
        Repair::parse(2, "", "state: kept").key,
        "diag.repair_failed"
    );
    assert_eq!(answer::tail("a\r\n b\n state: kept\nc", "d"), "b\r\nc\r\nd");
    assert_eq!(answer::tail(&"a".repeat(401), "").len(), 400);
}
#[test]
fn notes_are_readable_and_consumed_once() {
    assert_eq!(notes::section("## v2.3\nwrong\n## v2 release\n\n- **One**\n  wrapped\n- [A](url) + \u{60}*\u{60}\n## v1\nold","2").unwrap(),
        "v2 release\r\n\r\n• One wrapped\r\n• A + *");
    let mut p = Page::new();
    let (tx, rx) = mpsc::channel();
    let (reply, got) = mpsc::channel();
    p.work.worker = Some(rx);
    tx.send(Event::Notes(None, reply)).unwrap();
    assert!(matches!(
        &p.send(Message::Tick)[..],
        [Effect::Ask("notes", _)]
    ));
    assert!(matches!(
        &p.send(answer("notes", true))[..],
        [Effect::Ask("install-wait", _)]
    ));
    assert!(got.recv().unwrap());
    assert!(p.send(answer("notes", true)).is_empty());
    assert!(got.try_recv().is_err());
    let mut bar = progress::Progress::default();
    bar.line("Downloading v2");
    for line in [
        "progress: download 20/10",
        "progress: download 0/0",
        "progress: verify 1/1",
    ] {
        bar.line(line);
        assert_eq!(bar.at, 0.1)
    }
    assert!(bar.line("progress: download 1/2"));
    assert_eq!(bar.at, 0.175);
    bar.line("Checking the installation");
    bar.line("progress: check 2/2");
    assert_eq!(bar.at, 0.99);
}
#[test]
fn no_real_start_only_the_allowed_switches_environment_and_one_handover() {
    use car_platform::spawn::Spawn;
    let root = Path::new(r"D:\Example Folder");
    let core = crate::start::core(root);
    let shell = Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = root.join(r"app\scripts\bootstrap.ps1");
    let env = |s: &Spawn, key: &str| {
        s.env()
            .unwrap()
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.to_string_lossy().into_owned())
    };
    let repair = start::repair(root, &core);
    assert_eq!(&repair.argv()[1..], ["setup", "--keep-state"]);
    assert_eq!(
        env(&repair, "CODEX_AUTO_RESUME_PLUGIN_HOME").unwrap(),
        root.to_str().unwrap()
    );
    let run_id = "0123456789abcdef0123456789abcdef";
    for (args, expected) in [
        (None, vec!["-CheckOnly"]),
        (Some((run_id, None)), vec!["-Update", "-AskFirst"]),
        (
            Some((run_id, Some("1.2.3-beta"))),
            vec!["-Version", "1.2.3-beta", "-AskFirst"],
        ),
    ] {
        let spec = start::bootstrap(root, shell, &script, args);
        assert_ne!(spec.flags() & car_platform::spawn::CREATE_NO_WINDOW, 0);
        assert_eq!(
            &spec.argv()[1..6],
            [
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File"
            ]
        );
        assert_eq!(&spec.argv()[7..], expected);
        assert_eq!(
            env(&spec, "CODEX_AUTO_RESUME_UPDATING_PAGE").as_deref(),
            args.map(|_| "diagnostics")
        );
        assert_eq!(
            env(&spec, "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP").as_deref(),
            args.map(|_| run_id)
        );
        assert_eq!(
            env(&spec, "CODEX_AUTO_RESUME_PROGRESS_LINES").as_deref(),
            args.map(|_| "1")
        );
    }
    let line = format!(
        r"{root}\codex-auto-resume-{run_id}\unpacked\app\Setup.exe -Handover update -Edition standard -SkipStartup",
        root = root.display()
    );
    let choose = |s: &str| start::program(s, root, run_id, |_, _| true);
    for bad in [
        line.replace(run_id, "other"),
        line.replace("Setup.exe", r"..\Setup.exe"),
        line.replace("Setup.exe", "Setup.exe."),
        line.replace("update", "another"),
        format!("{line} -DeleteSavedAccounts"),
        format!("{line} -AllowEditionChange"),
    ] {
        assert!(choose(&bad).is_none())
    }
    assert!(start::program(&line, root, run_id, |p, _| !p.ends_with("app")).is_none());
    let mut handover = start::Handover::default();
    let (path, args) = handover.once(true, || choose(&line)).unwrap();
    assert!(handover.once(true, || Some(())).is_none());
    let mut cancelled = start::Handover::default();
    assert!(cancelled.once(false, || Some(())).is_none());
    assert!(cancelled.once(true, || Some(())).is_none());
    let setup = start::setup(root, &path, args).unwrap();
    assert_eq!(
        &setup.argv()[1..],
        [
            "-Handover",
            "update",
            "-Edition",
            "standard",
            "-SkipStartup"
        ]
    );
    assert_eq!(
        env(&setup, "__COMPAT_LAYER").as_deref(),
        Some("RunAsInvoker")
    );
    assert!(env(&setup, "CODEX_AUTO_RESUME_DASHBOARD_STARTS_SETUP").is_none());
    assert!(env(&setup, "CODEX_AUTO_RESUME_PROGRESS_LINES").is_none());
}

#[test]
fn handover_exit_codes_and_watcher_identity_are_independent_of_the_version() {
    let d = Data::new();
    let w = Words {
        locale: "en",
        data: &d,
    };
    for (word, code) in [
        ("00", 1),
        ("14", 14),
        ("42", 42),
        ("-2", 1),
        ("-2147483648", 1),
        ("9999999999", 1),
    ] {
        let answer = Update::parse(17, &format!("update: handover 1 2 {word}"), "");
        assert_eq!(answer.code, code);
        assert!(answer.installer_words(&w).contains(&w.field(
            "installer.done.failed",
            "code",
            code
        )));
    }
    let watcher = |pid: i32, started: i32| {
        json::from_str(&format!(
            r#"{{"watcher":{{"pid":{pid},"started_at":{started}}}}}"#
        ))
        .unwrap()
        .into_object()
        .unwrap()
    };
    let job = Installing {
        before: identity(&watcher(1, 2)),
        version: "2".into(),
    };
    for (m, expected) in [
        (watcher(1, 2), "same"),
        (watcher(1, 3), "restarted"),
        (watcher(2, 2), "restarted"),
        (Map::new(), "unknown"),
    ] {
        for key in ["result", "status"] {
            let mut reply = Map::new();
            reply.insert(key.into(), Value::Object(m.clone()));
            assert_eq!(
                job.handover(&Ok(Reply::Ok(reply))),
                format!("diag.update_watcher_{expected}")
            );
        }
    }
    let mut r = Repair::parse(0, "", "");
    r.no_entry = true;
    assert_eq!(
        r.words(&w),
        format!(
            "{}\r\n\r\n{}",
            w.s("diag.repair_done"),
            w.s("diag.repair_no_entry")
        )
    );
}
#[test]
fn maintenance_dialog_audit_questions_notes_notices_and_wait() {
    let d = Data::new();
    let mut planted = false;
    matrix(|l, skin, setter| {
        let w = Words {
            locale: l.locale,
            data: &d,
        };
        for (tag, key) in [
            ("stop", "confirm.stop_watcher"),
            ("repair", "confirm.repair"),
            ("update", "confirm.update"),
            ("preview", "confirm.prerelease"),
            ("notes", "installer.update.no_notes"),
            ("install-wait", "diag.update_installing"),
            ("notice", "diag.repair_no_entry"),
        ] {
            let body = w
                .field(key, "version", "123456.123456.123456-beta.999")
                .replace("{latest}", "1.2.3")
                .replace("{current}", "1.2.2");
            assert!(!body.is_empty(), "{} {key}", l.locale);
            let e = if tag == "notice" {
                prompts::say(w.locale, tag, body, None)
            } else {
                question(&w, tag, body)
            };
            let Effect::Ask(_, Ask::Dialog(factory)) = e else {
                panic!()
            };
            let mut dialog = factory(setter, l.measure, l.room, skin).unwrap();
            let mut checks = Checks::new(l.room.scale, l.room.flow);
            checks.dialog(&dialog, setter, l.measure.text);
            assert!(
                checks.lines.is_empty(),
                "{} {:?} {tag} {:?}",
                l.locale,
                l.room,
                checks.lines
            );
            if matches!(tag, "stop" | "preview") {
                assert_eq!(dialog.focus, dialog.cancel)
            }
            if !planted {
                dialog.maximise = Some(dialog.close);
                checks.dialog(&dialog, setter, l.measure.text);
                assert!(checks.lines.iter().any(|s| s.contains("maximise")));
                planted = true;
            }
        }
    });
    assert!(planted)
}

#[test]
fn mend_check_keeps_global_busy_through_live_read() {
    let mut p = Page::new();
    p.send(Message::Press("action.check_updates"));
    p.send(Message::Tick);
    assert!(p.work.working());
    p.send(Message::Reply("live", golden("compatibility")));
    assert!(!p.work.working());
}
