use car_machine::json::Value;
use car_tray::{paint::Canvas, plan::Plan};
use car_ui::clock::Clock;
use std::time::{Duration, Instant};

#[path = "../../car-harness/src/bench/alloc.rs"]
mod alloc;

#[global_allocator]
static COUNTING: alloc::Counting = alloc::Counting;

fn plan() -> Plan {
    Plan {
        size: [600, 800],
        scale: 1.,
        rtl: false,
        card: [0, 0, 600, 800],
        items: vec![],
        targets: vec![],
    }
}

#[test]
fn warm_paint() {
    let c = Canvas::new("en", &Value::Null, "").unwrap();
    let clock = Clock::at_moment(Duration::ZERO);
    let plan = plan();
    let paint = || c.paint(&plan, &clock, |_| {}).unwrap();
    drop(paint());
    let mut times = [Duration::ZERO; 100];
    alloc::start();
    for time in &mut times {
        let start = Instant::now();
        drop(paint());
        *time = start.elapsed();
    }
    let counts = alloc::stop();
    times.sort();
    eprintln!("100 paints {counts:?} {:?} {:?}", times[49], times[94]);
    assert_eq!((counts.allocations, counts.bytes), (0, 0));
}
