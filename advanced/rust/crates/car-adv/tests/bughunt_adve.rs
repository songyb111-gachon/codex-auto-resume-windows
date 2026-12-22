//! Scripted Codex, clock, request and wake timer. Only the scratch state is real.
#[path = "../examples/advtime/anchor_ops.rs"]
#[allow(dead_code)]
mod anchor_ops;
#[path = "../examples/advtime/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "../examples/advportfix/gil.rs"]
#[allow(dead_code)]
mod gil;
#[path = "../examples/advtime/wake_ops.rs"]
#[allow(dead_code)]
mod wake_ops;

use car_machine::json::{Map, Value};
use common::{Case, get, list};

fn scratch(name: &str, json: &str, run: impl FnOnce(&Map) -> Value) -> Map {
    let home =
        std::env::temp_dir().join(format!("car-v0629-hunt-adve-{name}-{}", std::process::id()));
    let Value::Object(mut case) = car_machine::compat::loads(json).unwrap() else {
        panic!("expected scripted case");
    };
    std::fs::create_dir(&home).unwrap();
    case.insert("home".into(), Value::from(home.to_str().unwrap()));
    let result = run(&case);
    std::fs::remove_dir_all(home).unwrap();
    let Value::Object(result) = result else {
        panic!("expected scripted result");
    };
    result
}

#[test]
#[ignore = "bug hunt: ADVE-3"]
fn disabling_after_reset_between_idle_reads_cancels_the_request() {
    let result = scratch(
        "anchor",
        r#"{
        "capability":"window_anchor", "armed":["window_anchor"], "now":1800000000.0,
        "asked":{"code":0,"out":"","err":""},
        "setup":[["stamp",["window_anchor","anchor_seen_reset",1799999900],{}]],
        "steps":[["tick"],["run"],
            ["call","set_option",["window_anchor","anchor_after_reset",2],
                {"generation":0,"actor":"dashboard"}],
            ["clock",1800000025.0],["tick"],["run"]],
        "script":{"call:account/read":[{"account":{"type":"chatgpt"}}],
            "call:account/rateLimits/read":[
                {"rateLimitsByLimitId":{"codex":{"primary":{
                    "usedPercent":0,"windowDurationMins":300,"resetsAt":1800018000}}}},
                {"rateLimitsByLimitId":{"codex":{"primary":{
                    "usedPercent":0,"windowDurationMins":300,"resetsAt":1800018025}}}}
            ]}
    }"#,
        |case| {
            let result = anchor_ops::answer("an", case).unwrap().unwrap();
            // Check the Dashboard write actually succeeded before interpreting the log.
            let check = Case::new(case);
            let options = check
                .held
                .state
                .options(&Value::from("window_anchor"))
                .unwrap();
            check.close();
            assert_eq!(options.get("anchor_after_reset"), Some(&Value::from(2)));
            result
        },
    );
    let log = list(get(&result, "log"));
    assert!(
        !log.iter()
            .any(|entry| { list(entry).first() == Some(&Value::from("begin")) }),
        "{log:?}"
    );
}

#[test]
#[ignore = "bug hunt: ADVE-4"]
fn disabling_usage_stop_removes_the_only_reason_to_wake() {
    let result = scratch(
        "wake",
        r#"{
        "capability":"wake_for_reset", "now":1800000000.0,
        "armed":["wake_for_reset","usage_meter","usage_pause"],
        "setup":[
            ["save_meter",[[{"bucket":"codex","window_minutes":300,
                "used_percent":98,"reset_at":1800003600}]],{}],
            ["mark_meter",["codex",300],{"paused_reset_at":1800003600}]],
        "steps":[["tick"],["run"],["due"],
            ["armed",["wake_for_reset","usage_meter"]],
            ["tick"],["run"],["due"]]
    }"#,
        |case| wake_ops::answer("wk", case).unwrap().unwrap(),
    );
    let answers = list(get(&result, "answers"));
    assert_eq!(answers[2], Value::Float(1800003480.0));
    assert_eq!(answers[6], Value::Null);
}

use car_adv::engine::autoswitch::{self, AutoSwitch};
use std::cell::RefCell;

#[derive(Default)]
struct Switches {
    times: Vec<Value>,
    requests: usize,
}

thread_local! {
    static SWITCHES: RefCell<Switches> = RefCell::new(Switches::default());
}

