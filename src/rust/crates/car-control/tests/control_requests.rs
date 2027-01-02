//! What a person can ask of a recovery, asked with every kind of odd argument and over every kind of record, and the
//! listings and the status read over damaged state. The answers were recorded before the requests had types of their
//! own (tests/data/control_requests_*.txt).

mod answers;
mod twin_common;

use answers::{Answers, NOW, key, open, record, state_file, thread};
use car_control::host::{Boot, Raised};
use car_machine::json::Value;

const ODD: &[&str] = &[
    "null",
    "false",
    "true",
    "0",
    "1",
    "-0.0",
    "1.5",
    "1e400",
    "123456789012345678901234567890",
    "\"\"",
    "\" \"",
    "\"\\ud800\"",
    "\"nobody\"",
    "[]",
    "[1]",
    "{}",
    "{\"a\":1}",
];

const STATES: &[(usize, &[(&str, &str)])] = &[
    (1, &[]),
    (
        2,
        &[("category", "'network_transient'"), ("reset_at", "NULL")],
    ),
    (
        3,
        &[
            ("state", "'submitting'"),
            ("last_claim_at", "1789999000"),
            ("submitted_at", "1789999000"),
        ],
    ),
    (
        4,
        &[
            ("state", "'queued'"),
            ("submitted_at", "1789999001.0"),
            ("first_queued_at", "1789999001.5"),
        ],
    ),
    (
        5,
        &[
            ("state", "'turn_started'"),
            ("submitted_at", "1789999001.0"),
            ("recovery_turn_id", "'0a1b2c3d-0004-7000-8000-000000000005'"),
            ("turn_started_at", "1789999002.0"),
        ],
    ),
    (
        6,
        &[
            ("state", "'recovered'"),
            ("submitted_at", "1789999001.0"),
            ("recovery_turn_id", "'0a1b2c3d-0004-7000-8000-000000000006'"),
            ("turn_started_at", "1789999002.0"),
            ("outcome_at", "1789999003.0"),
            ("recovery_turn_status", "'completed'"),
        ],
    ),
    (
        7,
        &[
            ("state", "'retry_budget_exhausted'"),
            ("outcome_at", "1789999003.0"),
        ],
    ),
    (
        8,
        &[
            ("state", "'no_progress_exhausted'"),
            ("cancel_requested", "1"),
            ("budget_resets", "2"),
        ],
    ),
    (
        9,
        &[
            ("state", "'retry_budget_exhausted'"),
            ("budget_resets", "7"),
        ],
    ),
    (
        10,
        &[
            ("state", "'retry_budget_exhausted'"),
            ("submitted_at", "1789999001.0"),
        ],
    ),
    (11, &[("cancel_requested", "1")]),
    (12, &[("hold", "'notify_only'")]),
    (13, &[("not_before", "1790009000.0")]),
    (
        14,
        &[
            ("state", "'submission_unknown'"),
            ("last_claim_at", "1789999000.0"),
            ("outcome_at", "1789999500.0"),
        ],
    ),
    (
        15,
        &[("gate_eval", "'{bad'"), ("gate_eval_at", "1789999400.0")],
    ),
    (
        16,
        &[
            (
                "gate_eval",
                "'{\"consent\":[\"BLOCK\",\"observe_only\"],\"other\":[\"PASS\",\"x\"]}'",
            ),
            ("gate_eval_at", "1789999400.0"),
            ("context_tokens", "123456"),
        ],
    ),
    (
        17,
        &[("not_before", "1790009000.0"), ("reset_at", "1789990000.0")],
    ),
    (18, &[("user_joined", "1"), ("after_user_work", "1")]),
    (19, &[]),
];

fn seeded(name: &str) -> twin_common::Made {
    let made = twin_common::made(name);
    let mut first = Answers::new(&made);
    first.ask(&made.control, "enabled", "{\"enabled\":true}");
    for (n, changes) in STATES {
        record(&made, *n, changes);
    }
    // The last is a continuation of the first.
    open(&made)
        .execute(
            "UPDATE interruptions SET chain_origin_id = ?1, parent_interruption_id = ?1, chain_continuations = 1 \
             WHERE interruption_id = ?2",
            [key(1), key(19)],
        )
        .unwrap();
    made
}

