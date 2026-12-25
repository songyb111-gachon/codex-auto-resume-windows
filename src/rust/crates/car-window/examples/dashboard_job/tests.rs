use super::*;
use car_ui::{
    clock::Motion,
    render_job::{Json, Misses},
    theme::{Appearance, Design, Theme},
};
fn replies() -> Json {
    let mut list = Vec::new();
    for command in [
        "strings",
        "describe",
        "settings",
        "status",
        "dashboard",
        "statistics",
        "plugin-copy",
        "state-access",
        "host-app",
        "compatibility",
        "power-action",
        "home-suggestion",
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../tests/golden/bridge")
            .join(format!("{command}.json"));
        let file: Json = std::fs::read_to_string(path).unwrap().parse().unwrap();
        let mut entry = Json::Null;
        entry["command"] = command.into();
        entry["reply"] = file["cases"][0]["reply"].clone();
        list.push(entry);
    }
    Json::Array(list)
}
#[test]
fn the_actual_tree_takes_the_job_without_drawing_a_picture() {
    let misses = Misses::default();
    let answers = Answers::read(&replies(), &misses);
    let look = Look {
        theme: Theme::new(Appearance::Light, Design::Soft, None),
        scale: 1.5,
        locale: "en".into(),
        flow: Flow::LeftToRight,
    };
    let mut window = Dashboard {
        epoch: Some(1_800_000_000.),
        ..Default::default()
    };
    let mut stage = window.open(&look, &answers).unwrap();
    assert_eq!(stage.size, (1500, 927));
    let mut notes = Vec::new();
    let clock = Clock::new(Motion::All);
    for (index, page) in PAGES.iter().enumerate() {
        let mut frame = Json::Null;
        frame["page"] = (*page).into();
        frame["sweep"] = 500.into();
        frame["hover"] = format!("page.{page}").into();
        frame["clock"] = 1000.into();
        frame["busy"] = (index == 2).into();
        clock.tick(Duration::from_millis(index as u64 * 100));
        window
            .put(
                &mut stage,
                &look,
                Frame(&frame),
                &clock,
                &answers,
                &mut notes,
            )
            .unwrap();
        let (_, id) = stage
            .named
            .iter()
            .find(|(k, _)| k == &format!("page.{page}"))
            .unwrap();
        assert!(stage.tree.get::<Spoken<Tab>>(*id).unwrap().0.is_chosen());
        assert!(stage.tree.pixels(*id).w > 0);
        assert_eq!(window.form.as_ref().unwrap().data.now, 1_800_000_001.);
    }
    for event in ["hover", "pressed"] {
        let mut f = Json::Null;
        f["page"] = "overview".into();
        f[event] = "overview.toggle".into();
        window
            .put(&mut stage, &look, Frame(&f), &clock, &answers, &mut notes)
            .unwrap();
        let id = stage
            .named
            .iter()
            .find(|(k, _)| k == "overview.toggle")
            .unwrap()
            .1;
        assert!(stage.tree.pixels(id).w > 0);
    }
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(misses.all(), Vec::<String>::new());
}

#[test]
fn a_paused_form_and_busy_frames_drive_the_real_button_and_light() {
    use car_ui::{light::State, tree::Widget};
    let misses = Misses::default();
    let mut list = replies();
    for item in list.as_array_mut().unwrap() {
        let command = item["command"].as_str().unwrap();
        if matches!(command, "dashboard" | "status") {
            item["reply"]["status"]["enabled"] = false.into();
        }
    }
    let answers = Answers::read(&list, &misses);
    let look = Look {
        theme: Theme::new(Appearance::Dark, Design::Classic, None),
        scale: 1.,
        locale: "en".into(),
        flow: Flow::LeftToRight,
    };
    let mut window = Dashboard {
        epoch: Some(1800000000.),
        ..Default::default()
    };
    let mut stage = window.open(&look, &answers).unwrap();
    let mut notes = vec![];
    let clock = Clock::new(Motion::All);
    for (at, busy) in [
        (0, false),
        (100, true),
        (249, true),
        (251, true),
        (500, false),
    ] {
        let mut frame = Json::Null;
        frame["busy"] = busy.into();
        frame["clock"] = at.into();
        frame["moment"] = at.into();
        clock.tick(Duration::from_millis(at));
        window
            .put(
                &mut stage,
                &look,
                Frame(&frame),
                &clock,
                &answers,
                &mut notes,
            )
            .unwrap();
        let s = &window.form.as_ref().unwrap().shell;
        let toggle = s.nodes.id("overview.toggle").unwrap();
        let b = &stage.tree.get::<Spoken<Button>>(toggle).unwrap().0;
        assert_eq!(b.name(), car_window::hero::word("en", "action.resume"));
        assert_eq!(b.touch().is_ready(), !busy);
        assert_eq!(b.touch().looks_ready(&clock), !busy || at < 250);
        let light = &stage.tree.get::<Spoken<Light>>(s.light).unwrap().0;
        assert_eq!(
            light.state(),
            if busy { State::Checking } else { State::Paused }
        );
    }
    assert!(misses.all().is_empty() && notes.is_empty());
}
