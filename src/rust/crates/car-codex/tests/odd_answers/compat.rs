//! The compatibility report, its views, what the documents say of a version, and the counts people reported.
use super::*;
use car_codex::compat::{cache, files, probes, report, reported, standing};
use car_codex::system::Platform;
use car_machine::vocab_gen::compat_model as words;

fn whole() -> Map {
    let good: Map = words::CHECKS
        .iter()
        .map(|name| (Str::from(*name), Value::from("PASS")))
        .collect();
    let engine = object(&format!(
        r#"{{"found":true,"version":"codex-cli 0.171.0","signature":[1,2],"path_digest":"{}","candidates":1}}"#,
        "a".repeat(64)
    ));
    let mut whole = object(
        r#"{"format":"codex-auto-resume-compat-report/1","checked_at":1790000000,"product":"0.6.30","engine":null,
        "data":{"bundled":"ok","bundled_sequence":14,"cache":"ok","cache_sequence":15,"cache_origin":"main","fetched_at":1790000000,"source":"cache","expired":false},
        "acting":"structurally_compatible"}"#,
    );
    whole.insert("engine".into(), Value::Object(engine.clone()));
    let capabilities = standing::evaluate(&good, &engine["version"], &[]);
    whole.insert("checks".into(), Value::Object(good));
    whole.insert("capabilities".into(), Value::Object(capabilities));
    whole
}

fn checked(found: Result<Option<Value>, &'static str>) -> String {
    match found {
        Ok(Some(value)) => show(&value),
        Ok(None) => "refused".to_owned(),
        Err(class) => format!("!{class}"),
    }
}

/// Only what an odd field moved: the pairs of `text` that `before` does not hold.
fn moved(before: &Value, text: &str) -> String {
    let Some(found) = from_str(text).ok().and_then(|each| each.into_object().ok()) else {
        return text.to_owned();
    };
    let Value::Object(before) = before else {
        return show(&Value::Object(found));
    };
    let gone: Vec<&str> = before
        .keys()
        .filter(|key| !found.contains_key(*key))
        .filter_map(Str::as_str)
        .collect();
    let now: Map = found
        .into_iter()
        .filter(|(key, value)| before.get(key) != Some(value))
        .collect();
    format!("-{gone:?} +{}", show(&Value::Object(now)))
}

