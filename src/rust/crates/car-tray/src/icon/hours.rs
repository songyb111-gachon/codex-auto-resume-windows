use super::*;
use crate::{plan::set, stage, wire::decode};
use car_platform::registry::{
    Call as Read, FakeRegistry, Root::CurrentUser, TYPE_DWORD, Value as Setting,
};

// A promoted icon with the chevron switched off. One real query through
// the registry fixture per placement decision, no installed paths.
fn reads(count: usize) -> usize {
    use car_platform::ui::tray::Placement;
    let mut placement = Placement::default();
    let reg = FakeRegistry::new();
    reg.seed(
        CurrentUser,
        Placement::NOTIFY_KEY,
        &[("SystemTrayChevronVisibility", Setting::Int(0), TYPE_DWORD)],
    );
    let start = Instant::now();
    for n in 0..count {
        assert_eq!(
            placement.recorded(&reg, None, "app.exe", start + Duration::from_secs(n as u64)),
            Some(false)
        );
    }
    reg.calls()
        .iter()
        .filter(|c| matches!(c, Read::QueryValueEx { .. }))
        .count()
}

fn simulate(case: &str, old: bool) -> (usize, usize) {
    let mut icon = stage::icon();
    icon.motion.frames = Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), day()).unwrap());
    if case == "locked" {
        icon.message(Message::Session(7), false);
    }
    if case == "rest" {
        set(&mut icon.content.settings, "reduce_motion", true);
    }
    if case == "countdown" {
        icon.content.snapshot = decode(r#"{"waiting":1,"next_at":3701}"#);
    }
    time::WALL.set(Some(100.));
    icon.refresh(false);
    if case == "restart" {
        icon.tray
            .refused
            .borrow_mut()
            .extend([Change::Add, Change::Modify, Change::Add]);
        assert_eq!(icon.message(Message::Restart, false), Some(Input::Restart));
        icon.add();
    }
    LOOKS.set(0);
    let mut count = 0;
    let mut at = Duration::ZERO;
    loop {
        let wait = if old {
            Duration::from_secs(1)
        } else {
            icon.delay(icon.epoch + at, now())
        };
        assert!(wait >= Duration::from_secs(1));
        at += wait;
        if at > Duration::from_secs(3600) {
            break;
        }
        time::WALL.set(Some(100. + at.as_secs_f64()));
        icon.message(Message::Timer(SECOND), false);
        count += 1;
        assert_eq!(icon.last, icon.parts().tooltip());
    }
    assert!(icon.registered);
    assert_eq!(
        icon.motion.pace.is_some(),
        !matches!(case, "locked" | "rest")
    );
    (count, reads(LOOKS.get()))
}

#[test]
fn an_hour_of_timer_calls_and_placement_reads() {
    let mut results = vec![];
    for case in ["rest", "countdown", "moving", "locked", "restart"] {
        let before = simulate(case, true);
        let after = simulate(case, false);
        println!("{case}: {before:?} -> {after:?}");
        results.push((before, after));
    }
    assert_eq!(
        results,
        [
            ((3600, 0), (120, 0)),
            ((3600, 3600), (3600, 3600)),
            ((3600, 3600), (120, 120)),
            ((3600, 0), (120, 0)),
            ((3600, 3600), (121, 121)),
        ]
    );
}

#[test]
fn retries_never_sleep_past_a_build_or_an_unconfirmed_delete() {
    let mut icon = stage::icon();
    let at = icon.epoch;
    icon.motion.retry = Some(at + Duration::from_secs(9));
    assert_eq!(icon.delay(at, now()), Duration::from_secs(9));
    icon.motion.failures = 3;
    assert_eq!(icon.delay(at, now()), Duration::from_secs(30));
    icon.tray.refused.borrow_mut().push_back(Change::Delete);
    icon.set_settings(&decode(r#"{"show_tray":false}"#));
    assert_eq!(icon.delay(at, now()), Duration::from_secs(1));
    icon.message(Message::Timer(SECOND), false);
    assert_eq!(icon.delay(at, now()), Duration::from_secs(30));
}

#[test]
fn only_a_visible_countdown_needs_the_next_second() {
    let mut icon = stage::icon();
    let at = icon.epoch;
    time::WALL.set(Some(100.));
    icon.content.snapshot = decode(r#"{"waiting":1,"next_at":102}"#);
    assert_eq!(icon.delay(at, now()), Duration::from_secs(1));
    set(&mut icon.content.snapshot, "enabled", false);
    assert_eq!(icon.delay(at, now()), Duration::from_secs(30));
    set(&mut icon.content.snapshot, "enabled", true);
    time::WALL.set(Some(102.));
    assert_eq!(icon.delay(at, now()), Duration::from_secs(30));
}
#[test]
fn a_snapshot_shortens_the_wait_and_a_second_one_cannot_postpone_it() {
    let mut icon = stage::icon();
    let at = icon.epoch;
    assert!(icon.alarm.unwrap() >= at + Duration::from_secs(29));
    icon.content.snapshot = decode(r#"{"waiting":1,"next_at":6000}"#);
    time::WALL.set(Some(100.));
    icon.message(Message::Changed, false);
    let first = icon.alarm.unwrap();
    assert!(first <= Instant::now() + Duration::from_secs(1));
    icon.message(Message::Changed, false);
    assert_eq!(icon.alarm, Some(first));
    icon.message(Message::Timer(SECOND), false);
    assert_eq!(icon.last, icon.parts().tooltip());
}

thread_local! {pub(super) static LOOKS:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};}

#[test]
fn review_paint_crosses_countdown() {
    let mut icon = stage::icon();
    icon.motion.frames = Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), day()).unwrap());
    icon.content.snapshot = decode(r#"{"enabled":true,"waiting":1,"next_at":100.001}"#);
    time::WALL.set(Some(100.));
    icon.tray.painted_at.set(Some(100.002));
    icon.message(Message::Timer(SECOND), false);
    assert_eq!(time::WALL.get(), Some(100.002));
    assert_eq!(icon.motion.state, ICON_FOR_LIGHT.at("waiting").s());
    icon.next_second(false);
    icon.check_light("checking");
    time::WALL.set(Some(99.));
    icon.message(Message::Changed, false);
    icon.next_second(false);
    icon.check_light("waiting");
}

impl Icon {
    pub(crate) fn next_second(&mut self, attention: bool) {
        assert!(self.alarm.unwrap() <= Instant::now() + Duration::from_secs(1));
        self.message(Message::Timer(SECOND), attention);
    }
    pub(crate) fn ready_frames(&mut self) {
        self.motion.frames =
            Some(IconFrames::new(16, ICON_MOTION.at("tray_fine").i(), day()).unwrap());
        self.refresh(false);
        assert!(self.registered && self.motion.retry.is_none() && !self.unseen());
    }
    pub(crate) fn check_light(&self, light: &str) {
        assert_eq!(
            (self.motion.state, self.last.as_str()),
            (
                ICON_FOR_LIGHT.at(light).s(),
                self.parts().tooltip().as_str()
            )
        );
    }
}
