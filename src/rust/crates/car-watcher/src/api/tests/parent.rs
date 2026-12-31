use super::*;

#[test]
fn parent_stop_reaches_the_held_child_event() {
    let base = std::env::temp_dir().join(format!("car-watcher-parent-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let home = base.join("home");
    std::fs::create_dir_all(&home).expect("scratch home");
    let home_text = home.to_string_lossy().into_owned();
    let project_root = base.join("app").to_string_lossy().into_owned();
    let plug = Arc::new(SharedPlug::new(counting));
    let events = Arc::new(Events::new());
    let state = Arc::new(Mutex::new(None));
    let mut launcher = SystemLauncher {
        child: None,
        here: home.clone(),
        image: PathBuf::new(),
        project_root: project_root.clone(),
        plug: Arc::clone(&plug),
        events: Arc::clone(&events),
        state: Arc::clone(&state),
        maker: None,
        popup: crate::surface::new_popup(),
    };
    let watcher = Watcher {
        events: Arc::clone(&events),
        state,
        home: Some(home_text.clone()),
        project_root: project_root.clone(),
        plug: Arc::clone(&plug),
        popup: crate::surface::new_popup(),
        acted: Default::default(),
        thread: Mutex::new(None),
    };
    let event = launcher.prepare_stop(&home).expect("held for the child");
    assert!(!event.wait(0.));
    let answer = watcher.stop();
    let reached = event.wait(0.);
    drop(event);
    let _ = std::fs::remove_dir_all(&base);
    assert_eq!((answer, reached), (1, true));
}
