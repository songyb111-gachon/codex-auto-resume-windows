use super::*;
use std::cell::Cell;
use std::rc::Rc;

struct Power(Rc<Cell<u32>>);

impl PowerPort for Power {
    fn counts(&self) -> Counts {
        Arc::new(|| None)
    }
    fn listener(&self, _: Arc<dyn Fn() + Send + Sync>) -> Box<dyn Listener> {
        unreachable!()
    }
    fn keep_awake(&self, on: bool) -> bool {
        assert!(!on);
        self.0.set(self.0.get() + 1);
        self.0.get() > 1
    }
    fn on_mains(&self) -> Option<bool> {
        unreachable!()
    }
}

#[test]
fn refused_release_is_retried_before_reporting_success() {
    let calls = Rc::new(Cell::new(0));
    let mut waking = Waking::new(
        Box::new(Power(calls.clone())),
        Arc::new(|| Ok(())),
        Box::new(|| 900.),
    );
    waking.awake_since = Some(100.);
    let done = Cell::new(0);
    let log = |line: &str| {
        if line == "no longer keeping this PC awake" {
            done.set(done.get() + 1);
        }
    };
    assert_eq!(waking.let_go(&log), Some(100.));
    assert_eq!(done.get(), 0);
    assert_eq!(waking.let_go(&log), None);
    waking.stop(&log);
    assert_eq!((calls.get(), done.get()), (2, 1));
}

#[test]
fn awake_limit_shortens_only_a_long_wait() {
    let mut waking = Waking::new(
        Box::new(Power(Rc::default())),
        Arc::new(|| Ok(())),
        Box::new(|| 1000.),
    );
    waking.awake_since = Some(1000.);
    waking.update_limit(1000., Some(900));
    assert_eq!(waking.cap_wait(30.), 30.);
    assert!((899.0..=900.).contains(&waking.cap_wait(3600.)));
    waking.update_limit(1000., None);
    assert_eq!(waking.cap_wait(3600.), 3600.);
}

#[test]
fn backward_clock_does_not_extend_awake_limit() {
    let mut waking = Waking::new(
        Box::new(Power(Rc::default())),
        Arc::new(|| Ok(())),
        Box::new(|| 1000.),
    );
    waking.counts = Arc::new(|| Some((2000., 2000.)));
    waking.update_limit(1000., Some(900));
    waking.counts = Arc::new(|| Some((2900., 2900.)));
    waking.update_limit(500., Some(900));
    assert!(waking.spent);
}