#[test]
fn a_report_is_validated_and_shown_as_it_was() {
    let mut lines = Vec::new();
    let base = whole();
    let plain = report::validate_report(&Value::Object(base.clone()), None)
        .unwrap()
        .expect("a whole report")
        .to_value();
    lines.push(format!("whole {}", show(&plain)));
    let view = report::view_of(&plain);
    lines.push(format!("view {}", show(&view)));
    lines.push(format!("mcp {}", show(&report::mcp_view(&view).unwrap())));
    let mut say = |name: String, row: Map| {
        let found = checked(
            report::validate_report(&Value::Object(row), Some(1_790_000_100.0))
                .map(|found| found.map(|report| report.to_value())),
        );
        lines.push(format!("{name} {}", moved(&plain, &found)));
    };
    for key in base.keys().filter_map(Str::as_str) {
        for (name, value) in odd() {
            say(format!("{key}={name}"), with(&base, key, &value));
        }
    }
    let nested = |outer: &str, key: &str, value: &Option<Value>| {
        let mut row = base.clone();
        let inner = row[outer].clone().into_object().unwrap();
        row.insert(outer.into(), Value::Object(with(&inner, key, value)));
        row
    };
    for (outer, keys) in [
        (
            "engine",
            vec!["found", "version", "signature", "path_digest", "candidates"],
        ),
        (
            "data",
            vec![
                "bundled",
                "bundled_sequence",
                "cache",
                "cache_sequence",
                "cache_origin",
                "fetched_at",
                "source",
                "expired",
            ],
        ),
        (
            "checks",
            vec![
                "queue_flags",
                "history_schema",
                "app_server_matched",
                "protocol_queue_add_method",
                "documented_history_read",
            ],
        ),
        (
            "capabilities",
            vec![
                "engine_present",
                "exact_thread_recovery",
                "goal_continuation",
                "later",
            ],
        ),
    ] {
        for key in keys {
            for (name, value) in odd() {
                say(format!("{outer}.{key}={name}"), nested(outer, key, &value));
            }
            for word in [
                "PASS",
                "FAIL",
                "UNAVAILABLE",
                "UNKNOWN",
                "NOT_APPLICABLE",
                "0.171.0",
                "file",
                "superseded",
                "none",
            ] {
                say(
                    format!("{outer}.{key}={word}"),
                    nested(outer, key, &Some(Value::from(word))),
                );
            }
        }
    }
    let entry = base["capabilities"].clone().into_object().unwrap()["queue_withdraw"]
        .clone()
        .into_object()
        .unwrap();
    for key in [
        "state",
        "reason",
        "source",
        "tier",
        "registry_reason",
        "later",
    ] {
        for (name, value) in odd() {
            say(
                format!("entry.{key}={name}"),
                nested(
                    "capabilities",
                    "queue_withdraw",
                    &Some(Value::Object(with(&entry, key, &value))),
                ),
            );
        }
        for word in [
            "VERIFIED",
            "CHECKED",
            "INCOMPATIBLE",
            "UNKNOWN",
            "registry_verified",
            "registry_incompatible",
            "local_check_unavailable",
            "bundled",
            "unsupported",
            "schema_changed",
        ] {
            say(
                format!("entry.{key}={word}"),
                nested(
                    "capabilities",
                    "queue_withdraw",
                    &Some(Value::Object(with(&entry, key, &Some(Value::from(word))))),
                ),
            );
        }
    }
    for text in [
        r#"{"state":"VERIFIED","reason":"registry_verified","source":"bundled","tier":"conservative"}"#,
        r#"{"state":"INCOMPATIBLE","reason":"registry_incompatible","source":"cache","tier":"conservative","registry_reason":"schema_changed"}"#,
        r#"{"state":"UNKNOWN","reason":"local_check_unavailable","source":"local","tier":"conservative","registry_reason":null}"#,
    ] {
        for name in ["exact_thread_recovery", "queue_withdraw"] {
            say(
                format!("{name}={text}"),
                nested("capabilities", name, &Some(json(text))),
            );
        }
    }
    for signature in ["[1]", "[1,-1]", "[1.0,2]", "[0,0]", "[true,1]"] {
        say(
            format!("signature={signature}"),
            nested("engine", "signature", &Some(json(signature))),
        );
    }

    // A view another program hands back can be odd as well.
    let shown = view.clone().into_object().unwrap();
    let whole_view = report::mcp_view(&view).unwrap();
    let mut told = |name: String, view: Value| {
        let found = checked(report::mcp_view(&view).map(Some));
        lines.push(format!("mcp {name} {}", moved(&whole_view, &found)));
    };
    for key in shown.keys().filter_map(Str::as_str) {
        for (name, value) in odd() {
            told(
                format!("{key}={name}"),
                Value::Object(with(&shown, key, &value)),
            );
        }
    }
    for key in ["cache", "cache_sequence", "source", "bundled_sequence"] {
        for (name, value) in odd() {
            let mut row = shown.clone();
            let inner = row["data"].clone().into_object().unwrap();
            row.insert("data".into(), Value::Object(with(&inner, key, &value)));
            told(format!("data.{key}={name}"), Value::Object(row));
        }
    }
    for key in ["state", "reason"] {
        for (name, value) in odd() {
            let mut row = shown.clone();
            row.insert(
                "capabilities".into(),
                Value::Object(Map::from([
                    (
                        Str::from("queue_withdraw"),
                        Value::Object(with(&entry, key, &value)),
                    ),
                    (Str::from("later"), Value::from(1)),
                ])),
            );
            told(format!("entry.{key}={name}"), Value::Object(row));
        }
    }
    for (name, value) in odd() {
        told(format!("bare {name}"), value.unwrap_or(Value::Null));
    }
    for status in [
        "absent",
        "invalid",
        "stale",
        "engine_changed",
        "ok",
        "later",
    ] {
        for engine in [None, Some(&Value::Null), Some(&base["engine"])] {
            let found = report::unusable_view(status, base["data"].clone(), Value::from(5), engine);
            lines.push(format!("unusable {status} {}", moved(&view, &show(&found))));
        }
    }
    held("report", &lines);
}

fn document(state: &str) -> car_machine::compat::model::Document {
    let text = format!(
        r#"{{"format":"codex-auto-resume-compat/1","sequence":2,"min_product":"0.6.5",
        "published_at":"2025-01-01T00:00:00Z","expires_at":"2030-01-03T00:00:00Z",
        "engines":[{{"version":"codex-cli 0.171.0","capabilities":{{"exact_thread_recovery":{state},"queue_withdraw":{{"state":"INCOMPATIBLE","reason":"schema_changed"}}}}}}],
        "advisories":[{{"id":"CAR-2026-0001","match":{{"version_lt":"0.150.0"}},"capabilities":["usage_probe"],"state":"INCOMPATIBLE","reason":"protocol_changed"}}]}}"#
    );
    car_codex::compat::validate_document(&json(&text))
        .unwrap_or_else(|refused| panic!("{}", refused.code))
}