fn switch_requests(name: &str, prior: Vec<Value>, looks: &[f64]) -> usize {
    // Only this integration test binary installs the hook. No account, token, process
    // inventory, sign-in file or app restart is used. Keep the attempt ledger across looks.
    autoswitch::install_replaced(Box::new(|method, args| {
        SWITCHES.with(|state| {
            let mut state = state.borrow_mut();
            Some(Ok(match method {
                "store.intent" | "swap.recover" | "why_not" => Value::Null,
                "waiting" => return None,
                "store.attempts" => Value::Array(state.times.clone()),
                "store.note_attempts" => {
                    state.times = list(&args[0]);
                    Value::Null
                }
                "choose" => Value::from(if state.requests == 0 {
                    "second"
                } else {
                    "third"
                }),
                "swap.switch" => {
                    state.requests += 1;
                    Value::from("switched")
                }
                _ => panic!("unexpected account call {method}"),
            }))
        })
    }));
    SWITCHES.with(|state| {
        *state.borrow_mut() = Switches {
            times: prior,
            requests: 0,
        }
    });
    scratch(
        name,
        r#"{
        "capability":"account_auto_switch","armed":["account_auto_switch","account_switch"],
        "view":{"records_in":[[{"category":"usage_limit","state":"waiting_reset",
            "detected_at":1799999000,"interruption_id":"33333333-3333-4333-8333-333333333333"}]]}
    }"#,
        |case| {
            let made = Case::new(case);
            for &now in looks {
                *common::lock(&made.clock) = now;
                let home = std::path::PathBuf::from(&made.paths.home).join("codex");
                let mut seams = autoswitch::live_seams(&made.paths);
                seams.home = Box::new(move || Ok(home.clone()));
                seams.read_real = Box::new(|| panic!("account read"));
                seams.hands.busy = Box::new(|| panic!("busy read"));
                seams.hands.idle = Box::new(|| panic!("idle read"));
                seams.hands.restart = Some(Box::new(|_| panic!("restart")));
                let code = AutoSwitch::new(seams);
                let view = wake_ops::StandView::new(get(case, "view"), made.log.clone());
                made.held
                    .scoped(&mut |scoped| code.look(scoped, &view, now).unwrap());
            }
            made.close();
            Value::Object(Map::new())
        },
    );
    SWITCHES.with(|state| state.borrow().requests)
}

#[test]
#[ignore = "bug hunt: ADVE-9"]
fn a_watcher_restart_does_not_switch_twice_for_the_same_wait() {
    assert_eq!(
        switch_requests("episode", vec![], &[1800000000.0, 1800000060.0]),
        1
    );
}

#[test]
#[ignore = "bug hunt: ADVE-10"]
fn setting_the_clock_back_does_not_reopen_the_ten_switch_allowance() {
    // Ten switches six minutes apart, then a one-hour correction of a fast clock.
    let prior = (1..=10)
        .map(|i| Value::from(1800000000 + 360 * i))
        .collect();
    assert_eq!(switch_requests("clock", prior, &[1800000000.0]), 0);
}

#[path = "../examples/advusage/world.rs"]
#[allow(dead_code)]
mod world;

use car_adv::engine::{supervise::Direct, usage::Bound, usagestop::UsageStop};
use car_adv::statement::Catalogs;
use std::sync::Arc;
use world::{ScriptView, Shared};

#[derive(Debug)]
struct Links;
impl car_config::Links for Links {
    fn is_symlink(&self, path: &std::path::Path) -> bool {
        car_platform::links::is_symlink(path)
    }
}

const THREAD: &str = "11111111-1111-4111-8111-111111111111";

fn stop(made: &Case, shared: &Arc<Shared>) -> UsageStop {
    let held = made.held.clone();
    let mut stop = UsageStop::new(made.paths.clone(), shared.world_of());
    stop.bind_to(Bound::new(Arc::new(move |act| {
        held.scoped(act);
        true
    })));
    stop
}

fn turns(status: &str) -> Map {
    let Value::Object(script) = car_machine::compat::loads(&format!(
        r#"{{
        "source":{{"latest":{{"{THREAD}":{{}}}}}},
        "turns":{{"running":["{THREAD}"],"latest":{{"{THREAD}":{{
            "status":"{status}","ordinal":42,"turn_id":"22222222-2222-4222-8222-222222222222"
        }}}}}}
    }}"#
    ))
    .unwrap() else {
        unreachable!()
    };
    script
}

