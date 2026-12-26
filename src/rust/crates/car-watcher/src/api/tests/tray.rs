use super::*;
#[test]
fn menu_and_popup_refresh_the_stored_switch_before_the_next_tick() {
    let base = std::env::temp_dir().join(format!("car-v0629-mtry-toggle-{}", std::process::id()));
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let home_text = home.to_string_lossy().into_owned();
    let project_root = base.join("app").to_string_lossy().into_owned();
    let paths = crate::app::paths(Some(&home_text), &project_root).unwrap();
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let watcher = Watcher {
        events: Arc::new(Events::new()),
        state: Arc::new(Mutex::new(Some(paths.state_dir))),
        home: Some(home_text),
        project_root,
        plug: Arc::new(SharedPlug::new(counting)),
        popup: crate::surface::new_popup(),
        acted: Default::default(),
        thread: Mutex::new(None),
    };
    let control = watcher.control().unwrap();
    control.set_enabled(false).unwrap();
    {
        let mut popup = crate::surface::held(&watcher.popup);
        popup.adopt(&crate::surface::catalog());
        popup.snapshot = Some(Map::from([("enabled".into(), false.into())]));
    }
    for (kind, enabled) in [("toggle", true), ("popup", false)] {
        let args = Map::from([
            ("paused".into(), enabled.into()),
            ("call".into(), "set_enabled".into()),
            ("args".into(), Value::Array(vec![enabled.into()])),
        ]);
        let Value::Object(reply) = watcher.post_action(kind, &args) else {
            panic!()
        };
        assert_eq!(reply.get("ok"), Some(&true.into()), "{reply:?}");
        let event = watcher.events.next(std::time::Duration::ZERO);
        let Some(Value::Object(event)) = event else {
            panic!("no snapshot for {kind}")
        };
        let Some(Value::Object(s)) = event.get("snapshot") else {
            panic!()
        };
        assert_eq!(s.get("enabled"), Some(&enabled.into()));
        if kind == "popup" {
            let Some(Value::Object(field)) = event.get("popup") else {
                panic!()
            };
            assert!(reply.contains_key("revision"));
            assert_eq!(field.get("revision"), reply.get("revision"));
        }
    }
    drop(control);
    drop(watcher);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn seen_is_bounded_by_the_presented_failure() {
    let base = std::env::temp_dir().join(format!("car-v0629-mtry-mark-{}", std::process::id()));
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let text = home.to_string_lossy().into_owned();
    let paths = crate::app::paths(Some(&text), &text).unwrap();
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let watcher = Watcher {
        events: Arc::new(Events::new()),
        state: Arc::new(Mutex::new(Some(paths.state_dir))),
        home: Some(text.clone()),
        project_root: text,
        plug: Arc::new(SharedPlug::new(counting)),
        popup: crate::surface::new_popup(),
        acted: Default::default(),
        thread: Mutex::new(None),
    };
    let control = watcher.control().unwrap();
    watcher.post_action("failure_seen", &Map::from([("through".into(), 10.into())]));
    assert_eq!(control.failure_seen_at().unwrap(), Some(10.));
    assert!(
        control
            .failure_unseen(Some(&Map::from([("failed_at".into(), 20.into())])))
            .unwrap()
    );
    let _ = std::fs::remove_dir_all(base);
}
