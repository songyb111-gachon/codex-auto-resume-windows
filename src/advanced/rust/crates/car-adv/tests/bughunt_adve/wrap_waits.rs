//! A wrap-up that waited - quiet hours, a conversation that would not take it - and one whose own words cannot be read.
use super::*;
use car_adv::capabilities::Code;
use car_adv::engine::usage::UsageWrapUp;
use car_policy::plug::Answer;
#[path = "wrap_origin.rs"]
mod wrap_origin;

const CAP: &str = "usage_wrap_up";
const START: f64 = 1_800_000_000.0;

fn wrap_case(name: &str, run: impl FnOnce(&Case, &Arc<Shared>, &mut UsageWrapUp)) {
    scratch(
        name,
        r#"{"capability":"usage_wrap_up","now":1800000000.0,"armed":["usage_meter","usage_wrap_up"],
            "setup":[["save_meter",[[{"bucket":"codex","window_minutes":300,
            "used_percent":91,"reset_at":1800003600}]],{}]]}"#,
        |case| {
            let made = Case::new(case);
            let shared = Shared::new(
                Value::Object(turns("inProgress")),
                Arc::new(Catalogs::new(
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../../src/codex_auto_resume_advanced/locales"
                    ),
                    Box::new(|| "en".to_owned()),
                )),
            );
            merged(
                &shared,
                "source",
                &format!(r#"{{"latest":{{"{THREAD}":{{"status":"inProgress","ordinal":42}}}}}}"#),
            );
            let held = made.held.clone();
            let mut wrap = UsageWrapUp::new(made.paths.clone(), shared.world_of());
            wrap.bind_to(Bound::new(Arc::new(move |act| {
                held.scoped(act);
                true
            })));
            run(&made, &shared, &mut wrap);
            made.close();
            Value::Object(Map::new())
        },
    );
}

/// What a look at `at` hands over: the words.
fn handed(made: &Case, shared: &Arc<Shared>, wrap: &mut UsageWrapUp, at: f64) -> Vec<String> {
    *common::lock(&made.clock) = at;
    let view = ScriptView(shared);
    wrap.tick(&view).unwrap();
    match wrap.records(&view).unwrap() {
        Answer::Is(rows) => rows
            .into_values()
            .iter()
            .map(|row| match row {
                Value::Object(row) => car_machine::pytext::py_str(get(row, "words")),
                other => panic!("{other:?}"),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn reading(made: &Case, used: i64, reset_at: i64, at: f64) {
    let window = car_machine::compat::loads(&format!(
        r#"[{{"bucket":"codex","window_minutes":300,"used_percent":{used},"reset_at":{reset_at}}}]"#
    ));
    let state = &made.held.state;
    state
        .save_meter(&window.unwrap(), &Value::Float(at))
        .unwrap();
}

#[test]
fn one_held_past_its_reset_is_not_sent_in_the_next_window() {
    wrap_case("held", |made, shared, wrap| {
        assert_eq!(handed(made, shared, wrap, START + 1.0).len(), 1);
        // The same window an hour on, a reading of its own: still right.
        reading(made, 95, 1_800_003_600, START + 3_000.0);
        assert_eq!(handed(made, shared, wrap, START + 3_001.0).len(), 1);
        // Its reset has passed and nothing was read since: not known.
        assert_eq!(handed(made, shared, wrap, START + 3_700.0).len(), 0);
        reading(made, 5, 1_800_021_600, START + 7_300.0);
        assert_eq!(handed(made, shared, wrap, START + 7_301.0).len(), 0);
        let state = &made.held.state;
        let left = state.continuations(&CAP.into(), &Value::Null, &Value::Bool(true));
        assert_eq!(left.unwrap().len(), 0, "it ended");
    });
}

#[test]
fn one_waits_while_the_reading_it_stands_on_is_old() {
    wrap_case("old", |made, shared, wrap| {
        reading(made, 91, 1_800_014_400, START);
        assert_eq!(handed(made, shared, wrap, START + 1.0).len(), 1);
        assert_eq!(handed(made, shared, wrap, START + 7_300.0).len(), 0);
        reading(made, 92, 1_800_014_400, START + 7_400.0);
        assert_eq!(handed(made, shared, wrap, START + 7_401.0).len(), 1);
    });
}

#[test]
fn a_persons_own_words_that_cannot_be_read_are_not_replaced_by_others() {
    wrap_case("words", |made, shared, wrap| {
        let state = &made.held.state;
        let (cap, by) = (Value::from(CAP), Value::from("dashboard"));
        let generation = || state.meta().unwrap().get("generation").unwrap().clone();
        let (style, custom) = ("wrap_style".into(), 5.into());
        state
            .set_option(&cap, &style, &custom, &generation(), &by, &Value::Null)
            .unwrap();
        let (key, words) = (
            "wrap_custom_five_hour".into(),
            "Stop at the next test.".into(),
        );
        state
            .set_wording(&cap, &key, &words, &generation(), &by, &Value::Null)
            .unwrap();
        let other = rusqlite::Connection::open(&state.path).unwrap();
        other
            .execute_batch("ALTER TABLE wordings RENAME TO wordings_away")
            .unwrap();
        assert_eq!(handed(made, shared, wrap, START + 1.0).len(), 0);
        other
            .execute_batch("ALTER TABLE wordings_away RENAME TO wordings")
            .unwrap();
        let sent = handed(made, shared, wrap, START + 62.0);
        assert_eq!(sent, ["Stop at the next test."]);
    });
}
