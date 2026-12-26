//! One real worker, the window's own queue and a Forward press. No installer runs.
use super::*;
use crate::{
    Facts, Page, Words,
    runner::{HEAR_BUDGET, HEAR_INTERVAL},
};
use car_ui::clock::{Clock, Motion};

fn setup() -> Window {
    Window::new(Flow::setup(Facts::default(), &[]), Words::new("en"))
}

fn flood() -> (Session, mpsc::Receiver<Message>) {
    let (send, receive) = mpsc::channel();
    let task: Work = Box::new(|_, updates| {
        for n in 1..=20_000 {
            updates.tell(Delivery::Unpacked(f64::from(n) / 20_000.));
        }
        for n in 0..2_000 {
            updates.line(&format!("line {n}"));
        }
        9 // Finish without looking for a shortcut on the user's desktop.
    });
    (
        Session {
            task: Some(task),
            send,
            answer: None,
            root: PathBuf::new(),
            run: Run::default(),
        },
        receive,
    )
}

fn finish(w: &Window) {
    assert_eq!(w.page, Page::Finish);
    assert_eq!(w.code, Some(9));
    let mut lines = w.log.lines();
    for n in 0..2_000 {
        assert_eq!(lines.next().unwrap(), format!("line {n}"));
    }
    assert_eq!(lines.collect::<Vec<_>>(), ["Exit code: 9"]);
}

#[test]
fn forward_shows_progress_before_the_worker_and_hears_a_bounded_batch_at_a_time() {
    let mut w = setup();
    let c = Clock::new(Motion::Nothing);
    let (mut session, receive) = flood();
    w.press(Action::Forward, &c);
    assert_eq!(w.press(Action::Forward, &c), Effect::Start);
    assert_eq!(w.page, Page::Progress);
    assert_eq!(HEAR_INTERVAL, Duration::from_millis(30));
    assert_eq!(HEAR_BUDGET, Duration::from_millis(20));
    session.start(w.flow.clone());
    let start = Instant::now();
    let mut turns = 0;
    while w.running() {
        assert!(start.elapsed() < Duration::from_secs(15));
        let mut count = 0;
        for message in Session::batch(&receive) {
            let Message::Tell(d) = message else { panic!() };
            session.run.tell(d);
            count += 1;
        }
        assert!(count <= 1024);
        turns += usize::from(count > 0);
        session.run.hear(&mut w, &c);
        std::thread::yield_now();
    }
    assert!(turns >= 22);
    finish(&w);
}

#[test]
#[ignore = "opens a window that is never shown: run it through gui_lock.sh"]
fn the_hidden_setup_window_answers_within_a_hundred_ms_through_the_flood() {
    use car_ui::theme::{Appearance, Design, Theme};
    let mail = Rc::new(RefCell::new(Mail::default()));
    let mut native = Native::prepare(
        setup(),
        &mail,
        Theme::new(Appearance::Light, Design::Soft, None),
        1.,
        car_platform::ui::Pixels::new(-32000, -32000, 1000, 800),
        Motion::Nothing,
        None,
    )
    .unwrap();
    let (mut session, receive) = flood();
    native.deliver(|w, c| w.press(Action::Forward, c));
    let start = native.deliver(|w, c| w.press(Action::Forward, c));
    assert_eq!(native.scene.borrow().view.page, Page::Progress);
    native.paint().unwrap();
    let probe = native.handle.answer_probe();
    let (stop, finished) = mpsc::channel();
    let checking = car_machine::stack::spawn_deep(move || {
        let mut calls = 0;
        while finished.try_recv() == Err(mpsc::TryRecvError::Empty) {
            assert!(probe(), "WM_NULL timed out after {calls} answers");
            calls += 1;
            std::thread::sleep(Duration::from_millis(5));
        }
        calls
    });
    session.effect(&mut native, start);
    let began = Instant::now();
    while native.scene.borrow().window.running() {
        assert!(began.elapsed() < Duration::from_secs(30));
        assert!(!matches!(events::pump(), Going::Over(_)));
        session.turn(&mut native, &receive);
        native.paint().unwrap();
        events::rest(Until::Time(HEAR_INTERVAL));
    }
    let _ = stop.send(());
    while !checking.is_finished() {
        assert!(!matches!(events::pump(), Going::Over(_)));
        std::thread::yield_now();
    }
    assert!(checking.join().unwrap() > 0);
    assert!(!native.handle.seen());
    finish(&native.scene.borrow().window);
}