const BY_RECORD: &[(&str, &str)] = &[
    ("timeline", ""),
    ("once-words", ""),
    ("once-words", ",\"text\":\"go on\""),
    ("once-words", ",\"text\":null"),
    ("interruption-recovery", ",\"enabled\":false"),
    ("interruption-recovery", ",\"enabled\":true"),
    ("thread-tier", ",\"tier\":\"ask_first\""),
    ("project-rule", ",\"always\":true"),
    ("postpone", ",\"minutes\":30"),
    ("postpone", ",\"until\":1790000001"),
    ("unpostpone", ""),
    ("release-hold", ""),
    ("retry-now", ""),
    ("reset-budget", ""),
    ("cancel", ""),
];

#[test]
fn a_request_with_an_odd_identity_is_refused_as_before() {
    let made = seeded("requests-ids");
    let mut answers = Answers::new(&made);
    let control = &made.control;
    for (command, rest) in BY_RECORD {
        let good = format!("\"thread_id\":\"{}\"", thread(1));
        answers.ask(control, command, &format!("{{{good}{rest}}}"));
        for odd in ODD {
            let argument = format!("{{\"interruption_id\":{odd},{good}{rest}}}");
            answers.ask(control, command, &argument);
        }
        for near in [
            key(1).replace('1', "A"),
            format!(" {} ", key(1)),
            key(99),
            "f".repeat(5000),
        ] {
            let argument = format!("{{\"interruption_id\":\"{near}\",{good}{rest}}}");
            answers.ask(control, command, &argument);
        }
        let good = format!("\"interruption_id\":\"{}\"", key(14));
        answers.ask(control, command, &format!("{{{good}{rest}}}"));
        for odd in ODD {
            let argument = format!("{{{good},\"thread_id\":{odd}{rest}}}");
            answers.ask(control, command, &argument);
        }
        for near in [
            thread(14).to_uppercase(),
            thread(14).replace('-', ""),
            thread(1),
        ] {
            let argument = format!("{{{good},\"thread_id\":\"{near}\"{rest}}}");
            answers.ask(control, command, &argument);
        }
    }
    for (command, rest) in [
        ("cancel-thread", ""),
        ("thread-enabled", ",\"enabled\":false"),
    ] {
        answers.ask(control, command, "{}");
        for odd in ODD {
            answers.ask(control, command, &format!("{{\"thread_id\":{odd}{rest}}}"));
        }
        let thread = thread(2);
        for near in [thread.to_uppercase(), thread] {
            answers.ask(
                control,
                command,
                &format!("{{\"thread_id\":\"{near}\"{rest}}}"),
            );
        }
    }
    answers.held(
        "control_requests_ids",
        include_str!("data/control_requests_ids.txt"),
    );
}

#[test]
fn every_request_over_every_record_answers_and_writes_as_before() {
    let mut answers: Option<Answers> = None;
    for wakes in [None, Some(false), Some(true)] {
        let made = seeded(&format!("requests-rows-{wakes:?}").replace(['(', ')'], "-"));
        *made.host.wakes.lock().unwrap() = wakes;
        let mut found = Answers::new(&made);
        found.head(&format!("a signal answers {wakes:?}"));
        for (command, rest) in BY_RECORD {
            for (n, _) in STATES {
                let argument = format!(
                    "{{\"interruption_id\":\"{}\",\"thread_id\":\"{}\"{rest}}}",
                    key(*n),
                    thread(*n)
                );
                found.ask(&made.control, command, &argument);
            }
        }
        found.ask(&made.control, "pending", "{}");
        found.ask(&made.control, "history", "{}");
        found.ask(&made.control, "cancel-all", "{}");
        found.ask(&made.control, "clear-history", "{}");
        found.ask(&made.control, "history", "{}");
        found.table(
            &made,
            "SELECT interruption_id, state, cancel_requested, last_error, next_retry_at, not_before, hold, \
             outcome_at, budget_resets, history_hidden_at FROM interruptions ORDER BY interruption_id",
        );
        found.table(
            &made,
            // A conversation's switch is dated by this PC's clock.
            "SELECT CASE code WHEN 'thread_enabled' THEN 0 ELSE at END, interruption_id, code, from_state, to_state, reason, actor, value FROM events ORDER BY event_id",
        );
        match &mut answers {
            Some(all) => all.append(found),
            None => answers = Some(found),
        }
    }
    answers.unwrap().held(
        "control_requests_rows",
        include_str!("data/control_requests_rows.txt"),
    );
}

