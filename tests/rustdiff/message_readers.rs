use car_adv_policy::registry;
use car_adv_store::ledger::{Answer, ClaimLedger};
use car_adv_store::state::{AdvancedState, seam::Tokens};
use car_machine::json::{NULL, Value};
use rusqlite::Connection;
use std::sync::Arc;

#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, count: usize) -> String {
        "a".repeat(2 * count)
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, path: &std::path::Path) -> bool {
        path.is_symlink()
    }
}
const NOW: f64 = 1_800_000_000.0;

fn text(value: &str) -> Value {
    Value::from(value)
}
fn key(n: u32) -> Value {
    text(&n.to_string().repeat(64))
}
fn thread(n: u32) -> String {
    format!("{}-1111-4111-8111-111111111111", n.to_string().repeat(8))
}

struct Reader {
    state: AdvancedState,
    core: Connection,
}
impl Reader {
    fn ask(&mut self, n: u32, phase: &str, at: f64) -> bool {
        let record = Value::Object(
            [
                ("record_id", key(n)),
                ("thread_id", text(&thread(n))),
                ("phase", text(phase)),
                ("turn_idle", Value::Bool(true)),
            ]
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect(),
        );
        let claim = self.core.transaction().unwrap();
        let ledger = ClaimLedger { state: &self.state };
        #[cfg(feature = "current")]
        let answer = {
            let Value::Object(fields) = &record else {
                unreachable!()
            };
            ledger.record_in(&claim, fields, at, || Some("local".into()))
        };
        #[cfg(not(feature = "current"))]
        let answer = ledger.record(&claim, &record, at);
        claim.commit().unwrap();
        answer.unwrap() == Answer::Defer
    }
    fn prompt(&self, n: u32, movement: &str, at: f64) {
        self.state
            .prompt_moved(&key(n), &text(movement), &at.into(), &NULL, &NULL, &NULL)
            .unwrap()
            .unwrap();
    }
    fn chat(&self, n: u32, movement: &str, at: f64) {
        self.state
            .chat_moved(&key(n), &text(movement), &NULL, &at.into())
            .unwrap()
            .unwrap();
    }
    fn pending(&self) -> Vec<String> {
        let rows = self.state.prompts(&NULL, &Value::Bool(true)).unwrap();
        rows.iter()
            .map(|row| car_machine::pytext::py_str(&row["words"]))
            .collect()
    }
}

/// Prompts 1 returned, 2 claimed, 3 at its launch, 4 of unknown end; chat 5 and the continuation 6 returned.
#[cfg(feature = "current")]
fn write(reader: &mut Reader) {
    use car_adv_store::state::prompts::When;
    let state = &reader.state;
    for n in 1..=4 {
        let when = When {
            home: text("local"),
            ..When::default()
        };
        let words = text(&format!("prompt {n}"));
        state
            .add_prompt(&text(&thread(n)), &words, &text("after_turn"), &when)
            .unwrap();
    }
    state
        .add_chat(&text(&thread(5)), &text("chat 5"), &key(5), &NOW.into())
        .unwrap();
    assert!(
        state
            .add_continuation(
                &key(6),
                &text("empty_response"),
                &text("empty_response"),
                &text(&thread(6)),
                &text("answer 6"),
                &0.into(),
                &1.into(),
                &NOW.into(),
            )
            .unwrap()
    );
    state
        .writing(|db| {
            for n in 1..=4 {
                let key = n.to_string().repeat(64);
                db.execute("INSERT INTO records(record_id,capability,thread_id,state,created_at,claims) VALUES(?,'prompt_queue',?,'waiting',?,0)", rusqlite::params![key, thread(n), NOW])?;
                db.execute("UPDATE prompts SET state='ready',record_id=?,due_at=? WHERE prompt_id=?", rusqlite::params![key, NOW, n])?;
            }
            for capability in ["prompt_queue", "codex_chat", "empty_response"] {
                db.execute("INSERT INTO arming(capability,state,since,actor) VALUES(?,'armed',1,'dashboard')", [capability])?;
            }
            Ok(())
        })
        .unwrap();
    assert!(state.attach(&reader.core).unwrap());
    for n in 1..=6 {
        assert!(reader.ask(n, "claim", NOW), "{n}");
    }
    for n in [3, 4] {
        assert!(reader.ask(n, "launch", NOW + 1.), "{n}");
    }
    reader.prompt(1, "released", NOW + 10.);
    reader.prompt(4, "sent", NOW + 2.);
    reader.prompt(4, "unproven", NOW + 3.);
    reader.chat(5, "released", NOW + 10.);
    reader
        .state
        .continuation_moved(&key(6), &text("released"), &(NOW + 10.).into(), &NULL)
        .unwrap()
        .unwrap();
    assert!(!reader.ask(1, "claim", NOW + 69.));
    assert_eq!(reader.pending(), ["prompt 1", "prompt 2", "prompt 3"]);
}

/// What an older watcher does with it a quarter of an hour later.
#[cfg(not(feature = "current"))]
fn older(reader: &mut Reader) {
    let at = NOW + 1000.;
    assert_eq!(reader.pending(), ["prompt 1", "prompt 2", "prompt 3"]);
    reader
        .state
        .release_unlaunched_prompts(&600.into(), &at.into())
        .unwrap();
    for n in [3, 4] {
        assert!(!reader.ask(n, "claim", at), "{n} may have left");
    }
    assert!(reader.ask(1, "claim", at) && reader.ask(1, "launch", at));
    reader.prompt(1, "not_started", at + 1.);
    assert!(reader.ask(2, "claim", at));
    assert!(reader.ask(5, "claim", at) && reader.ask(5, "launch", at));
    reader.chat(5, "sent", at + 1.);
    reader.chat(5, "delivered", at + 2.);
}

/// The current version once more: 1, 2 and 6 go, each once; 3, 4 and 5 never again.
#[cfg(feature = "current")]
fn again(reader: &mut Reader) {
    let at = NOW + 3000.;
    assert_eq!(reader.pending(), ["prompt 1", "prompt 2", "prompt 3"]);
    reader
        .state
        .release_unlaunched_prompts(&600.into(), &at.into())
        .unwrap();
    for n in [3, 4, 5] {
        assert!(!reader.ask(n, "claim", at), "{n}");
    }
    for n in [1, 2, 6] {
        for phase in ["claim", "launch", "confirm"] {
            assert!(reader.ask(n, phase, at), "{n} {phase}");
        }
        assert!(!reader.ask(n, "launch", at), "{n} once");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (home, mode) = (args.next().unwrap(), args.next().unwrap());
    let os = car_config::Os::here(false, Arc::new(Fixed));
    let paths = car_config::Paths::new(Some(&home), &home, &|_| None, os).unwrap();
    let registry = registry::product(false).unwrap();
    let clock = Box::new(|| NOW + 1000.);
    let state = AdvancedState::new(paths, Arc::new(registry), clock, Arc::new(Fixed));
    let core = Connection::open_in_memory().unwrap();
    core.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)").unwrap();
    let mut reader = Reader { state, core };
    if mode != "write" {
        assert!(reader.state.attach(&reader.core).unwrap());
    }
    #[cfg(feature = "current")]
    match mode.as_str() {
        "write" => write(&mut reader),
        _ => again(&mut reader),
    }
    #[cfg(not(feature = "current"))]
    older(&mut reader);
    reader.state.close();
}
