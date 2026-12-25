use super::*;

#[test]
fn the_picture_clock_visits_the_real_pages_and_waits_for_the_bar() {
    let job = r#"{
        "edition":"standard", "locale":"en", "version":"0.6.29-beta.3",
        "flow":"update","from":"0.6.28","targets":["button.forward"],
        "events":[{"unpacked":1.0},{"line":"  Copying the program files into place"},
                  {"line":"progress: files 1/2"}]
    }"#
    .parse::<Json>()
    .unwrap();
    let drawing = Drawing::new().unwrap();
    let t = typesetter(&drawing, "en", Direction::LeftToRight);
    let theme = Theme::new(Appearance::Light, Design::Soft, None);
    let layout = Layout {
        measure: Measuring {
            measure: &t,
            text: TextSize::default(),
            scale: 1.5,
        },
        flow: Direction::LeftToRight,
        theme: &theme,
        work_height: 0,
        commands: Default::default(),
    };
    let mut driver = Driver::new(&job);
    let mut notes = vec![];
    let mut put = |json: &str| driver.put(&json.parse::<Json>().unwrap(), &layout, &mut notes);
    let start = put(r#"{"page":"welcome","hover":"button.forward","moment":0}"#).unwrap();
    assert_eq!((start.room.width, start.room.height), (900, 900));
    assert!(start.node(Action::Forward).is_some());
    let options = put(r#"{"page":"options","pressed":"button.forward","moment":200}"#).unwrap();
    assert_eq!(options.page, Page::Options);
    assert!(options.node(Action::SignIn).is_none());
    assert!(put(r#"{"page":"welcome"}"#).is_err());
    assert!(put(r#"{"page":"progress","progress":4}"#).is_err());
    let working = put(r#"{"page":"progress","progress":1,"log":false,"moment":500}"#).unwrap();
    assert!(working.node(Action::Log).is_none());
    assert!(put(r#"{"page":"finish","progress":2,"moment":520}"#).is_err());
    assert!(put(r#"{"page":"progress","progress":0}"#).is_err());
    let heard = put(r#"{"page":"progress","log":true,"progress":3,"moment":1000}"#).unwrap();
    assert!(heard.node(Action::Log).is_some());
    let filling = put(r#"{"page":"finish","moment":1500}"#).unwrap();
    assert_eq!(filling.page, Page::Progress);
    assert!(filling.node(Action::Forward).is_none());
    let end = put(r#"{"page":"finish","moment":2000}"#).unwrap();
    assert_eq!(end.page, Page::Finish);
    assert!(notes.is_empty());
    assert!(driver.window.flow.updates_installed());
    assert_eq!(driver.window.bar.shown(&driver.clock), 1.);
    assert_eq!(
        driver.window.log,
        "  Copying the program files into place\r\nExit code: 0\r\n"
    );
}