#[test]
fn local_checks_and_documents_decide_as_they_did() {
    let mut lines = Vec::new();
    let good = whole()["checks"].clone().into_object().unwrap();
    let version = Value::from("codex-cli 0.171.0");
    let bad = document(r#"{"state":"INCOMPATIBLE","reason":"queue_interface_changed"}"#);
    let checked = document(r#"{"state":"CHECKED","evidence":["docs/evidence/live/one.json"]}"#);
    let plain = Value::Object(standing::evaluate(&good, &version, &[]));
    lines.push(format!("plain {}", show(&plain)));
    for name in words::CHECKS.iter().chain(&standing::BETA_CHECKS) {
        let known = ["PASS", "FAIL", "UNAVAILABLE", "NOT_APPLICABLE", "UNKNOWN"]
            .map(|word| (word, Some(Value::from(word))));
        for (word, value) in odd().into_iter().chain(known) {
            let checks = with(&good, name, &value);
            let found = Value::Object(standing::evaluate(&checks, &version, &[]));
            lines.push(format!(
                "{name}={word} {} {:?}",
                moved(&plain, &show(&found)),
                standing::aggregate(&found, &standing::SEND_GATE)
            ));
        }
    }
    let mut second = good.clone();
    second.insert("queue_flags".into(), Value::from("FAIL"));
    second.insert(standing::QUEUE_ADD_CHECK.into(), Value::from("PASS"));
    for (name, document) in [("bad", &bad), ("checked", &checked)] {
        for allowed in [true, false] {
            for (route, checks) in [("first", &good), ("second", &second)] {
                for version in [
                    "codex-cli 0.171.0",
                    "codex-cli 0.140.0",
                    "codex-cli 0.150.0",
                    "x",
                ] {
                    let version = Value::from(version);
                    let sources = [("bundled", Some(document), allowed), ("cache", None, true)];
                    let found = Value::Object(standing::evaluate(checks, &version, &sources));
                    lines.push(format!(
                        "{name} {allowed} {route} {} {} {} {}",
                        show(&version),
                        moved(&plain, &show(&found)),
                        standing::accepted_word(&version, &sources),
                        standing::accepted_word_on(&version, &sources, true)
                    ));
                }
            }
        }
    }
    let gate = |value: Value| Value::Object(Map::from([(Str::from("engine_present"), value)]));
    for (name, value) in odd() {
        let value = value.unwrap_or(Value::Null);
        lines.push(format!(
            "aggregate {name} {:?} {:?}",
            standing::aggregate(&gate(value.clone()), &["engine_present"]),
            standing::aggregate(
                &gate(Value::Object(Map::from([(
                    Str::from("state"),
                    value.clone()
                )]))),
                &["engine_present"]
            )
        ));
        lines.push(format!(
            "combine {name} {} {}",
            standing::combine(&[&value]),
            cache::coerce(&value)
        ));
    }
    held("standing", &lines);
}

#[test]
fn an_engine_a_cache_and_reported_counts_are_read_as_they_were() {
    let mut lines = Vec::new();
    let system = Platform::new();
    let kept = object(
        r#"{"official_location":"PASS","version_runs":"PASS","queue_flags":"FAIL","version":"codex-cli 0.171.0","signature":[1,2]}"#,
    );
    let mut found = |name: String, discovery: &[(String, Value)]| {
        let line = match probes::engine_from_discovery(&system, discovery, None) {
            // The digest is of a path of no engine, alike on every PC.
            Ok((checks, engine)) => format!("{} {}", show(&Value::Object(checks)), show(&engine)),
            Err(error) => format!("!{}", error.class()),
        };
        lines.push(format!("engine {name} {line}"));
    };
    let path = |name: &str| format!("C:\\scratch-odd-answers\\{name}.exe");
    found("none".into(), &[]);
    for key in [
        "official_location",
        "version_runs",
        "queue_flags",
        "version",
        "signature",
    ] {
        for (name, value) in odd() {
            let row = Value::Object(with(&kept, key, &value));
            found(format!("one {key}={name}"), &[(path("a"), row.clone())]);
            if key != "signature" {
                found(
                    format!("two {key}={name}"),
                    &[(path("a"), Value::Object(kept.clone())), (path("b"), row)],
                );
            }
        }
    }
    for (name, value) in odd() {
        let value = value.unwrap_or(Value::Null);
        found(format!("bare {name}"), &[(path("a"), value.clone())]);
        found(
            format!("both {name}"),
            &[(path("a"), value.clone()), (path("b"), value)],
        );
    }

    let folder =
        std::env::temp_dir().join(format!("car-odd-answers-compat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let text = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let (file, given) = (text("cache.json"), text("given.json"));
    let raw = r#"{"format":"codex-auto-resume-compat/1","sequence":2,"min_product":"0.6.5","published_at":"2025-01-01T00:00:00Z","expires_at":"2030-01-03T00:00:00Z"}"#;
    let envelope = object(&format!(
        r#"{{"format":"{}","fetched_at":1790000000,"origin":"main","document":{raw}}}"#,
        words::CACHE_FORMAT
    ));
    let mut say = |name: String, held: cache::Cache| {
        lines.push(format!(
            "cache {name} {} {}",
            held.unreadable,
            show(&held.to_value())
        ));
    };
    say(
        "absent".into(),
        cache::read_cache(&file, None, "0.6.30", 1.79e9),
    );
    for key in ["format", "fetched_at", "origin", "document"] {
        for (name, value) in odd() {
            std::fs::write(&file, show(&Value::Object(with(&envelope, key, &value)))).unwrap();
            say(
                format!("{key}={name}"),
                cache::read_cache(&file, None, "0.6.30", 1.79e9),
            );
        }
    }
    std::fs::write(&file, show(&Value::Object(envelope))).unwrap();
    for now in [1.73e9, 1.79e9, 1.99e9] {
        say(
            format!("at {now}"),
            cache::read_cache(&file, None, "0.6.30", now),
        );
    }
    say(
        "old product".into(),
        cache::read_cache(&file, None, "0.6.1", 1.79e9),
    );
    std::fs::remove_file(&file).unwrap();
    for (name, body, origin) in [
        ("bad", "{", "file"),
        ("good", raw, "file"),
        ("again", raw, "main"),
        ("where", raw, "elsewhere"),
    ] {
        std::fs::write(&given, body).unwrap();
        for (kind, file_name) in [
            ("json", Some(given.as_str())),
            ("txt", Some("x.txt")),
            ("none", None),
        ] {
            let found = cache::import_document(
                &text("none.json"),
                &file,
                &|| true,
                file_name,
                &Value::from(origin),
                "0.6.30",
                1.79e9,
            );
            lines.push(format!("import {name} {kind} {}", show(&found)));
        }
    }
    let counts = r#"{"format":"codex-auto-resume-reported/1","versions":[{"version":"codex-cli 0.171.0","reports":3,"worked":2,"failed":1,"neither":0,"both":0}]}"#;
    let row = object(counts)["versions"].clone();
    let Value::Array(rows) = &row else {
        unreachable!()
    };
    let entry = rows[0].clone().into_object().unwrap();
    for key in ["version", "reports", "worked", "both", "later"] {
        for (name, value) in odd() {
            let mut held = object(counts);
            held.insert(
                "versions".into(),
                Value::Array(vec![Value::Object(with(&entry, key, &value))]),
            );
            lines.push(format!(
                "reported {key}={name} {:?}",
                reported::parse(show(&Value::Object(held)).as_bytes())
                    .map_err(|refused| refused.code)
            ));
        }
    }
    let table = text("reported.json");
    let bare = Value::from("0.171.0");
    lines.push(format!(
        "lookup missing {}",
        show(
            &reported::lookup(car_machine::pyval::text(&bare), &table)
                .unwrap()
                .to_value()
        )
    ));
    std::fs::write(&table, counts).unwrap();
    for (name, value) in odd().into_iter().chain([
        ("bare", Some(bare.clone())),
        ("other", Some(Value::from("codex-cli 0.172.0"))),
    ]) {
        let version = value.unwrap_or(Value::Null);
        lines.push(format!(
            "lookup {name} {}",
            show(
                &reported::lookup(car_machine::pyval::text(&version), &table)
                    .unwrap()
                    .to_value()
            )
        ));
    }
    std::fs::write(text("broken.json"), "{").unwrap();
    lines.push(format!(
        "lookup broken {}",
        show(
            &reported::lookup(car_machine::pyval::text(&bare), &text("broken.json"))
                .unwrap()
                .to_value()
        )
    ));
    assert_eq!(files::signature(&text("away")), Ok(Value::Null));
    let _ = std::fs::remove_dir_all(&folder);
    held("registry", &lines);
}

#[test]
fn of_several_checks_the_worst_one_counts() {
    // The worst first; a word that is no result counts as one that could not be read.
    let order = ["FAIL", "UNAVAILABLE", "NOT_APPLICABLE", "PASS"];
    for (worse, first) in order.iter().enumerate() {
        for second in &order[worse..] {
            let (one, two) = (Value::from(*first), Value::from(*second));
            assert_eq!(standing::combine(&[&one, &two]), *first, "{second}");
            assert_eq!(standing::combine(&[&two, &one]), *first, "{second}");
        }
    }
    let (odd, failed, passed) = (
        Value::from("BROKEN"),
        Value::from("FAIL"),
        Value::from("PASS"),
    );
    assert_eq!(standing::combine(&[&odd, &passed]), "UNAVAILABLE");
    assert_eq!(standing::combine(&[&odd, &failed]), "FAIL");
}
