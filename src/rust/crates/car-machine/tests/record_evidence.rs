use car_machine::domain::record::{ColumnsRef, Field, NumberRef, RecordRef, Timestamp};
use car_machine::json::{self, Value};
use car_machine::pyval;

fn cases() -> impl Iterator<Item = Option<Value>> {
    std::iter::once(None).chain(
        [
            "null",
            "true",
            "false",
            "0",
            "1",
            "-1",
            "1.0",
            "-0.0",
            "9223372036854775808",
            "1234567890123456789012345678901234567890",
            r#""""#,
            r#""true""#,
            r#""\ud800""#,
            "[]",
            "[1]",
            "{}",
            r#"{"n":null}"#,
        ]
        .map(|s| Some(car_machine::compat::loads(s).unwrap())),
    )
}

fn object(key: &str, input: Option<Value>) -> Value {
    let mut row = json::Map::new();
    if let Some(v) = input {
        row.insert(key.into(), v);
    }
    Value::Object(row)
}

fn expected<'a, T>(
    input: Option<&'a Value>,
    parse: impl FnOnce(&'a Value) -> Option<T>,
) -> Field<'a, T> {
    match input {
        None => Field::Missing,
        Some(Value::Null) => Field::Null,
        Some(v) => parse(v).map_or(Field::Odd(v), Field::Present),
    }
}

#[test]
fn flags_keep_the_input_and_coerce_only_for_the_decisions_that_do() {
    for (key, access) in [
        (
            "cancel_requested",
            (|r| ColumnsRef::cancel_requested(*r)) as for<'a> fn(RecordRef<'a>) -> Field<'a, bool>,
        ),
        ("withdraw_deleted", |r| r.withdraw_deleted()),
        ("user_joined", |r| r.user_joined()),
        ("after_user_work", |r| r.after_user_work()),
        ("uncertain", |r| r.uncertain()),
        ("legacy", |r| r.legacy()),
        ("withdraw", |r| r.withdraw()),
        ("pause_keeps", |r| r.pause_keeps()),
        ("session_delete_unknown", |r| r.session_delete_unknown()),
        ("route", |r| r.route()),
        ("turn_idle", |r| r.turn_idle()),
        ("opening", |r| r.opening()),
        ("app", |r| r.app()),
        ("admissible", |r| r.admissible()),
    ] {
        for input in cases() {
            let raw = object(key, input.clone());
            let field = access(RecordRef::from_value(&raw).unwrap());
            assert_eq!(
                field,
                expected(input.as_ref(), |v| match v {
                    Value::Bool(b) => Some(*b),
                    _ => None,
                }),
                "{key}"
            );
            assert_eq!(
                field.literal_true(),
                matches!(input, Some(Value::Bool(true)))
            );
            assert_eq!(
                field.coerced(),
                input.as_ref().is_some_and(pyval::truthy),
                "{key}"
            );
        }
    }
}

#[test]
fn hold_checks_presence_even_when_the_cell_is_empty_or_odd() {
    for input in cases() {
        let raw = object("hold", input.clone());
        let record = RecordRef::from_value(&raw).unwrap();
        assert_eq!(record.held(), !matches!(input, None | Some(Value::Null)));
    }
}

#[test]
fn borrowed_text_and_counts_keep_unexpected_cells() {
    for input in cases() {
        for (key, access) in [
            (
                "hold",
                (|r| ColumnsRef::hold(*r)) as for<'a> fn(RecordRef<'a>) -> Field<'a, &'a json::Str>,
            ),
            ("withdraw_reason", |r| r.withdraw_reason()),
            ("last_error", |r| r.last_error()),
            ("gate_eval", |r| r.gate_eval()),
            ("limit_type", |r| r.limit_type()),
            ("recovery_turn_status", |r| r.recovery_turn_status()),
            ("task_print", |r| r.task_print()),
            ("client_id", |r| r.client_id()),
            ("words", |r| r.words()),
            ("words_hash", |r| r.words_hash()),
            ("purpose", |r| r.purpose()),
            ("reason", |r| r.reason()),
            ("gate", |r| r.gate()),
            ("agent_host_version", |r| r.agent_host_version()),
            ("state", |r| r.state_text()),
            ("holder", |r| r.holder()),
            ("loaded", |r| r.loaded()),
        ] {
            let raw = object(key, input.clone());
            let view = RecordRef::from_value(&raw).unwrap();
            let field = access(view);
            assert_eq!(
                field,
                expected(input.as_ref(), |v| match v {
                    Value::Str(s) => Some(s),
                    _ => None,
                }),
                "{key}"
            );
            if let Field::Odd(cell) = field {
                assert!(std::ptr::eq(cell, view.to_row().get(key).unwrap()));
            }
        }
        for (key, access) in [
            (
                "recovery_attempts",
                (|r| ColumnsRef::recovery_attempts(*r))
                    as for<'a> fn(RecordRef<'a>) -> Field<'a, i64>,
            ),
            ("retry_count", |r| r.retry_count()),
            ("ordinal", |r| r.ordinal()),
            ("budget_resets", |r| r.budget_resets()),
            ("chain_continuations", |r| r.chain_continuations()),
            ("no_progress_count", |r| r.no_progress_count()),
            ("withdraw_failures", |r| r.withdraw_failures()),
            ("context_tokens", |r| r.context_tokens()),
            ("retry_now_count", |r| r.retry_now_count()),
        ] {
            let raw = object(key, input.clone());
            let field = access(RecordRef::from_value(&raw).unwrap());
            assert_eq!(
                field,
                expected(input.as_ref(), |v| match v {
                    Value::Int(n) => n.as_i64(),
                    _ => None,
                }),
                "{key}"
            );
        }
        let raw = object("chain_origin_id", input.clone());
        let origin = RecordRef::from_value(&raw).unwrap().chain_origin_id();
        match input.as_ref() {
            Some(Value::Str(s)) => assert_eq!(origin.required().unwrap().as_text(), s),
            Some(Value::Null) => assert_eq!(origin, Field::Null),
            Some(v) => assert_eq!(origin, Field::Odd(v)),
            None => assert_eq!(origin, Field::Missing),
        }
    }
}

