use super::*;

#[test]
fn one_look_bounds_state_retries_but_a_resident_keeps_trying() {
    for once in [false, true] {
        let dir = std::env::temp_dir().join(format!("car-empty-{once}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let db = dir.join("state.sqlite");
        std::fs::write(&db, []).unwrap();
        let mut world = Script {
            trace: Trace {
                case: Ordinary,
                calls: Default::default(),
            },
            dir,
            steps: &[0.; 8],
            index: 0,
            memory: PlugNotices::new(),
        };
        let code = run(&mut world, &mut Loop::new(), once, Some(60));
        let calls = world.trace.calls.borrow();
        let opens = calls.iter().filter(|s| *s == "open").count();
        assert_eq!(std::fs::metadata(db).unwrap().len(), 0);
        assert_eq!(
            (code, opens),
            if once { (1, 3) } else { (0, 8) },
            "{calls:?}"
        );
    }
}
