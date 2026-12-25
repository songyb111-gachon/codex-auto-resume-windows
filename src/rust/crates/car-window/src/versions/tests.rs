use super::*;
use crate::tools::{
    table::{audit_list, place},
    tests::{Harness, build, checks, golden, matrix},
};
use car_ui::{access::Act, dialog::Outcome as Action, list::providers::Part};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc::{Sender, channel},
};

// WindowAudit.AuditedVersions
const LISTED: &str = "version: 0.6.13 standard offered newer,release,kept,latest
version: 0.6.13 advanced offered newer,release,kept,latest,edition
version: 0.6.12-beta.2 standard refused not-offered
version: 0.6.12-beta standard installed -
version: 0.6.12-beta advanced offered same,prerelease,kept,edition
version: 0.6.11-beta.2 standard refused older-prerelease
version: 0.6.11 standard offered older,release,kept
version: 0.6.11-alpha advanced offered older,prerelease,convert3,edition,advanced-off
version: 0.6.10 standard offered older,release,convert3
version: 0.6.6-alpha standard refused no-archive
version: 0.6.5 standard refused no-checksum
version: 0.6.4 standard refused managed-policy
version: 0.6.2 advanced refused edition-first
versions: listed 0.6.12-beta standard 0.6.13 v0.6.2 v0.6.11-alpha";
const CHANGE: &str = "version: 0.6.22-beta standard offered older,prerelease,convert3,edition
versions: listed 0.6.24 advanced - v0.6.2 v0.6.11-alpha";
type Requests = Vec<(Request, Sender<Event>)>;
#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Requests>>);
impl Runner for Fake {
    fn accounts(&self) -> bool {
        true
    }
    fn begin(&self, r: Request) -> Receiver<Event> {
        let (tx, rx) = channel();
        self.0.borrow_mut().push((r, tx));
        rx
    }
}
impl Fake {
    fn new_picker(&self, locale: &str) -> Versions {
        Versions::new(locale, Box::new(self.clone()))
    }
    fn end(&self, code: i32, text: &str) {
        self.0
            .borrow()
            .last()
            .unwrap()
            .1
            .send(Event::End(Output {
                end: End::Done(code),
                printed: text.into(),
                errors: String::new(),
            }))
            .unwrap();
    }
    fn prepared(&self, h: &mut Harness) -> Versions {
        let mut p = self.new_picker("en");
        let mut d = build(&mut p);
        h.step(&mut p, &mut d, 0, None, None);
        self.end(0, CHANGE);
        h.step(&mut p, &mut d, 10, None, None);
        choose(h, &mut p, &mut d, 0);
        p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        assert_eq!(p.phase, Phase::Confirm);
        p
    }
}
fn choose(h: &mut Harness, p: &mut Versions, d: &mut Dialog, i: usize) {
    let id = p.picker.as_ref().unwrap().table.id;
    let at = place(d, id, &h.input.clock);
    d.tree.change::<List>(id, |l| {
        l.perform(at, Some(&Part::Row(i.to_string())), Act::Choose);
        Some(Change::Look)
    });
    h.step(p, d, 50, None, None);
    assert_eq!(p.chosen, Some(i));
}
#[test]
fn picker_progress_confirmation_and_finish() {
    matrix(|locale, setter, room, skin| {
        let mut h = Harness::default();
        let fake = Fake::default();
        let mut picker = fake.new_picker(locale);
        let m = crate::page::measure(setter, room);
        let mut d = picker.build(setter, m, room, skin).unwrap();
        assert!(fake.0.borrow().is_empty());
        let mut issues = checks(&d, setter, skin);
        h.step(&mut picker, &mut d, 0, None, None);
        fake.end(0, LISTED);
        h.step(&mut picker, &mut d, 1, None, None);
        issues.extend(checks(&d, setter, skin));
        let table = &picker.picker.as_ref().unwrap().table;
        issues.extend(audit_list(&d, table, &h.input.clock));
        assert_eq!(table.get(&d).rows().len(), 13);
        assert!(picker.chosen.is_none());
        choose(&mut h, &mut picker, &mut d, 7);
        issues.extend(checks(&d, setter, skin));
        picker.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        picker.observe = true;
        let d = picker.build(setter, m, room, skin).unwrap();
        assert_eq!(d.focus, d.cancel);
        issues.extend(checks(&d, setter, skin));
        picker.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        let mut d = picker.build(setter, m, room, skin).unwrap();
        issues.extend(checks(&d, setter, skin));
        h.step(&mut picker, &mut d, 60, None, None);
        picker.run.line("Downloading v0.6.11-alpha");
        h.step(&mut picker, &mut d, 70, None, None);
        issues.extend(checks(&d, setter, skin));
        fake.end(15, "pick: refused state");
        h.step(&mut picker, &mut d, 80, None, None);
        picker.finish(ResultOf::Dialog(Action::Done, None), &h.data, &mut h.out);
        let d = picker.build(setter, m, room, skin).unwrap();
        issues.extend(checks(&d, setter, skin));
        issues
    });
}

