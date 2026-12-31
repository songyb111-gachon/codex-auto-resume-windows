//! The check pressed on Diagnostics over a state that will not open: the watcher's host answers with the refusal
//! itself, its code and its sentence, as every other call of the control layer does.
use super::*;
use car_control::error::{ControlError, Failure};
use car_watcher::checkhost::WatcherHost;

/// A damaged state in a scratch home, checked through the watcher's host and opened by the control layer itself.
fn refused(name: &str, damage: impl FnOnce(&Path), held: bool) -> ControlError {
    let folder = std::env::temp_dir().join(format!(
        "car-watcher-refusals-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("codex")).unwrap();
    let plain = control(&folder);
    let state = plain.state_dir();
    std::fs::create_dir_all(&state).unwrap();
    drop(car_store::Store::open(&state, plain.host.links()).unwrap());
    damage(&state.join("state.sqlite"));

    // The older watcher's hold, on a thread of its own as a mutex belongs to the thread that took it.
    let (taken, wait) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let holder = held.then(|| {
        let state = state.clone();
        std::thread::spawn(move || {
            let guard = SystemHost::new("").watcher_mutex(&state);
            taken.send(guard.is_ok()).unwrap();
            let _ = released.recv();
        })
    });
    if held {
        assert!(wait.recv().unwrap(), "{name}: the scratch state's mutex");
    }

    let paths = plain.paths.clone();
    let host = Arc::new(WatcherHost::new(
        Arc::clone(&plain.host),
        Arc::new(Guarded::null()),
        Arc::new(move |_: &Path| Ok(paths.clone())),
        Arc::new(|| Ok(Value::Null)),
    ));
    let home = PathBuf::from(&plain.paths.home);
    let bundled = host.checkup_for_bundle(&home, b"key").map(|_| ());
    let checked = Control::new(plain.paths.clone(), host, Arc::new(Guarded::null()))
        .detection_check()
        .map(|_| ());
    let opened = plain.open_current().map(|_| ());

    drop(release);
    if let Some(holder) = holder {
        holder.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(checked, opened, "{name}: the refusal of the open itself");
    let Err(Failure::Control(refusal)) = checked else {
        panic!("{name}: {checked:?}");
    };
    let carried = bundled.expect_err("the bundle's check over the same state");
    assert_eq!(carried.as_control().as_ref(), Some(&refusal), "{name}");
    refusal
}

fn told(sql: &'static str) -> impl FnOnce(&Path) {
    move |file| {
        car_store::session::connect(file)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }
}

#[test]
fn a_state_an_older_watcher_owns_says_the_upgrade_is_pending() {
    let older = told("PRAGMA user_version=4; PRAGMA application_id=0");
    let refusal = refused("older", older, true);
    assert_eq!(refusal.code, "upgrade_pending");
    assert_eq!(
        refusal.message.as_str(),
        Some(car_store::open::UPGRADE_PENDING)
    );
}

#[test]
fn a_newer_versions_state_says_to_update_this_installation() {
    let refusal = refused("newer", told("PRAGMA user_version=99"), false);
    assert_eq!(refusal.code, "newer_state");
    assert_eq!(
        refusal.message.as_str(),
        Some(car_control::layer::NEWER_STATE)
    );
}

#[test]
fn a_state_that_is_no_database_says_why_it_is_unavailable() {
    let broken = |file: &Path| std::fs::write(file, b"never a database").unwrap();
    let refusal = refused("broken", broken, false);
    assert_eq!(refusal.code, "store_unavailable");
    let said = refusal.message.as_str().unwrap();
    assert!(said.starts_with("local state is unavailable: "), "{said}");
}
