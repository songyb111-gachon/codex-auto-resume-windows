//! Rust twin of what seat amend dropped from tests/test_plug_points.py on the Rust core (tests/tag_amendments.json
//! class W-d; DECISIONS.md "Two maintainer answers", 2026-12-01): MovedTests `test_null_is_never_told` patches
//! `Guarded.moved` to see which plug is told a move, and car-engine's NULL Guarded never asks the Python side (seat
//! coreharness round 3: no honest forward). Held here on car-engine's own source and car-policy's Guarded: P14 is told
//! from one place, `Engine::moved` (announce.rs), and only where the plug is not NULL and the state really changes;
//! every other move the engine writes goes through it; and the NULL Guarded is NULL.

use car_policy::plug::Guarded;

/// A call's chain on one line, however long it is: the scan looks for whole calls.
fn joined(text: &str) -> String {
    let mut whole = String::new();
    for line in text.lines() {
        let call = line.trim_start();
        if !call.starts_with('.') {
            whole.push('\n');
        }
        whole.push_str(if call.starts_with('.') { call } else { line });
    }
    whole
}

fn sources() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).expect("car-engine's sources") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|each| each == "rs") {
                let text = std::fs::read_to_string(&path).expect("a source file");
                found.push((path.display().to_string(), joined(&text)));
            }
        }
    }
    found
}

#[test]
fn null_is_never_told_a_move() {
    let all = sources();
    assert!(all.len() > 10, "the scan read car-engine's sources");
    // Core's records are told from Engine::moved alone; the plug's own records (P2, plugrecords.rs `record_told`, as
    // the reference's `_record_told`) exist only where a plug handed them, which NULL never does.
    let told: Vec<&(String, String)> = all
        .iter()
        .filter(|(path, text)| {
            text.contains("self.plug.movement(") && !path.ends_with("plugrecords.rs")
        })
        .collect();
    assert_eq!(told.len(), 1, "core's moves are told from one place");
    let records = all
        .iter()
        .find(|(path, _)| path.ends_with("plugrecords.rs"))
        .expect("plugrecords.rs");
    assert_eq!(records.1.matches("self.plug.movement(").count(), 1);
    assert!(records.1.contains("pub(crate) fn record_told("));
    let (path, text) = told[0];
    assert!(path.ends_with("announce.rs"), "{path}");
    assert_eq!(text.matches("self.plug.movement(").count(), 1);
    let at = text.find("self.plug.movement(").unwrap();
    let guard = &text[..at];
    let guard = &guard[guard.rfind("pub fn moved(").expect("in Engine::moved")..];
    assert!(
        guard.contains("if !self.plug.is_null()"),
        "NULL's no-op hook is never entered: {guard}"
    );
    assert!(Guarded::null().is_null());
    // Every other caller tells it through Engine::moved, never the plug itself.
    let through = all
        .iter()
        .filter(|(_, text)| text.contains("self.moved(") || text.contains("Engine::moved("))
        .count();
    assert!(
        through >= 2,
        "the moves the engine writes go through Engine::moved"
    );
}

mod common;

#[derive(Default)]
struct Recorder(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl car_policy::plug::Plug for Recorder {
    fn movement(&self, q: car_policy::plug::Movement<'_>) -> car_policy::plug::Hook<()> {
        self.0.lock().unwrap().push(q.state.as_str().to_owned());
        Ok(car_policy::plug::Answer::Defer)
    }
}

#[test]
fn one_telling_per_real_move() {
    for unloaded in [false, true] {
        let recorder = Recorder::default();
        let moves = recorder.0.clone();
        let (mut engine, claims) = common::dispatch(
            std::sync::Arc::new(Guarded::new(Box::new(recorder))),
            unloaded,
        );
        assert_eq!(*claims.borrow(), vec![true]);
        assert_eq!(*moves.lock().unwrap(), vec!["submitting", "waiting_retry"]);
        let unchanged = common::record();
        engine
            .transition(
                &unchanged,
                "waiting_retry",
                None,
                None,
                None,
                car_engine::Row::new(),
            )
            .unwrap();
        assert_eq!(*moves.lock().unwrap(), vec!["submitting", "waiting_retry"]);
    }
}
