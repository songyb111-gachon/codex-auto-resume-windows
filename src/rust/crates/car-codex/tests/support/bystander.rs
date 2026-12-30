//! Two app roots are open, and a program that only looks holds the conversation's lock file for one question. Each
//! caller that has to tell the roots apart by the lock's owner asks past it.
use super::{
    Backend, THREAD,
    desktop::{Stand, main_path, row},
};
use car_codex::system::System;
use car_machine::json::Value;
use std::{path::Path, sync::Arc};

const MONITOR: (i64, i64) = (60, 90);
const WRITER: (i64, i64) = (40, 170);

pub fn check(home: &Path, path: &str, updated: &str) {
    let folder = home.join("thread-writer-locks");
    let lock = folder.join(format!("{THREAD}.lock"));
    let lock = lock.to_string_lossy();
    let home = home.to_string_lossy();
    let stand = |engine: &str, first: &[(i64, i64)], cost: u64| {
        let rows = vec![
            row(10, 1, &main_path("26.1201.0.0"), 100, true),
            row(20, 10, path, 120, true),
            row(30, 1, &main_path("26.1229.0.0"), 150, true),
            row(WRITER.0, 30, engine, WRITER.1, true),
            row(50, 1, path, 80, false),
            row(MONITOR.0, 1, r"C:\tools\monitor.exe", MONITOR.1, false),
        ];
        let mut stand = Stand::new(rows, &[20]);
        stand.next_cost_ms = cost.into();
        stand.signed_engines = vec![path.into(), updated.into()];
        stand.set_lock(&lock, vec![WRITER]);
        stand
            .answers
            .lock()
            .unwrap()
            .extend([first.to_vec(), vec![WRITER]]);
        Arc::new(stand)
    };
    let config = car_config::Os::here(false, Arc::new(NoLinks));
    // Another engine beside the writer, or an owner that began at another time, is no bystander.
    // A first answer after the ceiling tells the roots apart for nobody, however quick the next ones are.
    for (first, cost, told) in [
        (&[WRITER][..], 0, true),
        (&[MONITOR, WRITER], 0, true),
        (&[WRITER, MONITOR], 0, true),
        (&[WRITER, (50, 80)], 0, false),
        (&[WRITER, (MONITOR.0, 91)], 0, false),
        (&[MONITOR], 0, false),
        (&[WRITER], 1_000, true),
        (&[WRITER], 31_000, false),
    ] {
        let system = stand(path, first, cost);
        let mut backend = Backend::new(system.clone(), &home, path, false, "test");
        let (app, loaded) = backend.app_with_writer(Some(THREAD)).unwrap();
        let mut main = system.process_identity(&30.into()).unwrap();
        if let Value::Object(map) = &mut main {
            map.insert("server".into(), Value::Null);
        }
        let main = if told { main } else { Value::Null };
        let app = (app, loaded) == (main, told);

        let mut backend = Backend::new(stand(updated, first, cost), &home, path, true, "test");
        backend.seek_writer(THREAD);
        let next = backend.home_writer(&config).map(|next| next.codex_exe);
        let next = next.map(|next| next.to_lowercase()) == told.then(|| updated.to_lowercase());

        // A second conversation's lock, so that only the remembered one can name the engine.
        let other = folder.join("0a1b2c3d-0001-7000-8000-000000000002.lock");
        std::fs::write(&other, []).unwrap();
        let system = stand(updated, first, cost);
        system.set_lock(&other.to_string_lossy(), vec![(20, 120)]);
        let hint = updated.to_lowercase();
        let found = car_codex::compat::probes::recorded_recovery(
            (system.as_ref(), &home),
            None,
            |_| (Ok(()), Value::Null),
            Some((&hint, Some(THREAD))),
            &|_| None,
            &config,
        );
        std::fs::remove_file(other).unwrap();
        let found = found.0.0.ok().map(|image| image.to_lowercase()) == told.then_some(hint);
        assert_eq!(
            (app, next, found),
            (true, true, true),
            "the app, the home's writer and the remembered conversation: {first:?} {cost} ms"
        );
    }
}

#[derive(Debug)]
struct NoLinks;
impl car_config::Links for NoLinks {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}
