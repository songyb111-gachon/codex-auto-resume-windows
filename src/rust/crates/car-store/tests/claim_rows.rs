//! ledger_tests covers the inner savepoint and nu_c_ledger_statements covers SQL refusals.
//! Here a second reader checks every cell after reserve_ledgered, then the same plug tries again.
use car_machine::json::{Map, Value};
use car_policy::plug::{
    Alternative, Answer, ClaimDecision, ClaimQuestion, Guarded, Hook, HookFailed, Plug, Point,
};
use car_store::{Store, claims::Claim, records::Register, session::Links};
use rusqlite::{Connection, types::Value as Cell};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const NOW: f64 = 1_700_000_100.25;
struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
struct Local;
impl Links for Local {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

fn register(store: &Store, n: u8) -> String {
    let id = format!("{n:02x}").repeat(32);
    let mut record = Map::new();
    for (name, value) in [
        ("interruption_id", Value::from(id.as_str())),
        (
            "thread_id",
            Value::from(format!("0a1b2c3d-0001-7000-8000-{n:012}").as_str()),
        ),
        (
            "turn_id",
            Value::from(format!("0a1b2c3d-0002-7000-8000-{n:012}").as_str()),
        ),
        ("category", Value::from("server_5xx")),
        ("completed_at", Value::Float(110.0)),
        ("started_at", Value::Float(105.0)),
        ("ordinal", Value::from(i64::from(n))),
        ("uncertain", Value::Bool(false)),
        ("limit_type", Value::from("x")),
        ("reset_at", Value::Null),
    ] {
        record.insert(name.into(), value);
    }
    assert!(store.register(&record, NOW, &Register::default()).unwrap());
    id
}

fn rows(db: &Connection) -> Vec<[Cell; 3]> {
    db.prepare("SELECT * FROM entries ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[derive(Clone, Copy, Debug)]
enum Reply {
    Defer,
    Hold,
    WrongWord,
    Failure,
    Panic,
}

#[derive(Debug, PartialEq)]
struct Call {
    record: Value,
    now: f64,
    points: Vec<Point>,
    inside: Vec<Vec<Value>>,
}

struct Writer {
    attach: String,
    first: Reply,
    calls: Arc<Mutex<Vec<Call>>>,
}
impl Plug for Writer {
    fn claim_question(&self, q: ClaimQuestion<'_>) -> Hook<ClaimDecision> {
        let ledger = q.connection;
        let first = self.calls.lock().unwrap().is_empty();
        if first {
            ledger.execute(&self.attach, &[]).unwrap();
        }
        ledger
            .execute(
                "UPDATE side.entries SET payload=? WHERE id=1",
                &[Value::Float(q.now)],
            )
            .unwrap();
        ledger
            .execute("DELETE FROM side.entries WHERE id=2", &[])
            .unwrap();
        ledger
            .execute(
                "INSERT INTO side.entries VALUES(3, ?, ?)",
                &[Value::from("new"), Value::Null],
            )
            .unwrap();
        let inside = ledger
            .execute("SELECT * FROM side.entries ORDER BY id", &[])
            .unwrap();
        // An earlier failure must never look like the deliberate panic.
        self.calls.lock().unwrap().push(Call {
            record: q.record.as_value().clone(),
            now: q.now,
            points: q.carried.to_vec(),
            inside,
        });
        match if first { self.first } else { Reply::Defer } {
            Reply::Defer => Ok(Answer::Defer),
            Reply::Hold => Ok(Answer::Is(ClaimDecision::Hold)),
            Reply::WrongWord => Ok(Answer::Is(Alternative::Silent).decision()),
            Reply::Failure => Err(HookFailed),
            Reply::Panic => panic!("after all three changes"),
        }
    }
}

fn expected(record: Map, now: f64, points: &[Point]) -> Call {
    Call {
        record: Value::Object(record),
        now,
        points: points.to_vec(),
        inside: vec![
            vec![1_i64.into(), "old".into(), Value::Float(now)],
            vec![3_i64.into(), "new".into(), Value::Null],
        ],
    }
}
fn changed(now: f64) -> Vec<[Cell; 3]> {
    vec![
        [Cell::Integer(1), Cell::Text("old".into()), Cell::Real(now)],
        [Cell::Integer(3), Cell::Text("new".into()), Cell::Null],
    ]
}

#[test]
fn a_claim_owns_only_its_writes_and_its_failure() {
    use Reply::*;
    let both = &[Point::Text, Point::Schedule][..];
    let granted = (true, None, None);
    let held = (
        false,
        Some("submission_safe".to_owned()),
        Some("held".to_owned()),
    );
    for (reply, points, answer, failures, commits) in [
        (Defer, both, &granted, 0, true),
        (WrongWord, both, &granted, 0, true),
        (Hold, &[], &held, 0, false),
        (Failure, &[], &granted, 1, false),
        (Panic, &[], &granted, 1, false),
        (Failure, both, &held, 1, false),
        (Panic, both, &held, 1, false),
    ] {
        let dir = std::env::temp_dir().join(format!(
            "claim-rows-{}-{reply:?}-{}",
            std::process::id(),
            points.len()
        ));
        std::fs::create_dir(&dir).unwrap();
        let home = Home(dir);
        let store = Store::open(&home.0, Arc::new(Local)).unwrap();
        store.set_enabled(true, NOW).unwrap();
        let id = register(&store, 1);
        let before = store.get(&id).unwrap().unwrap();
        let path = home.0.join("side.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE entries(id INTEGER PRIMARY KEY, label, payload);
 INSERT INTO entries VALUES(1,'old',7),(2,NULL,7.0);",
        )
        .unwrap();
        let original = vec![
            [Cell::Integer(1), Cell::Text("old".into()), Cell::Integer(7)],
            [Cell::Integer(2), Cell::Null, Cell::Real(7.0)],
        ];
        assert_eq!(rows(&db), original);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let plug = Guarded::new(Box::new(Writer {
            attach: format!(
                "ATTACH '{}' AS side",
                path.to_string_lossy().replace('\'', "''")
            ),
            first: reply,
            calls: calls.clone(),
        }));
        let claim = Claim {
            plugged: true,
            carried: points.iter().rev().copied().collect(),
            ..Default::default()
        };
        let reserve = |key: &str, at| {
            store
                .reserve_ledgered(key, at, &claim, Some(&plug))
                .unwrap()
        };
        let at = NOW + 10.0;
        assert_eq!(&reserve(&id, at), answer, "{reply:?} {points:?}");
        let mut trace = vec![expected(before.clone(), at, points)];
        assert_eq!(*calls.lock().unwrap(), trace);
        assert_eq!(plug.failures(), failures);
        assert_eq!(rows(&db), if commits { changed(at) } else { original });
        if answer.0 {
            assert_eq!(
                reserve(&id, at + 1.0),
                (
                    false,
                    Some("submission_safe".into()),
                    Some("possibly_sent".into())
                )
            );
            assert_eq!(*calls.lock().unwrap(), trace);
        } else {
            assert_eq!(store.get(&id).unwrap(), Some(before));
        }
        if !commits {
            let retry = if answer.0 { register(&store, 2) } else { id };
            trace.push(expected(
                store.get(&retry).unwrap().unwrap(),
                at + 2.0,
                points,
            ));
            assert_eq!(reserve(&retry, at + 2.0), granted);
            assert_eq!(*calls.lock().unwrap(), trace);
            assert_eq!(rows(&db), changed(at + 2.0));
            assert_eq!(plug.failures(), failures);
        }
    }
}