#[test]
fn an_odd_time_tier_or_switch_is_refused_as_before() {
    let made = seeded("requests-odd");
    let mut answers = Answers::new(&made);
    let control = &made.control;
    let named = format!(
        "\"interruption_id\":\"{}\",\"thread_id\":\"{}\"",
        key(2),
        thread(2)
    );
    for (command, field) in [
        ("postpone", "until"),
        ("postpone", "preset"),
        ("postpone", "minutes"),
        ("thread-tier", "tier"),
        ("once-words", "text"),
        ("project-rule", "always"),
        ("interruption-recovery", "enabled"),
        ("thread-enabled", "enabled"),
    ] {
        answers.ask(control, command, &format!("{{{named}}}"));
        for odd in ODD {
            answers.ask(control, command, &format!("{{{named},\"{field}\":{odd}}}"));
        }
    }
    for rest in [
        "\"preset\":\"in_1_hour\"",
        "\"preset\":\"30_minutes\"",
        "\"preset\":\"3_hours\"",
        "\"preset\":\"tomorrow_morning\"",
        "\"minutes\":-1",
        "\"minutes\":1",
        "\"minutes\":100000",
        "\"minutes\":30,\"until\":null,\"preset\":null",
        "\"minutes\":30,\"until\":1790009000",
        "\"until\":1789999999.5",
        "\"until\":1790000000",
        "\"until\":1790000000.5",
        "\"until\":1790604800",
        "\"until\":1790604801",
    ] {
        answers.ask(control, "postpone", &format!("{{{named},{rest}}}"));
    }
    for tier in [
        "automatic",
        "objection_window",
        "ask_first",
        "notify_only",
        "Automatic",
    ] {
        answers.ask(
            control,
            "thread-tier",
            &format!("{{{named},\"tier\":\"{tier}\"}}"),
        );
        answers.ask(
            control,
            "thread-tier",
            &format!("{{\"thread_id\":\"{}\",\"tier\":\"{tier}\"}}", thread(2)),
        );
    }
    answers.ask(control, "statistics", "{}");
    for odd in ODD.iter().chain(&["7", "7.0", "0.5", "3650"]) {
        answers.ask(control, "statistics", &format!("{{\"days\":{odd}}}"));
    }
    answers.held(
        "control_requests_odd",
        include_str!("data/control_requests_odd.txt"),
    );
}

