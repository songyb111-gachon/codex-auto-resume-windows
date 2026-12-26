//! A card borrows the runtime itself, and a job it starts holds it weakly.
use std::sync::{Arc, Weak};

use car_adv::control::context::{Context, Owner};
use car_adv::control::kit::{is, text};
use car_adv::control::resets::call;
use car_adv::courier::feed;
use car_adv::runtime::Shared;

fn shared(name: &str) -> (std::path::PathBuf, Arc<Shared>) {
    let home = std::env::temp_dir().join(format!("car-v0629-r9-{name}-{}", std::process::id()));
    let root = car_adv::product::project_root();
    let paths = car_adv::product::hook::paths_of(home.to_str().unwrap(), &root).expect("paths");
    let options = car_adv::product::options(&paths, &root);
    (home, Shared::new(paths, options))
}

#[test]
fn a_card_sees_the_runtime_itself_and_every_change_at_once() {
    let (home, shared) = shared("control");
    shared.enter(|runtime| {
        let lent: &dyn Context = runtime;
        assert!(std::ptr::eq(lent.state(), &*runtime.state));
        assert!(std::ptr::eq(lent.registry(), &*runtime.registry));
        assert!(std::ptr::eq(lent.paths(), &runtime.paths));
        assert!(std::ptr::eq(lent.faults(), &*runtime.faults));
        // Another writer's row, through one borrow: no snapshot before it.
        assert!(feed::read(lent.state()).unwrap().is_none());
        feed::save(&runtime.state, feed::UNKNOWN, 123.0).unwrap();
        assert!(feed::read(lent.state()).unwrap().is_some());
        // A fault told after the borrow is met, and gone when it is.
        let steers = || call(lent, "steers", &[0.0.into()], &[]);
        assert!(steers().is_ok());
        runtime.faults.set("steers", true);
        assert!(steers().is_err());
        runtime.faults.set("steers", false);
        assert!(steers().is_ok());
    });
    drop(shared);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn a_job_never_keeps_the_runtime_or_its_database() {
    let (home, shared) = shared("owner");
    let owner: Weak<dyn Owner> = shared.enter(|runtime| {
        feed::save(&runtime.state, feed::UNKNOWN, 123.0).unwrap();
        Context::owner(runtime)
    });
    let mut seen = false;
    owner
        .upgrade()
        .expect("held by the plug")
        .enter(&mut |runtime| {
            seen = is(&text(runtime.paths().home.as_str()), home.to_str().unwrap());
        });
    assert!(seen);
    drop(shared);
    let found = std::thread::spawn(move || owner.upgrade().is_some());
    assert!(
        !found.join().unwrap(),
        "a job after the plug let go finds nothing"
    );
    // The last owner closed the file: nothing of the home is held.
    std::fs::remove_dir_all(home).unwrap();
}
