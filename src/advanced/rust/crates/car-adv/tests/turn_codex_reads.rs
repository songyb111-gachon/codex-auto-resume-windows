//! A hook that reads Codex's own databases lets the runtime's turn go while SQLite waits for Codex's lock. A read of
//! Codex's `state_N.sqlite` (the sessions hook, the turns, lineage and conversation reads) that waited SQLite's whole
//! busy time (car-codex `sql::connect`, 3 s) in the turn would hold every other capability's hook behind it.
//!
//! The proof is ordered, not timed: thread one has the turn and reads a database another connection holds an exclusive
//! lock on; thread two can lift that lock only in the turn. Where the read's busy wait lets the turn go, thread two
//! gets in, lifts the lock, and the read succeeds; where it keeps it, thread two waits until the read has given up
//! (SQLite's own busy time), and the read fails.

use std::sync::{Arc, mpsc};

use car_adv_machine::RuntimeTurn;

fn codex_home(name: &str) -> std::path::PathBuf {
    let home =
        std::env::temp_dir().join(format!("car-v0627-auditbugs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a scratch Codex home");
    home
}

#[test]
fn a_read_of_codexs_database_lets_the_turn_go_while_codex_holds_its_lock() {
    let home = codex_home("codex-reads");
    let database = home.join("state_5.sqlite");
    let writer = rusqlite::Connection::open(&database).expect("the database");
    writer
        .execute_batch("CREATE TABLE t (n INTEGER); INSERT INTO t VALUES (1), (2);")
        .expect("its table");
    // Codex in the middle of a write: no reader gets a shared lock until it ends.
    writer.execute_batch("BEGIN EXCLUSIVE").expect("the lock");

    let turn = Arc::new(RuntimeTurn::default());
    let (inside, entered) = mpsc::channel::<()>();
    let reader = {
        let (turn, home) = (turn.clone(), home.to_string_lossy().into_owned());
        std::thread::spawn(move || {
            turn.enter(|| {
                inside.send(()).unwrap();
                let connection = car_adv_codex::codex::turns::connect(
                    &car_codex::system::PolicyOs,
                    &home,
                    "state",
                    &[],
                )
                .map_err(|_| "no connection".to_owned())?;
                connection
                    .query_row("SELECT count(*) FROM t", [], |row| row.get::<_, i64>(0))
                    .map_err(|error| error.to_string())
            })
        })
    };
    entered.recv().unwrap();
    // Codex ends its write - in the turn, which it gets only while the read lets the turn go.
    let lifted = {
        let turn = turn.clone();
        std::thread::spawn(move || turn.enter(|| writer.execute_batch("ROLLBACK").is_ok()))
    };
    assert!(lifted.join().unwrap(), "the lock was lifted");
    assert_eq!(
        reader.join().unwrap(),
        Ok(2),
        "the read waited SQLite's busy time in the turn, so the lock could not be lifted before it gave up"
    );
    let _ = std::fs::remove_dir_all(&home);
}