fn usage_case(name: &str, run: impl FnOnce(&Case, &Arc<Shared>)) -> Vec<Value> {
    let result = scratch(
        name,
        r#"{
        "capability":"usage_pause","now":1800000000.0,
        "armed":["usage_meter","usage_pause"],
        "setup":[["save_meter",[[{"bucket":"codex","window_minutes":300,
            "used_percent":98,"reset_at":1800003600}]],{}]]
    }"#,
        |case| {
            let made = Case::new(case);
            let shared = Shared::new(
                Value::Object(turns("inProgress")),
                Arc::new(Catalogs::new(
                    car_machine::pytext::py_str(get(case, "home")),
                    Box::new(|| "en".to_owned()),
                )),
            );
            run(&made, &shared);
            made.close();
            common::object(vec![("log", shared.take_log())])
        },
    );
    list(get(&result, "log"))
}

fn calls(log: &[Value], name: &str) -> usize {
    log.iter()
        .filter(|entry| list(entry).first() == Some(&Value::from(name)))
        .count()
}

#[test]
#[ignore = "bug hunt: ADVE-6"]
fn a_restart_does_not_resend_an_unconfirmed_after_reset_start() {
    let log = usage_case("restart", |made, shared| {
        made.held
            .state
            .add_continuation(
                &Value::from("a".repeat(64)),
                &Value::from("usage_pause"),
                &Value::from("after_reset"),
                &Value::from(THREAD),
                &Value::from("Continue."),
                &Value::from(42),
                &Value::from(300),
                &Value::Null,
            )
            .unwrap();
        let mut script = turns("interrupted");
        script.insert(
            "ipc".into(),
            car_machine::compat::loads(r#"{"start":["unconfirmed","started"]}"#).unwrap(),
        );
        shared.merge(&script);
        // The first write timed out. Only one second passes and the new turn has not appeared yet.
        for at in [1800003700.0, 1800003701.0] {
            *common::lock(&made.clock) = at;
            stop(made, shared).with(|inner| {
                inner
                    .after_reset(&ScriptView(shared), &mut shared.guards())
                    .unwrap();
            });
        }
    });
    assert_eq!(calls(&log, "ipc.start"), 1, "{log:?}");
}

#[test]
#[ignore = "bug hunt: ADVE-7"]
fn the_stop_skips_a_conversation_switched_off_before_the_errand() {
    let log = usage_case("off", |made, shared| {
        let view = ScriptView(shared);
        stop(made, shared).with(|inner| {
            let (targets, window) = inner.tick_errand(&view).unwrap();
            assert_eq!(targets.len(), 1);
            let mut changed = Map::new();
            changed.insert(
                "view".into(),
                common::object(vec![(
                    "enabled",
                    common::object(vec![(THREAD, Value::Bool(false))]),
                )]),
            );
            shared.merge(&changed);
            inner
                .run(&view, &mut shared.guards(), targets, window)
                .unwrap();
        });
    });
    assert_eq!(calls(&log, "ipc.stop"), 0, "{log:?}");
}

#[test]
#[ignore = "bug hunt: ADVE-8"]
fn an_unreadable_running_list_does_not_silently_consume_the_stop() {
    let log = usage_case("busy", |made, shared| {
        let view = ScriptView(shared);
        let mut busy = Map::new();
        busy.insert(
            "turns".into(),
            car_machine::compat::loads(r#"{"running":{"raise":"TurnsUnavailable"}}"#).unwrap(),
        );
        shared.merge(&busy);
        stop(made, shared).with(|inner| {
            assert!(inner.tick_errand(&view).is_none());
            assert!(inner.core.holding().unwrap());
            shared.merge(&turns("inProgress"));
            *common::lock(&made.clock) += 30.0;
            if let Some((targets, window)) = inner.tick_errand(&view) {
                inner
                    .run(&view, &mut shared.guards(), targets, window)
                    .unwrap();
            }
            if !inner.notices(1800000030.0).is_empty() {
                shared.note(vec![Value::from("notice")]);
            }
        });
    });
    assert!(
        calls(&log, "ipc.stop") == 1 || calls(&log, "notice") == 1,
        "{log:?}"
    );
}
