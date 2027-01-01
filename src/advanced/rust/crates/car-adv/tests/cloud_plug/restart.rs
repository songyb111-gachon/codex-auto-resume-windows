use super::*;

fn held(restart: bool) {
    let folder = Folder::new(if restart {
        "resume-week"
    } else {
        "changed-ceiling"
    });
    let ends = OPENS + 26 * 3600;
    let others = [
        idle("usage_meter"),
        Beside(
            shipped("usage_pause"),
            Arc::new(|paths| {
                let world = World {
                    switched: Arc::new(|_| None),
                    ..World::installed()
                };
                Box::new(UsagePause::new(paths.clone(), world))
            }),
        ),
    ];
    let mut watcher = both(&folder, &others);
    watcher.run(CLOSES);
    let week = format!(
        r#"[{{"bucket":"codex","window_minutes":10080,"used_percent":98,"reset_at":{ends}}}]"#
    );
    watcher
        .state()
        .save_meter(
            &car_machine::compat::loads(&week).unwrap(),
            &watcher.now().into(),
        )
        .unwrap();
    watcher.run(OPENS + 1200);
    watcher.run_by(240, OPENS + 25 * 3600);
    assert_eq!(messages(&watcher), 0);
    let at = watcher.now();
    if restart {
        drop(watcher);
        watcher = Watcher::beside(&folder, at, &others);
    } else {
        let state = watcher.state();
        let generation = state.meta().unwrap()["generation"].clone();
        state
            .set_global_hourly(&23.into(), &generation, &"dashboard".into(), &at.into())
            .unwrap();
    }
    watcher.run_by(240, ends);
    assert_eq!(messages(&watcher), 0);
    watcher.run(ends + 900);
    assert_eq!(messages(&watcher), 1, "{:?}", watcher.words());
}

#[test]
fn the_weekly_hold_survives_a_restart() {
    held(true);
}
#[test]
fn the_weekly_hold_survives_a_ceiling_change() {
    held(false);
}