#[test]
fn a_retry_reads_usage_only_where_the_settings_let_it() {
    let mut answers: Option<Answers> = None;
    for (name, settings, thread_on) in [
        ("plain", "{}", true),
        ("conversation", "{}", false),
        ("observe", "{\"observe_only\":true}", true),
        (
            "quiet",
            "{\"quiet_hours\":true,\"quiet_hours_start\":\"00:00\",\"quiet_hours_end\":\"23:59\"}",
            true,
        ),
        ("damaged", "{\"observe_only\":", true),
        ("list", "[]", true),
        ("odd", "{\"observe_only\":\"yes\",\"quiet_hours\":7}", true),
    ] {
        for policy in ["none", "paused", "observe"] {
            let made = seeded(&format!("requests-usage-{name}-{policy}"));
            *made.host.wakes.lock().unwrap() = Some(true);
            {
                let mut held = made.host.policy.lock().unwrap();
                held.disable_auto_resume = policy == "paused";
                held.force_observe_only = policy == "observe";
            }
            std::fs::write(made.control.settings_path(), settings).unwrap();
            let mut found = Answers::new(&made);
            found.head(&format!("{name} {settings} {policy}"));
            if !thread_on {
                for n in [1, 13, 19] {
                    let argument = format!("{{\"thread_id\":\"{}\",\"enabled\":false}}", thread(n));
                    found.ask(&made.control, "thread-enabled", &argument);
                }
            }
            for n in [1, 2, 12, 13, 17, 19] {
                let argument = format!("{{\"interruption_id\":\"{}\"}}", key(n));
                found.ask(&made.control, "retry-now", &argument);
            }
            for actor in ["mcp", "gui"] {
                let said = match made.control.request_retry_now(&Value::from(key(1)), actor) {
                    Ok(reply) => reply,
                    Err(failure) => Value::from(format!("{failure:?}")),
                };
                found.value(actor, &said);
            }
            *made.host.judge.lock().unwrap() =
                Some(|_| Ok((Value::from("rechecked"), Value::Null)));
            found.ask(&made.control, "rescan", "{}");
            found.ask(&made.control, "enabled", "{\"enabled\":true}");
            found.ask(&made.control, "enabled", "{\"enabled\":false}");
            found.ask(&made.control, "rescan", "{}");
            found.ask(&made.control, "status", "{}");
            match &mut answers {
                Some(all) => all.append(found),
                None => answers = Some(found),
            }
        }
    }
    answers.unwrap().held(
        "control_requests_usage",
        include_str!("data/control_requests_usage.txt"),
    );
}

#[test]
fn a_rescan_keeps_every_kind_of_verdict_apart() {
    let mut answers: Option<Answers> = None;
    for wakes in [None, Some(true)] {
        let made = seeded(&format!("requests-rescan-{}", wakes.is_some()));
        *made.host.wakes.lock().unwrap() = wakes;
        let mut found = Answers::new(&made);
        found.head(&format!("a signal answers {wakes:?}"));
        found.ask(&made.control, "rescan", "{}");
        // By the last digit of the id.
        *made.host.judge.lock().unwrap() = Some(|digit| {
            Ok(match digit {
                '1' => (Value::from("retired"), Value::from("later_turn_exists")),
                '2' => (Value::from("rechecked"), Value::from("not a reason")),
                'c' => (Value::from("unresolved"), Value::from("unreadable")),
                'd' => (Value::from("something"), Value::from(4)),
                'f' => (Value::Null, Value::Null),
                '0' => (Value::from(3), Value::from("x")),
                _ => return Err(Raised::new("OSError", "gone")),
            })
        });
        found.ask(&made.control, "rescan", "{}");
        for (actor, usage) in [("gui", false), ("watcher", true)] {
            let said = match made.control.rescan(actor, usage) {
                Ok(reply) => reply,
                Err(failure) => Value::from(format!("{failure:?}")),
            };
            found.value(actor, &said);
        }
        found.table(
            &made,
            "SELECT interruption_id, code, from_state, to_state, reason, actor FROM events ORDER BY event_id",
        );
        match &mut answers {
            Some(all) => all.append(found),
            None => answers = Some(found),
        }
    }
    answers.unwrap().held(
        "control_requests_rescan",
        include_str!("data/control_requests_rescan.txt"),
    );
}

/// Every surface that reads the state, over one more damage at a time.
fn read(answers: &mut Answers, made: &twin_common::Made) {
    for command in ["status", "pending", "history", "dashboard"] {
        answers.ask(&made.control, command, "{}");
    }
    let one = format!(
        "{{\"interruption_id\":\"{}\",\"thread_id\":\"{}\"",
        key(1),
        thread(1)
    );
    answers.ask(&made.control, "timeline", &format!("{one}}}"));
    answers.ask(&made.control, "retry-now", &format!("{one}}}"));
    answers.ask(&made.control, "unpostpone", &format!("{one}}}"));
    answers.ask(&made.control, "enabled", "{\"enabled\":false}");
}

