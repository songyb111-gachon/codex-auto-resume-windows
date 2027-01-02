//! A home a person takes out of Settings and puts back before the watcher looks: it was removed all the same.
use super::*;

struct Scene {
    world: World,
    extra: Side,
    homes: Homes,
    settings: With,
    waiting: String,
    // Release the home after all connections to its state.
    made: twin_common::Made,
}

fn list(paths: &[std::path::PathBuf]) -> Value {
    let homes = With(paths.to_vec()).values();
    let mut all = homes.into_object().unwrap();
    all.insert("quiet_hours_start".into(), "23:00".into());
    Value::Object(all)
}

/// A listed home with one waiting recovery, both looked at once.
fn scene(name: &str) -> Scene {
    let made = twin_common::made(name);
    let world = World::at(&made.folder, BASE, &|_, _, _| Arc::new(Guarded::null()));
    let extra = Side::at(&made.folder.join("extra"), BASE);
    let mut homes = Homes::new();
    let mut settings = With(vec![extra.codex()]);
    made.control.update_settings(&list(&settings.0)).unwrap();
    let waiting = watched(&mut homes, &world, &extra, &extra.codex());
    homes.sync(&mut settings, &world.store).unwrap();
    assert_eq!(field(&world.store, &waiting, "state"), "waiting_reset");
    Scene {
        made,
        world,
        extra,
        homes,
        settings,
        waiting,
    }
}

impl Scene {
    fn save(&self, paths: &[std::path::PathBuf]) {
        self.made.control.update_settings(&list(paths)).unwrap();
    }

    fn look(&mut self) {
        self.homes
            .sync(&mut self.settings, &self.world.store)
            .unwrap();
    }
}

#[test]
fn a_home_put_back_between_two_looks_was_removed_all_the_same() {
    for running in [true, false] {
        let mut s = scene(&format!("readded-{running}"));
        s.save(&[]);
        s.save(&s.settings.0);
        if !running {
            s.homes = Homes::new();
        }
        s.look();
        let store = &s.world.store;
        assert_eq!(field(store, &s.waiting, "state"), "cancelled", "{running}");
        assert_eq!(field(store, &s.waiting, "last_error"), "home_removed");
        if !running {
            continue;
        }
        // It is watched again for what fails from now on, whatever else is saved and looked at.
        assert!(!s.homes.runs[0].retiring);
        let next = limit(&s.extra, 2, s.extra.clock.now() + 60.0);
        s.homes.runs[0].engine.tick().unwrap();
        let mut other = list(&s.settings.0);
        if let Value::Object(map) = &mut other {
            map.insert("quiet_hours_start".into(), "22:00".into());
        }
        s.made.control.update_settings(&other).unwrap();
        s.look();
        s.look();
        assert_eq!(field(&s.world.store, &next, "state"), "waiting_reset");
        assert_eq!(s.extra.sim.sends.load(Ordering::SeqCst), 0);
        s.extra.clock.turn(130.0);
        s.homes.runs[0].engine.tick().unwrap();
        assert_eq!(s.extra.sim.sends.load(Ordering::SeqCst), 1);
    }
}

/// Its folder was away as it was taken out, so its key could not be read from it.
#[test]
fn a_home_that_was_away_as_it_was_taken_out_was_removed_too() {
    let mut s = scene("readded-away");
    let (there, away) = (s.extra.codex(), s.made.folder.join("away"));
    s.homes = Homes::new();
    std::fs::rename(&there, &away).unwrap();
    s.save(&[]);
    std::fs::rename(&away, &there).unwrap();
    s.save(&s.settings.0);
    s.look();
    assert_eq!(field(&s.world.store, &s.waiting, "state"), "cancelled");
}

/// The mark cannot be written: the removal is refused and the list stays as it was. A save that is refused leaves none.
#[test]
fn a_removal_that_cannot_be_kept_is_refused() {
    let mut s = scene("readded-refused");
    let marks = |s: &Scene| {
        let rows = s.world.store.watched_folders().unwrap();
        rows.iter().filter(|(_, _, removing)| *removing).count()
    };
    let path = s.world.store.state_dir.join("usage-answers.sqlite");
    let before = std::fs::read(s.made.control.settings_path()).unwrap();
    let other = car_store::session::connect(&path).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let refused = s.made.control.update_settings(&list(&[])).unwrap_err();
    let car_control::error::Failure::Control(refused) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(refused.code, "state_busy");
    other.execute_batch("ROLLBACK").unwrap();
    let mut odd = list(&[]);
    if let Value::Object(map) = &mut odd {
        map.insert("quiet_hours_start".into(), "25:99".into());
    }
    s.made.control.update_settings(&odd).unwrap_err();
    assert_eq!(
        std::fs::read(s.made.control.settings_path()).unwrap(),
        before
    );
    assert_eq!(marks(&s), 0);
    s.look();
    assert_eq!(field(&s.world.store, &s.waiting, "state"), "waiting_reset");
    s.save(&[]);
    assert_eq!(marks(&s), 1);
}
