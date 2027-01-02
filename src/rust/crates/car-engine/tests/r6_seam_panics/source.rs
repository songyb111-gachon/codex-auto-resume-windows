use super::*;
use car_engine::seam::History;
use car_scheduler::TurnRow;

struct Reader(Result<Row, &'static str>);
impl car_scheduler::Source for Reader {
    fn later_turns(
        &self,
        id: &str,
        ordinal: &Value,
        turn: Option<&str>,
        marker: &str,
    ) -> Py<Vec<Map>> {
        assert_eq!(marker, "proof");
        self.progress(id, ordinal, turn).map(|answer| vec![answer])
    }
    unused! {
        fn marker_rows(&self, thread_id:&str, marker:&str) -> Py<Vec<Map>>;
        fn queued_rows(&self, thread_id:&str, marker:&str) -> Py<Vec<Map>>;
        fn queue_row(&self, thread_id:&str, queue_id:&str, marker:&str) -> Py<Map>;
        fn foreign_queued(&self, thread_id:&str, marker:&str) -> Py<i64>;
    }
}
impl Source for Reader {
    fn history_fallback(&self) -> bool {
        self.0 == Err("SourceError")
    }
    fn documented_service(&self) -> (Option<String>, bool) {
        (Some("last".into()), self.history_fallback())
    }
    fn page_limit(&self, id: &str) -> Option<&'static str> {
        (id == "id").then_some("queue_page_budget")
    }
    fn launch_clear(
        &self,
        id: &str,
        proof: &str,
        marker: &str,
        valid: &mut dyn FnMut(&Row) -> bool,
        queued: &mut bool,
    ) -> bool {
        assert_eq!((id, proof, marker), ("id", "proof", "marker"));
        let Ok(row) = &self.0 else { return false };
        *queued = row.get("queued") == Some(&Value::Bool(true));
        !*queued && valid(row)
    }
    fn latest(&self, _: &str) -> Py<Option<Row>> {
        self.0.clone().map(Some)
    }
    fn projection(&self, _: &str) -> Py<Row> {
        self.0.clone()
    }
    fn latest_failures(&self, _: f64, _: &[&str], _: bool, _: bool) -> Py<Vec<Row>> {
        self.0
            .clone()
            .map(|r| if r.is_empty() { vec![] } else { vec![r] })
    }
    fn progress(&self, id: &str, ordinal: &Value, turn: Option<&str>) -> Py<Row> {
        assert_eq!((id, ordinal, turn), ("id", &Value::from(7), Some("failed")));
        self.0.clone()
    }
    fn passed_over(&self, _: f64, _: f64, _: &BTreeSet<String>) -> Py<Row> {
        self.0.clone()
    }
    fn reset_hint(&self, _: &str, _: &str) -> Py<Row> {
        self.0.clone()
    }
    fn failure_snapshot(&self, _: &str, _: &str) -> Py<Row> {
        self.0.clone()
    }
    fn turn_observation(&self, _: &str, _: &str, _: &str) -> Py<Row> {
        self.0.clone()
    }
    fn marker_presence(&self, _: &str, _: &str) -> Py<Row> {
        self.0.clone()
    }
    fn task_facts(&self, _: &str, _: bool, _: bool) -> Py<Row> {
        self.0.clone()
    }
    fn activity(&self, _: &[String], _: f64, _: &Value) -> Py<Row> {
        self.0.clone()
    }
    fn stalled_turns(&self, _: f64, _: f64, _: f64) -> Py<Vec<Row>> {
        self.0.clone().map(|r| vec![r.clone(), r])
    }
    fn detect(&self, row: &Value) -> Py<Option<Row>> {
        self.0.clone().map(|r| {
            assert_eq!(row, &Value::Object(r.clone()));
            Some(r)
        })
    }
    fn admissible(&self, row: &Value) -> Py<Option<Row>> {
        self.detect(row)
    }
    fn needing(&self, row: &Value, kinds: &[&str]) -> Py<Option<Row>> {
        assert_eq!(kinds, ["kind"]);
        self.detect(row)
    }
    fn set_kinds(&mut self, _: &BTreeSet<String>, _: &BTreeSet<String>) {}
    unused! {
        fn turn_markers(&self, thread_id: &str, turn_id: &str, markers: &[String]) -> Py<Vec<String>>;
        fn turn_progress(&self, thread_id:&str,turn_id:&str)->Py<Option<bool>>;
        fn project_key(&self,thread_id:&str)->Py<Option<String>>;
        fn newer_than_engine(&self,thread_id:&str,kinds:&BTreeSet<String>,engine_version:&Value)->Py<bool>;
        fn taken(&self,thread_id:&str,kinds:&BTreeSet<String>,widened:&BTreeSet<String>)->Py<bool>;
    }
}
fn ordered(row: Row) -> Vec<(Str, Value)> {
    row.into_iter().collect()
}