#[test]
fn damaged_state_is_told_apart_as_before() {
    let mut answers: Option<Answers> = None;
    for (name, damage) in [
        ("whole", ""),
        (
            "a reset as text",
            "UPDATE interruptions SET reset_at='soon' WHERE rowid=1",
        ),
        (
            "a reset without end",
            "UPDATE interruptions SET reset_at=9e999 WHERE rowid=1",
        ),
        (
            "a state nobody knows",
            "UPDATE interruptions SET state='odd' WHERE rowid=1",
        ),
        (
            "a state in bytes",
            "UPDATE interruptions SET state=x'00ff' WHERE rowid=1",
        ),
        ("an empty gate", "UPDATE interruptions SET gate_eval=''"),
        (
            "a gate that is a list",
            "UPDATE interruptions SET gate_eval='[1]'",
        ),
        (
            "resets beyond a number",
            "UPDATE interruptions SET budget_resets=9223372036854775807",
        ),
        (
            "a home of its own",
            "UPDATE interruptions SET home_key='ab' WHERE rowid=1",
        ),
        (
            "no origin",
            "UPDATE interruptions SET chain_origin_id='' WHERE rowid=1",
        ),
        ("odd events", "UPDATE events SET to_state=NULL, reason=5"),
        ("no settings row", "DELETE FROM settings"),
        (
            "a tier nobody knows",
            "INSERT INTO threads (thread_id, enabled, tier) VALUES ('0a1b2c3d-0001-7000-8000-000000000001', 0, 'odd')",
        ),
        ("a newer state", "PRAGMA user_version=99"),
        ("no table", "DROP TABLE interruptions"),
        ("no events", "DROP TABLE events"),
    ] {
        let made = seeded(&format!("requests-damage-{}", name.replace(' ', "-")));
        if !damage.is_empty() {
            // What no writer of this product can store, as a damaged file holds it.
            open(&made)
                .execute_batch(&format!("PRAGMA ignore_check_constraints=1; {damage}"))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        let mut found = Answers::new(&made);
        found.head(name);
        read(&mut found, &made);
        match &mut answers {
            Some(all) => all.append(found),
            None => answers = Some(found),
        }
    }
    for (name, bytes) in [
        ("an empty file", &b""[..]),
        (
            "not a database",
            &b"never a database, whatever its name says it is"[..],
        ),
    ] {
        let made = twin_common::made(&format!("requests-damage-{}", name.replace(' ', "-")));
        std::fs::write(state_file(&made), bytes).unwrap();
        let mut found = Answers::new(&made);
        found.head(name);
        read(&mut found, &made);
        answers.as_mut().unwrap().append(found);
    }
    answers.unwrap().held(
        "control_requests_damage",
        include_str!("data/control_requests_damage.txt"),
    );
}

#[test]
fn an_odd_heartbeat_self_check_or_power_file_reads_as_before() {
    let made = seeded("requests-heartbeat");
    let mut answers = Answers::new(&made);
    let control = &made.control;
    *made.host.boot.lock().unwrap() = Boot {
        sign_in: Some("0123456789abcdef".into()),
        booted_at: Some(NOW - 5000.0),
    };
    open(&made)
        .execute_batch(
            "INSERT INTO watcher_status (singleton, pid, session_id, started_at, last_tick_at, last_tick_ok, \
             engine_state, code_version) VALUES (1, 77, 's', 1789990000.0, 1789999990.0, 1, 'verified', '0.6.30')",
        )
        .unwrap();
    let columns = |changes: &str| {
        open(&made)
            .execute_batch(&format!("UPDATE watcher_status SET {changes}"))
            .unwrap();
    };
    let good = "pid=77, started_at=1789990000.0, last_tick_at=1789999990.0, last_tick_ok=1, engine_state='verified', \
                code_version='0.6.30', usage=NULL, usage_at=NULL, awake_since=NULL, memory_peak=NULL, end_mark=NULL, \
                ended_at=NULL, sign_in=NULL, booted_at=NULL, homes=NULL";
    for changes in [
        "pid=77",
        "last_tick_at=0.0",
        "last_tick_at=1789999820.0",
        "last_tick_at=1789999819.0",
        "last_tick_at=1789999821",
        "last_tick_at='late'",
        "last_tick_at=9e999",
        "started_at='x', pid='x', last_tick_ok='', code_version=3, engine_state='odd'",
        "usage='{', usage_at=1789999000.0",
        "usage='[{\"bucket\":\"codex\",\"window\":\"primary\",\"used_percent\":12.5,\"window_minutes\":300,\"resets_at\":1790001000}]', usage_at=1789999000.0",
        "awake_since=1789999000.0, memory_peak=123456789",
        "memory_peak=-4, awake_since='x'",
        "end_mark='clean', ended_at=1789999100.0",
        "end_mark='memory_guard', ended_at=NULL",
        "end_mark='running', sign_in='0123456789abcdef', booted_at=1789995000.0",
        "end_mark='running', sign_in='0123456789abcdef', booted_at=1789995300.0",
        "end_mark='running', sign_in='0123456789abcdef', booted_at=1789995301.0",
        "end_mark='running', sign_in='0123456789abcdee', booted_at=1789995000.0",
        "end_mark='running', sign_in=NULL, booted_at=1789995000.0",
        "end_mark='unexpected', ended_at=1789999100.0",
        "homes='[]'",
        "homes='{'",
    ] {
        columns(good);
        columns(changes);
        for running in [Some(true), Some(false), None] {
            *made.host.running.lock().unwrap() = running;
            answers.head(&format!("{running:?} {changes}"));
            answers.ask(control, "status", "{}");
        }
    }
    columns(good);
    *made.host.running.lock().unwrap() = Some(true);
    let file = control
        .paths
        .path(car_config::Which::SelfCheckFile)
        .to_path_buf();
    let note = |rest: &str| {
        format!(
            "{{\"format\":\"codex-auto-resume/selfcheck/1\",\"started_at\":1789990000.0{rest}}}"
        )
    };
    for text in [
        "".to_owned(),
        "[".into(),
        "[]".into(),
        "null".into(),
        "[".repeat(3000),
        note(""),
        note(",\"blocked\":\"engine_missing\""),
        note(",\"blocked\":[\"detection_blocked:engine_missing\"]"),
        note(",\"unknown_error\":{\"word\":\"x\",\"count\":2}"),
        note(
            ",\"unknown_label\":{\"kind\":\"originator\",\"word\":\"vscode\",\"count\":2,\"engine\":null,\"pointer\":true}",
        ),
        note(
            ",\"unknown_label\":{\"kind\":\"originator\",\"word\":\"vscode\",\"count\":2,\"pointer\":1}",
        ),
        note(",\"unknown_label\":{\"kind\":\"thread_source\",\"word\":\"x\",\"count\":0}"),
        note(",\"unknown_label\":[]"),
        note(",\"updated_from\":\"0.6.29\",\"layout_untested\":\"0.160.0\""),
        note("").replace("1789990000.0", "1789990000"),
        note("").replace("1789990000.0", "1"),
        note(&format!(",\"x\":\"{}\"", "y".repeat(5000))),
    ] {
        std::fs::write(&file, &text).unwrap();
        answers.head(&text.chars().take(200).collect::<String>());
        answers.ask(control, "status", "{}");
    }
    std::fs::write(&file, b"\xff\xfe").unwrap();
    answers.ask(control, "status", "{}");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    answers.ask(control, "status", "{}");
    std::fs::remove_dir(&file).unwrap();

    let file = control
        .paths
        .path(car_config::Which::PowerActionFile)
        .to_path_buf();
    for text in ["", "{", "{}", "[]", "null", "{\"format\":\"x\"}"] {
        std::fs::write(&file, text).unwrap();
        answers.head(&format!("power file {text}"));
        answers.ask(control, "status", "{}");
        answers.ask(control, "power-action", "{}");
    }
    std::fs::write(&file, " ".repeat(40_000)).unwrap();
    answers.ask(control, "power-action", "{}");
    std::fs::write(&file, b"\xff").unwrap();
    answers.ask(control, "power-action", "{}");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    answers.ask(control, "power-action", "{}");
    answers.held(
        "control_requests_heartbeat",
        include_str!("data/control_requests_heartbeat.txt"),
    );
}
