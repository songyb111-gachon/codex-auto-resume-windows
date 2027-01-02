//! Fingerprints include every byte of each ordered answer or refusal.
use car_machine::json::{self, Map, Options, Value};
use car_machine::localclock::{LocalClock, Tm};
use car_surface::{notice_card, notifier::*, popup::model::*, speech::Speech};
use car_words::l10n;

struct Fixed;
impl LocalClock for Fixed {
    fn localtime(&self, _: f64) -> Result<Tm, &'static str> {
        Ok(Tm {
            year: 2026,
            mon: 12,
            mday: 29,
            hour: 11,
            min: 32,
            sec: 0,
            wday: 1,
        })
    }
    fn mktime(&self, _: i64, _: i64, _: i64, _: i64, _: i64, _: i64) -> Result<f64, &'static str> {
        Ok(100.)
    }
}
fn parse(s: &str) -> Value {
    json::from_str(s).unwrap()
}
struct Answers(u64);
impl Answers {
    fn record(&mut self, answer: Result<Value, &str>) {
        let bytes = match answer {
            Ok(value) => json::to_string(&value, &Options::wire())
                .unwrap_or_else(|e| format!("{e:?} {value:?}")),
            Err(class) => class.into(),
        };
        for b in bytes.bytes().chain([0]) {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(1099511628211);
        }
    }
    fn notice(&mut self, answer: Result<Option<Notice>, &str>, detail: &Value) {
        if let Ok(Some(n)) = &answer {
            let card = notice_card::view(n);
            self.record(Ok(n.to_value()));
            self.record(n.toast_content().map(Value::Object));
            self.record(told(n, detail, None, Value::from(42)));
            self.record(notice_card::texts(&card).map(Value::Array));
            self.record(notice_card::layout(
                &card,
                &Value::Float(1.25),
                &|_, s, _, _| (s.len() as i64 * 6, 19),
                false,
            ));
            self.record(Ok(Value::Object(card)));
        } else {
            self.record(answer.map(|_| Value::Null));
        }
    }
}
fn odd() -> Vec<Value> {
    let mut values = vec![
        Value::from("X".repeat(501)),
        Value::Str(json::Str::from_code_points([0xd800]).unwrap()),
    ];
    for s in [
        "null",
        "true",
        "0",
        "{}",
        "[]",
        "[{}]",
        r#""""#,
        r#""future""#,
    ] {
        values.push(parse(s));
    }
    values
}
#[test]
fn notices() {
    let mut actual = vec![];
    for &locale in l10n::LOCALES.iter() {
        let speech = Speech::new(locale, &Fixed);
        let mut out = Answers(14695981039346656037);
        let identity = parse(r#"{"name":" Task\none ","project":" Lab "}"#);
        let mut events = statuses();
        events.extend(BETA_STATUS);
        events.push(("objection", "waiting"));
        for (name, _) in events {
            let mut detail = parse(
                r#"{"thread_id":"abc","interruption_id":"i","reset_at":300,"until":120,"nonce":"n","version":"1.2.3","count":3,"word":"new","cause":"engine_missing","since":0,"now":80,"action":"hibernate","kind":"originator","percent":60,"minutes":300,"content":{"title":"T","body":"B","extra":["L"],"more":[["action","uri"]],"future":0}}"#,
            );
            let Value::Object(m) = &mut detail else {
                unreachable!()
            };
            let event = match name {
                "resumed" | "failed" | "unknown" => {
                    m.insert(
                        "state".into(),
                        Value::from(if name == "unknown" {
                            "submission_unknown"
                        } else {
                            name
                        }),
                    );
                    "result"
                }
                "near_limit_not_stopped"
                | "near_limit_press_resume"
                | "near_limit_not_continued" => {
                    m.insert("kind".into(), Value::from(&name[11..]));
                    "near_limit"
                }
                other => other,
            };
            let make = |d: &Value, id: &Value| {
                build(
                    &speech,
                    &Value::from(event),
                    d,
                    id,
                    true,
                    "page",
                    &parse(r#"["interruption","failed"]"#),
                )
            };
            let ordinary = match name {
                "demo" => build_demo(&speech, &Value::from(100)).map(Some),
                "cancelled" => {
                    build_cancelled(&speech, &Value::from("abc"), &Value::Null).map(Some)
                }
                _ => make(&detail, &identity),
            };
            assert_eq!(
                ordinary.as_ref().unwrap().as_ref().unwrap().kind,
                if name == "objection" {
                    "interruption"
                } else {
                    name
                }
            );
            out.notice(ordinary, &detail);
            if locale == "en" {
                for cell in odd() {
                    let mut fields = Map::new();
                    for k in [
                        "thread_id",
                        "category",
                        "reset_at",
                        "until",
                        "kind",
                        "word",
                        "count",
                        "action",
                        "state",
                        "content",
                        "version",
                        "minutes",
                        "name",
                        "hold",
                        "reason",
                        "percent",
                    ] {
                        fields.insert(k.into(), cell.clone());
                    }
                    let broken = Value::Object(fields);
                    out.notice(make(&broken, &broken), &broken);
                    out.notice(make(&cell, &cell), &cell);
                }
            }
        }
        actual.push(out.0);
    }
    assert_eq!(
        actual,
        [
            9700542930195961911,
            612251549256867785,
            3285845709403598374,
            17108869195265172405,
            11931016637855546153,
            9933143723182235146,
            351465297153783037,
            1366787137357878268,
            235554181257004674,
            10382077473178025952,
            8891337309331846787,
            2414709198575895474,
            4633182348710699535,
            5614840046207548650,
            17213112272717403620,
            15798069350431622884,
            1341390697860821885,
            11434884818718878037,
            10916862846783296412,
            6109259303071123738,
            503169127487118600,
            9667579655471622038
        ]
    );
}
#[test]
fn popup() {
    let mut actual = vec![];
    for &locale in l10n::LOCALES.iter() {
        let ctx = Ctx {
            current: locale,
            clock: &Fixed,
        };
        let strings: Map = l10n::catalog(locale)
            .iter()
            .map(|(k, v)| (k.as_str().into(), Value::from(v.as_str())))
            .collect();
        let mut out = Answers(14695981039346656037);
        let status = parse(r#"{"enabled":true,"watcher_running":true,"watcher":{"ticking":true}}"#);
        let now = Value::from(100);
        let mut check = |status: &Value, rows: Option<&[Value]>, expected: Option<&str>| {
            if let Some(state) = expected {
                assert_eq!(activity(status, rows, &now), Ok(state));
            }
            out.record(
                view_model(&ctx, rows, status, &strings, &now, Value::Null, Value::Null)
                    .map(Value::Object),
            );
            out.record(icon_attention(status, rows).map(Value::Bool));
        };
        check(&Value::Null, None, Some("attention"));
        check(
            &parse(r#"{"watcher_running":true,"enabled":false}"#),
            Some(&[]),
            Some("paused"),
        );
        check(&status, Some(&[]), Some("monitoring"));
        for (row, state) in [
            (r#"{"state":"waiting_reset","eligible_at":110}"#, "waiting"),
            (r#"{"state":"waiting_reset","eligible_at":99}"#, "checking"),
            (r#"{"state":"running"}"#, "recovering"),
            (
                r#"{"state":"waiting_retry","overlays":["held"]}"#,
                "attention",
            ),
        ] {
            check(&status, Some(&[parse(row)]), Some(state));
        }
        // Saved self checks from the three release families, with additive fields.
        for note in [
            r#"{"format":"codex-auto-resume/selfcheck/1","started_at":1.0,"blocked":"engine_missing","unknown_error":null,"layout_untested":null,"updated_from":null}"#,
            r#"{"format":"codex-auto-resume/selfcheck/1","started_at":2.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":"0.6.26"}"#,
            r#"{"format":"codex-auto-resume/selfcheck/1","started_at":3.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null,"unknown_label":{"kind":"originator","word":"new","count":1}}"#,
            r#"{"blocked":false,"warning_receipts":[],"all_wait":{"since":1}}"#,
        ] {
            check(
                &parse(&format!(
                    r#"{{"enabled":true,"watcher_running":true,"watcher":{{"self_check":{note}}}}}"#
                )),
                Some(&[]),
                None,
            );
        }
        for cell in odd() {
            check(&cell, Some(&[]), None);
            check(&status, Some(std::slice::from_ref(&cell)), None);
            for key in ["state", "eligible_at", "name", "overlays", "category"] {
                let mut row = Map::new();
                row.insert("state".into(), Value::from("waiting_retry"));
                row.insert(key.into(), cell.clone());
                check(&status, Some(&[Value::Object(row)]), None);
            }
        }
        actual.push(out.0);
    }
    assert_eq!(
        actual,
        [
            6915274932755482387,
            11334880601935541429,
            7714603787376049235,
            10806251723844082453,
            13156417480540981298,
            6367866220324418659,
            5951305434186509047,
            9532897946578220331,
            3894647773594143914,
            10709322292736497189,
            2584982102007151643,
            14946273040417209249,
            10162490961504625577,
            7276298826824196470,
            17111653239112381513,
            17068994094252846495,
            5629418151452410148,
            3941684581781374697,
            1023986630685320199,
            8022227303704300022,
            11104902210953242295,
            5720719767885138086
        ]
    );
}

#[test]
fn due_message_counts_without_a_recovery_action() {
    let ctx = Ctx {
        current: "en",
        clock: &Fixed,
    };
    let strings: Map = l10n::catalog("en")
        .iter()
        .map(|(k, v)| (k.as_str().into(), Value::from(v.as_str())))
        .collect();
    let status = parse(r#"{"enabled":true,"watcher_running":true,"advanced":{"due_prompts":2}}"#);
    let vm = view_model(
        &ctx,
        Some(&[]),
        &status,
        &strings,
        &Value::from(100),
        Value::Null,
        Value::Null,
    )
    .unwrap();
    assert_eq!(vm["empty"], Value::Null);
    assert_eq!(vm["state"], Value::from("waiting"));
    assert_eq!(vm["tasks"], Value::Array(vec![]));
    let Value::Array(counts) = &vm["counts"] else {
        panic!()
    };
    assert_eq!(counts[0], parse(r#"["Waiting","2"]"#));
}