#[test]
fn deadlines_keep_strict_numbers_separate_from_arithmetic() {
    for input in cases() {
        for (key, when) in [
            ("completed_at", Some(Timestamp::Completed)),
            ("usage_probe_at", Some(Timestamp::UsageProbe)),
            ("not_before", Some(Timestamp::NotBefore)),
            ("withdrawn_at", Some(Timestamp::Withdrawn)),
            ("started_at", Some(Timestamp::Started)),
            ("resumed_at", Some(Timestamp::Resumed)),
            ("last_claim_at", Some(Timestamp::LastClaim)),
            (
                "chain_first_detected_at",
                Some(Timestamp::ChainFirstDetected),
            ),
            ("gate_eval_at", Some(Timestamp::GateEval)),
            ("objection_at", Some(Timestamp::Objection)),
            ("objection_until", Some(Timestamp::ObjectionUntil)),
            ("sent_at", Some(Timestamp::Sent)),
            ("seen_at", Some(Timestamp::Seen)),
            ("created_at", Some(Timestamp::Created)),
            ("chain_started_at", Some(Timestamp::ChainStarted)),
            ("queued_since", Some(Timestamp::QueuedSince)),
            ("now", Some(Timestamp::Now)),
            ("usage_unavailable_seconds", None),
        ] {
            let raw = object(key, input.clone());
            let view = RecordRef::from_value(&raw).unwrap();
            let field = when.map_or_else(
                || view.usage_unavailable_seconds(),
                |time| view.timestamp(time),
            );
            assert_eq!(
                field,
                expected(input.as_ref(), |v| match v {
                    Value::Int(n) => Some(NumberRef::Int(n)),
                    Value::Float(n) => Some(NumberRef::Float(*n)),
                    _ => None,
                }),
                "{key}"
            );
            let number = input.as_ref().and_then(pyval::Num::of).map(|n| n.as_f64());
            assert_eq!(
                field.arithmetic().map(f64::to_bits),
                number.map(f64::to_bits),
                "{key}"
            );
            assert_eq!(
                field.or_zero().to_bits(),
                number.filter(|n| *n != 0.0).unwrap_or(0.0).to_bits()
            );
            assert!(std::ptr::eq(view.as_value(), &raw));
        }
    }
}

#[test]
fn what_is_kept_and_what_is_the_same_follow_the_values_themselves() {
    let nan = Some(Value::Float(f64::NAN));
    for input in cases().chain([nan.clone()]) {
        let kept = input.as_ref().unwrap_or(&json::NULL);
        let raw = object("reset_at", input.clone());
        let time = RecordRef::from_value(&raw)
            .unwrap()
            .timestamp(Timestamp::Reset);
        assert_eq!(time.is_set(), pyval::truthy(kept), "{input:?}");
        assert_eq!(time.absent(), *kept == Value::Null, "{input:?}");
        let number = match pyval::truthy(kept) {
            true => pyval::Num::of(kept).map(|n| n.as_f64()),
            false => Some(7.5),
        };
        assert_eq!(time.or(7.5).map(f64::to_bits), number.map(f64::to_bits));

        let raw = object("hold", input.clone());
        let hold = RecordRef::from_value(&raw).unwrap().hold();
        let text = match kept {
            Value::Str(text) => text.as_str(),
            _ => None,
        };
        assert_eq!(hold.as_str(), text, "{input:?}");
        assert_eq!(hold.or_empty(), text.unwrap_or(""), "{input:?}");

        let raw = object("interruption_id", input.clone());
        let one = RecordRef::from_value(&raw).unwrap();
        for other in cases().chain([nan.clone()]) {
            let raw = object("chain_origin_id", other.clone());
            let origin = RecordRef::from_value(&raw).unwrap().chain_origin_id();
            let equal = pyval::eq(kept, other.as_ref().unwrap_or(&json::NULL));
            assert_eq!(one.id().same(origin), equal, "{input:?} {other:?}");
        }
    }
}