#[test]
fn an_early_close_drops_only_its_listing_and_refusals_never_proceed() {
    let fake = Fake::default();
    let mut h = Harness::default();
    let mut p = fake.new_picker("en");
    let mut d = build(&mut p);
    assert!(d.default.is_none() && !d.stops().contains(&d.accept.unwrap()));
    h.step(&mut p, &mut d, 0, None, None);
    h.step(&mut p, &mut d, 35, None, None);
    assert_eq!(fake.0.borrow().len(), 1);
    assert_eq!(fake.0.borrow()[0].0.flags, ["-Versions"]);
    p.finish(ResultOf::Dialog(Action::Cancel, None), &h.data, &mut h.out);
    assert!(!p.reopen());
    let mut p = fake.new_picker("en");
    let mut d = build(&mut p);
    h.step(&mut p, &mut d, 0, None, None);
    assert!(
        fake.0.borrow()[0]
            .1
            .send(Event::End(Output::default()))
            .is_err()
    );
    fake.end(0, LISTED);
    h.step(&mut p, &mut d, 10, None, None);
    for index in [2, 3, 5, 9, 10, 11, 12] {
        choose(&mut h, &mut p, &mut d, index);
        assert!(!d.stops().contains(&d.accept.unwrap()));
    }
    p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
    assert!(!p.reopen() && h.out.is_empty());
    assert_eq!(fake.0.borrow().len(), 2)
}
#[test]
fn only_after_yes_a_single_pick_and_real_progress_to_the_finish() {
    let fake = Fake::default();
    let mut h = Harness::default();
    h.data.page = "diagnostics".into();
    let mut p = fake.prepared(&mut h);
    let d = build(&mut p);
    assert_eq!(d.checked(), Some(false));
    assert_eq!(d.focus, d.cancel);
    p.finish(
        ResultOf::Dialog(Action::Accept, Some(true)),
        &h.data,
        &mut h.out,
    );
    let mut d = build(&mut p);
    assert!(d.progress.is_some());
    let close = d.close;
    assert!(!h.step(&mut p, &mut d, 0, Some(close), None));
    assert_eq!(
        fake.0.borrow()[1].0.flags,
        [
            "-Pick",
            "0.6.22-beta",
            "-Edition",
            "Standard",
            "-Force",
            "-DeleteSavedAccounts"
        ]
    );
    assert_eq!(fake.0.borrow()[1].0.page.as_deref(), Some("diagnostics"));
    let line = |s: &str| fake.0.borrow()[1].1.send(Event::Line(s.into())).unwrap();
    line("Downloading v0.6.22-beta");
    line("progress: download 1/2");
    h.step(&mut p, &mut d, 400, None, None);
    assert!((p.run.at - 0.175).abs() < 1e-9);
    assert!(!p.run.log.contains("progress:"));
    assert!(!h.step(&mut p, &mut d, 500000, None, None));
    assert!((p.run.at - 0.175).abs() < 1e-9);
    fake.end(0,"pick: offered older,prerelease,convert3,edition\npick: state converted 8 2 1 3 1\npick: installed 0.6.22-beta standard");
    h.step(&mut p, &mut d, 500200, None, None);
    p.finish(ResultOf::Dialog(Action::Done, None), &h.data, &mut h.out);
    let d = build(&mut p);
    assert!(d.progress.is_none() && d.accept.is_some());
    assert!(p.after().is_none());
    p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
    let a = p.after().unwrap();
    assert_eq!(a.converted, Some([8, 2, 1, 3, 1]));
    assert!(!p.reopen() && p.after().is_none() && h.out.is_empty());
    assert_eq!(fake.0.borrow().len(), 2);
}

