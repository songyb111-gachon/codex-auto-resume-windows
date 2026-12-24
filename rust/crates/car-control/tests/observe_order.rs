//! Observe only is one switch kept in two places, the settings file and the state every send asks. Another save is let in
//! only once both say what this one said (PLAT-5): otherwise a save that stops between the two could write the state last,
//! and Observe only would stand in the file while the state let sends through.

mod twin_common;

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use car_machine::json::{Map, Str, Value};
use car_machine::pyfile;
use car_store::session::Links;
use car_store::{Options, Store};

struct NoLinks;

impl Links for NoLinks {
    fn is_symlink(&self, _path: &std::path::Path) -> bool {
        false
    }
}

fn store(folder: &std::path::Path) -> Store {
    Store::open_with(
        folder,
        Options {
            migrate: true,
            check: true,
            clock: Box::new(|| 1_790_000_000.0),
            links: Arc::new(NoLinks),
        },
    )
    .unwrap()
}

fn observe_only(on: bool) -> Value {
    let mut map = Map::new();
    map.insert(Str::from("observe_only"), Value::Bool(on));
    Value::Object(map)
}

#[test]
fn the_file_is_held_until_the_state_says_the_same() {
    let made = twin_common::made("observe-order");
    let state = made.control.state_dir();
    drop(store(&state));
    made.control.update_settings(&observe_only(true)).unwrap();
    let file = made.control.settings_path();
    let lock = file.with_file_name("settings.json.lock");
    // Another program writes into the state: the save below stops between the file and the state, as one that is put
    // aside there would.
    let (busy, begun) = channel();
    let writer = {
        let state = state.clone();
        std::thread::spawn(move || {
            store(&state)
                .submission_guard("none", |_| {
                    busy.send(()).unwrap();
                    for _ in 0..500 {
                        let said = std::fs::read_to_string(&file).unwrap_or_default();
                        if said.contains("\"observe_only\": false") {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    // The save is written and on its way to the state.
                    std::thread::sleep(Duration::from_millis(200));
                    pyfile::sole(&lock).map_err(|error| error.raw_os_error())
                })
                .unwrap()
        })
    };
    begun.recv().unwrap();
    made.control.update_settings(&observe_only(false)).unwrap();
    let held = writer.join().unwrap();
    assert_eq!(held.unwrap_err(), Some(pyfile::IN_USE), "let go too early");
    let on = store(&state)
        .settings()
        .unwrap()
        .get("observe_only")
        .cloned();
    assert_eq!(on, Some(Value::Bool(false)));
}