#[test]
fn source_answers_keep_every_cell_and_only_history_recognizes_absence() {
    let mut cases = vec![
        Ok(Row::new()),
        Err("HistoryNotYet"),
        Err("SourceError"),
        Err("ForeignFailure"),
    ];
    for cell in [
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::from(7),
        Value::Array(vec![]),
        Value::lit("foreign"),
    ] {
        cases.push(Ok(Row::from([
            ("z".into(), Value::Null),
            ("fresh".into(), cell.clone()),
            ("queued".into(), cell),
            ("state".into(), "foreign".into()),
        ])));
    }
    for case in cases {
        let turn = TurnRow::from_row(case.clone().unwrap_or_default());
        let old = Reader(case.clone());
        let s: Caught<dyn Source> = Caught(Box::new(Reader(case)));
        assert_eq!(s.documented_service(), old.documented_service());
        assert_eq!(s.page_limit("id"), old.page_limit("id"));
        assert_eq!(s.history_fallback(), old.history_fallback());
        for permission in [false, true] {
            let look = |typed| {
                let mut rows = Vec::new();
                let mut valid = |row: &Row| {
                    rows.push(ordered(row.clone()));
                    permission
                };
                let mut queued = false;
                let result = if typed {
                    s.try_launch_clear("id", "proof", "marker", &mut valid, &mut queued)
                } else {
                    Ok(old.launch_clear("id", "proof", "marker", &mut valid, &mut queued))
                };
                (result, queued, rows)
            };
            assert_eq!(look(true), look(false));
        }
        let known = BTreeSet::new();
        macro_rules! pair {
            ($($old:ident,$typed:ident($($a:expr),*);)+)=>{$(
                assert_eq!(s.$typed($($a),*).map(|v|ordered(v.into_row())),s.$old($($a),*).map(ordered).map_err(Fault::from_class));
            )+}
        }
        pair! {
            projection,try_projection("id");
            progress,try_progress("id", &Value::from(7), Some("failed"));
            passed_over,try_passed_over(1.,2.,&known);
            passed_over_remembered,try_passed_over_remembered(1.,2.,&known);
            reset_hint,try_reset_hint("id","turn");
            failure_snapshot,try_failure_snapshot("id","turn");
            turn_observation,try_turn_observation("id","turn","marker");
            marker_presence,try_marker_presence("id","marker");
            task_facts,try_task_facts("id",true,false);
            activity,try_activity(&[],1.,&Value::Null);
        }
        assert_eq!(
            s.try_latest("id").map(|r| r.map(TurnRow::into_row)),
            s.latest("id").map_err(Fault::from_class)
        );
        assert_eq!(
            s.try_stalled_turns(1., 2., 3.)
                .map(|rows| rows.into_iter().map(TurnRow::into_row).collect::<Vec<_>>()),
            s.stalled_turns(1., 2., 3.).map_err(Fault::from_class)
        );
        assert_eq!(
            s.try_later_turns("id", &Value::from(7), Some("failed"), "proof")
                .map(|v| v.into_iter().map(TurnRow::into_row).collect::<Vec<_>>()),
            s.later_turns("id", &Value::from(7), Some("failed"), "proof")
                .map_err(Fault::from_class)
        );
        let observed = s
            .try_latest_failures(1., &[], false, true)
            .map(|history| match history {
                History::NotYetCreated => None,
                History::Present(rows) => {
                    Some(rows.into_iter().map(TurnRow::into_row).collect::<Vec<_>>())
                }
            });
        let expected = match s.latest_failures(1., &[], false, true) {
            Err("HistoryNotYet") => Ok(None),
            answer => answer.map(Some).map_err(Fault::from_class),
        };
        assert_eq!(observed, expected);
        for (new, old) in [
            (s.try_detect(&turn), s.detect(turn.as_value())),
            (s.try_admissible(&turn), s.admissible(turn.as_value())),
            (
                s.try_needing(&turn, &["kind"]),
                s.needing(turn.as_value(), &["kind"]),
            ),
        ] {
            assert_eq!(
                new.map(|r| r.map(|d| ordered(d.into_row()))),
                old.map(|r| r.map(ordered)).map_err(Fault::from_class)
            );
        }
        let ids = ["a".into(), "".into(), "a".into()];
        let typed = s
            .try_projections(&ids)
            .map(|r| r.map(|p| ordered(p.into_row())))
            .collect::<Vec<_>>();
        assert_eq!(
            typed,
            s.projections(&ids)
                .map(|r| r.map(ordered).map_err(Fault::from_class))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn source_scalars_have_one_owner() {
    for explode in [false, true] {
        let world = World {
            explode,
            ..World::default()
        };
        let s: Caught<dyn Source> = Caught(Box::new(world.clone()));
        let known = BTreeSet::new();
        macro_rules! scalar {
        ($($old:ident,$typed:ident($($a:expr),*);)+)=>{$(
           let old=s.$old($($a),*).map_err(Fault::from_class);
           let calls=world.calls.take();
           assert_eq!(s.$typed($($a),*),old);
           assert_eq!(world.calls.take(),calls);
        )+}
    }
        scalar! {
           turn_markers,try_turn_markers("id","turn",&[]);
           turn_progress,try_turn_progress("id","turn");
           project_key,try_project_key("id");
           newer_than_engine,try_newer_than_engine("id",&known,&Value::Null);
           taken,try_taken("id",&known,&known);
        }
    }
}

#[test]
fn projection_permission_requires_literal_freshness_and_no_missing_table() {
    use car_engine::seam::{MarkerPresence, Projection};
    for cell in [
        None,
        Some(Value::Null),
        Some(Value::Bool(false)),
        Some(Value::Bool(true)),
        Some(Value::from(1)),
        Some(Value::lit("false")),
    ] {
        for key in ["table", "fresh", "queue", "history"] {
            let mut row = Row::from([("fresh".into(), true.into()), ("foreign".into(), 42.into())]);
            if key == "fresh" {
                row.shift_remove("fresh");
            }
            if let Some(cell) = &cell {
                row.insert(key.into(), cell.clone());
            }
            let p = Projection::from_row(row.clone());
            let m = MarkerPresence::from_row(row.clone());
            assert!(p.as_ref().to_row().iter().eq(row.iter()));
            assert_eq!(
                p.fresh_for_launch(),
                row.get("table") != Some(&Value::Bool(false))
                    && row.get("fresh") == Some(&Value::Bool(true))
            );
            assert_eq!(
                m.clear_for_launch(),
                !["history", "queue"]
                    .iter()
                    .any(|k| row.get(*k).is_some_and(car_machine::pyval::truthy))
            );
        }
    }
}