#[test]
fn not_now_managed_and_inside_never_start_a_pick() {
    let fake = Fake::default();
    let mut h = Harness::default();
    let mut p = fake.prepared(&mut h);
    p.finish(
        ResultOf::Dialog(Action::Cancel, Some(true)),
        &h.data,
        &mut h.out,
    );
    assert!(!p.reopen() && h.out.is_empty());
    assert_eq!(fake.0.borrow().len(), 1);
    h.data.busy.managed = true;
    assert!(open("en", &h.data, &mut h.out).is_none() && h.out.is_empty());
    h.data.busy.managed = false;
    h.data.stuck = Some("ExampleApp".into());
    assert!(open("en", &h.data, &mut h.out).is_none());
    assert!(matches!(h.out.pop(), Some(Effect::Ask("report", _))));
}

#[test]
fn no_partial_catalog_or_arguments_from_unrecognised_words() {
    use parse::*;
    assert_eq!(
        listing("versions: unavailable", 12).unwrap_err(),
        Failure::Unavailable
    );
    assert!(listing("versions: unavailable", 0).is_err());
    assert!(listing(LISTED, 12).is_err());
    for bad in [
        "",
        "01.2.3",
        "1.2.3-alpha.1",
        "1.2.3-rc",
        "1.2.3-beta.03",
        "1.2.3.4",
        "1.2.3\n",
        "1234567.0.1",
        "1.2.3-beta.1000",
        "1.2.3 -Force",
    ] {
        assert!(version(bad).is_none(), "{bad}");
    }
    for (good, bad) in [
        ("newer,release,kept,latest", "newer,release,kept,release"),
        ("advanced-off", "other"),
        ("installed -", "installed new"),
        ("refused no-checksum", "refused later"),
        ("newer,release", "newer,prerelease"),
        ("newer,release", "same,release"),
        ("v0.6.2", "0.6.2"),
        ("convert3,edition", "convert3"),
        ("older,release", "younger,release"),
        ("no-archive", "no-package"),
    ] {
        assert!(listing(&LISTED.replacen(good, bad, 1), 0).is_err(), "{bad}");
    }
    let first = LISTED.lines().next().unwrap();
    for s in [
        format!("{first}\n{LISTED}"),
        format!("{LISTED}\n{first}"),
        format!("{LISTED}\nversions: unavailable"),
    ] {
        assert!(listing(&s, 0).is_err());
    }
    let catalog = listing(LISTED, 0).unwrap();
    let rows = &catalog.rows;
    assert!(rows[2].flags(false).is_none() && rows[3].flags(true).is_none());
    assert_eq!(
        rows[0].flags(true).unwrap(),
        ["-Pick", "0.6.13", "-Edition", "Standard"]
    );
    assert_eq!(
        rows[1].flags(true).unwrap(),
        ["-Pick", "0.6.13", "-Edition", "Advanced", "-Force"]
    );
    assert!(rows[6].way_back(&catalog.installed));
    assert!(!rows[8].way_back(&catalog.installed));
    let mut older = rows[6].clone();
    older.package.version = "0.6.11-beta".into();
    assert!(!older.way_back(&catalog.installed));
    older.package.version = "0.6.11-beta.2".into();
    assert!(older.way_back(&catalog.installed));
    for (target, ok) in [
        ("0.6.22-alpha.3", false),
        ("0.6.22-beta", true),
        ("0.6.22", true),
    ] {
        let r = &listing(
            &CHANGE.replace("0.6.22-beta", target).replace(
                "prerelease",
                if target.contains('-') {
                    "prerelease"
                } else {
                    "release"
                },
            ),
            0,
        )
        .unwrap()
        .rows[0];
        assert_eq!(r.deletion(true), ok);
        assert!(!r.deletion(false));
        assert!(
            !r.flags(false)
                .unwrap()
                .contains(&"-DeleteSavedAccounts".to_string())
        );
    }
}
#[test]
fn one_matching_terminal_answer_or_failure() {
    use parse::{Outcome::*, listing, pick};
    let package = &listing(LISTED, 0).unwrap().rows[0].package;
    let offered = "pick: offered newer,release,kept";
    let installed = "pick: installed 0.6.13 standard";
    let good = format!("{offered}\n{installed}");
    assert_eq!(pick(&good, 0, package).outcome, Installed);
    for bad in [
        installed.into(),
        format!("{good}\n{installed}"),
        format!("{offered}\n{good}"),
        good.replace("standard", "advanced"),
        good.replace("0.6.13", "0.6.14"),
        good.replace("kept", "unknown"),
        format!("{good}\npick: state converted 1 0 0 0 1"),
        format!("{offered}\npick: state converted 1 0 0 0 2\n{installed}"),
    ] {
        let result = pick(&bad, 0, package);
        assert_eq!(result.outcome, Failed);
        assert_eq!(result.code, 1);
    }
    assert_eq!(pick(&good, 15, package).outcome, Failed);
    for (code, outcome) in [
        ("0", Handover),
        ("42", Unfinished(42)),
        ("-4", Unfinished(1)),
        ("?", Unfinished(1)),
    ] {
        let message = format!("{offered}\npick: handover 0.6.13 standard {code}");
        assert_eq!(pick(&message, 17, package).outcome, outcome);
        assert_eq!(pick(&message, 0, package).outcome, Failed);
        assert_eq!(
            pick(&message.replace("standard", "advanced"), 17, package).outcome,
            Failed
        );
    }
    assert_eq!(
        pick("pick: refused watcher-running", 15, package).outcome,
        Refused("watcher-running".into())
    );
    assert_eq!(pick("pick: unavailable", 12, package).outcome, Unavailable);
}
#[test]
fn counted_progress_has_a_ceiling_and_keeps_the_step_that_earned_it() {
    let mut run = progress::Run::default();
    run.line("progress: download 2/2");
    assert_eq!(run.at, 0.);
    run.line("Downloading v0.6.22");
    run.line("progress: download 2/2");
    assert_eq!(run.at, 0.25);
    run.line("Asking github.com which release is newest");
    run.line("progress: download 1/2");
    assert_eq!(run.at, 0.25);
    run.line("Checking the installation");
    run.line("progress: check 9/9");
    assert_eq!(run.at, 0.99);
    assert!(!run.log.contains("progress:"));
    for s in [
        "progress: A 1/1",
        "progress: check 9/8",
        "progress: check 0/0",
        "progress: check +1/4",
        "progress: check 2/2147483648",
    ] {
        run.line(s);
        assert!(run.log.contains(s));
    }
}
#[test]
fn conversion_github_and_watcher_words() {
    let data = Data::default();
    let w = Words {
        locale: "en",
        data: &data,
    };
    assert!(
        words::unavailable(&w, "releases: rate-limited unknown", true)
            .ends_with(&w.s("diag.github_rate_limited_unknown"))
    );
    assert!(
        words::unavailable(&w, "releases: unread", false).ends_with(&w.s("diag.github_try_later"))
    );
    let c = words::conversion(&w, [10, 3, 0, 2, 1], true);
    assert_eq!(c.lines().count(), 4);
    assert!(c.contains(&w.field("pick.converted.made_final", "n", 3)));
    assert_eq!(words::tail("a\nb\nstate: secret\nc\nd\n"), "b\r\nc\r\nd");
    let (_, mut a) = golden("status", 0);
    let car_surface::wire::Reply::Ok(map) = a.as_mut().unwrap() else {
        panic!()
    };
    let status = car_machine::json::from_str(r#"{"watcher":{"pid":5,"started_at":123}}"#).unwrap();
    map.insert("status".into(), status);
    for (before, k) in [
        (None, "pick.watcher_restarted"),
        (Some(("5".into(), "123".into())), "pick.watcher_same"),
    ] {
        let after = After {
            before,
            version: "0.6.13".into(),
            converted: None,
        };
        assert!(
            after
                .said(&w, &a)
                .contains(&w.field(k, "version", "0.6.13"))
        );
    }
}

struct Dashboard(Rc<RefCell<Vec<String>>>, bool);
impl Runner for Dashboard {
    fn begin(&self, _: Request) -> Receiver<Event> {
        panic!("second install")
    }
    fn accounts(&self) -> bool {
        false
    }
    fn has_dashboard(&self) -> bool {
        true
    }
    fn open_dashboard(&self, page: Option<&str>) -> bool {
        self.0.borrow_mut().push(page.unwrap_or_default().into());
        self.1
    }
}
#[test]
fn conversion_precedes_the_new_dashboard_and_only_a_success_closes_the_old_one() {
    for opened in [false, true] {
        let mut h = Harness::default();
        h.data.page = "diagnostics".into();
        let mut p = Fake::default().prepared(&mut h);
        p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        let tried = Rc::new(RefCell::new(vec![]));
        p.runner = Box::new(Dashboard(tried.clone(), opened));
        p.request = None;
        p.ended(Output{end:End::Done(0),printed:"pick: offered older,prerelease,convert3,edition\npick: state converted 1 0 0 0 1\npick: installed 0.6.22-beta standard".into(),errors:String::new()});
        p.finish(ResultOf::Dialog(Action::Done, None), &h.data, &mut h.out);
        assert_eq!(p.phase, Phase::Finished);
        p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        assert_eq!(p.phase, Phase::Converted);
        assert!(tried.borrow().is_empty() && !take_close());
        let _notice = build(&mut p);
        p.finish(ResultOf::Dialog(Action::Cancel, None), &h.data, &mut h.out);
        assert_eq!(tried.borrow().as_slice(), ["diagnostics"]);
        assert_eq!(take_close(), opened);
        assert!(!take_close());
        assert_eq!(p.after().is_some(), !opened);
    }
}

#[test]
fn handover_failure_timeout_and_shutdown_each_have_one_ending() {
    for (end, line, close, notice) in [
        (
            End::Done(17),
            "pick: offered older\npick: handover 0.6.22-beta standard 0",
            true,
            false,
        ),
        (
            End::Done(17),
            "pick: offered older\npick: handover 0.6.22-beta standard 42",
            false,
            false,
        ),
        (End::Done(15), "pick: refused busy", false, true),
        (End::Incomplete, "", false, true),
        (End::Running, "", false, true),
        (End::Failed, "", false, true),
    ] {
        let mut h = Harness::default();
        let mut p = Fake::default().prepared(&mut h);
        p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
        p.ended(Output {
            end,
            printed: line.into(),
            errors: String::new(),
        });
        p.finish(ResultOf::Dialog(Action::Done, None), &h.data, &mut h.out);
        if !close {
            assert_eq!(p.phase, Phase::Finished);
            p.finish(ResultOf::Dialog(Action::Cancel, None), &h.data, &mut h.out);
            assert!(matches!(h.out.pop(), Some(Effect::AfterChange)));
            assert_eq!(
                matches!(h.out.pop(), Some(Effect::Ask("report", _))),
                notice
            );
        }
        assert!(h.out.is_empty() && !p.reopen());
        assert_eq!(take_close(), close);
    }
    let mut h = Harness::default();
    let mut p = Fake::default().prepared(&mut h);
    p.finish(ResultOf::Dialog(Action::Accept, None), &h.data, &mut h.out);
    p.finish(ResultOf::Dialog(Action::Cancel, None), &h.data, &mut h.out);
    assert!(matches!(
        h.out.as_slice(),
        [Effect::Ask("report", _), Effect::AfterChange]
    ));
}