#[test]
fn admission_lends_the_offers_and_parent_without_decoding_their_children() {
    let raw = car_machine::compat::loads(
        r#"{"takes":[1,null,"x"],"chain":{"categories":["a",false],"recovery_attempts":3}}"#,
    )
    .unwrap();
    let view = RecordRef::from_value(&raw).unwrap();
    let parent = view.chain().required().unwrap();
    assert_eq!(parent.recovery_attempts(), Field::Present(3));
    let takes = view.takes().required().unwrap();
    let Value::Array(original) = view.to_row().get("takes").unwrap() else {
        panic!()
    };
    assert_eq!(takes.len(), original.len());
    assert!(takes.zip(original).all(|(v, item)| std::ptr::eq(v, item)));
    let categories = parent.categories().required().unwrap().collect::<Vec<_>>();
    assert_eq!(categories, [&Value::lit("a"), &Value::Bool(false)]);
    for input in cases() {
        let raw = object("takes", input.clone());
        let view = RecordRef::from_value(&raw).unwrap();
        match input {
            None => assert!(matches!(view.takes(), Field::Missing)),
            Some(Value::Null) => assert!(matches!(view.takes(), Field::Null)),
            Some(Value::Array(_)) => assert!(matches!(view.takes(), Field::Present(_))),
            Some(_) => assert!(matches!(view.takes(), Field::Odd(_))),
        }
    }
}

#[test]
fn an_explicit_null_still_identifies_a_queue_watch() {
    for input in cases() {
        let raw = object("queued_since", input.clone());
        let view = RecordRef::from_value(&raw).unwrap();
        assert_eq!(
            view.timestamp(Timestamp::QueuedSince).supplied(),
            input.is_some()
        );
    }
}

#[test]
fn detection_retains_large_retry_delays_and_lends_the_uninterpreted_shape() {
    for input in cases() {
        let raw = object("retry_after", input.clone());
        let record = RecordRef::from_value(&raw).unwrap();
        assert_eq!(
            record.retry_after(),
            expected(input.as_ref(), |cell| match cell {
                Value::Int(n) => Some(n),
                _ => None,
            })
        );
        let raw = object("shape", input.clone());
        let record = RecordRef::from_value(&raw).unwrap();
        match input {
            None => assert!(matches!(record.shape(), Field::Missing)),
            Some(Value::Null) => assert!(matches!(record.shape(), Field::Null)),
            Some(Value::Object(_)) => {
                let Value::Object(shape) = record.to_row().get("shape").unwrap() else {
                    panic!()
                };
                assert!(std::ptr::eq(record.shape().required().unwrap(), shape));
            }
            Some(_) => assert!(matches!(record.shape(), Field::Odd(_))),
        }
    }
}

/// The answers of a cell alone, and of two cells side by side, are those of the values they hold.
#[test]
fn set_same_and_unchanged_follow_the_values_themselves() {
    let null = Value::Null;
    type Read = for<'a> fn(ColumnsRef<'a>) -> Field<'a, &'a json::Str>;
    let texts: [(&str, Read); 3] = [
        ("queue_id", |r| r.queue_id()),
        ("id", |r| r.item_id()),
        ("status", |r| r.turn_status()),
    ];
    let more = ["one", "two"].map(|word| Some(Value::from(word)));
    let cells: Vec<_> = cases().chain(more).collect();
    for input in &cells {
        let value = input.as_ref().unwrap_or(&null);
        for (key, read) in &texts {
            let raw = object(key, input.clone());
            let cell = read(*RecordRef::from_value(&raw).unwrap());
            assert_eq!(cell.is_set(), pyval::truthy(value), "{input:?}");
            assert_eq!(&cell.to_cell(), value, "{input:?}");
        }
        let raw = object("withdrawn_at", input.clone());
        let time = RecordRef::from_value(&raw)
            .unwrap()
            .timestamp(Timestamp::Withdrawn);
        let number = matches!(value, Value::Int(_) | Value::Float(_));
        assert_eq!(time.exact(), time.arithmetic().filter(|_| number));
        assert_eq!(&time.to_cell(), value, "{input:?}");
        for other in &cells {
            let with = other.as_ref().unwrap_or(&null);
            let equal = pyval::eq(value, with);
            let mut row = json::Map::new();
            for (key, cell) in [
                ("queue_id", input),
                ("id", other),
                ("ordinal", input),
                ("withdraw_failures", other),
                ("submitted_at", input),
                ("last_claim_at", other),
            ] {
                if let Some(cell) = cell {
                    row.insert(key.into(), cell.clone());
                }
            }
            let row = ColumnsRef::of(&row);
            assert_eq!(
                row.queue_id().same(row.item_id()),
                equal,
                "{input:?} {other:?}"
            );
            assert_eq!(
                row.ordinal().same(row.withdraw_failures()),
                equal,
                "{input:?} {other:?}"
            );
            assert_eq!(row.ordinal().is_set(), pyval::truthy(value));
            assert_eq!(
                row.timestamp(Timestamp::Submitted)
                    .unchanged(row.timestamp(Timestamp::LastClaim)),
                value == with,
                "{input:?} {other:?}"
            );
            assert_eq!(row.queue_id().unchanged(row.item_id()), value == with);
        }
    }
}
