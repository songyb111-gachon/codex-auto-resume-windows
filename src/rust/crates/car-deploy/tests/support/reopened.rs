//! The Dashboard an update closed: asked before a file moves, and opened again once on whatever way the update ends.
use super::*;

/// The points of an update with a window open, from the first to the last.
fn points() -> Vec<String> {
    let (s, mut case) = older(true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::clone(&log);
    let guard = crate::points::observe(move |action, name| {
        events.borrow_mut().push(format!("{action}:{name}"));
        Ok(())
    });
    let answer = case.run_install(&s, ARGS, false);
    assert!(answer.is_ok(), "{answer:?} {:?}", case.lines);
    drop(guard);
    log.take()
}

#[test]
fn a_closed_dashboard_opens_again_once_wherever_the_update_stops() {
    // Those of a removal that goes on whatever happens to one file, and of the stand-in window itself.
    const NEVER: [&str; 5] = [
        "reopen:",
        "close:",
        "retired member:",
        "retired tree:",
        "closing step:",
    ];
    let all = points();
    let closed = all.iter().position(|p| p == "closed:dashboard").unwrap();
    let moves = |p: &String| {
        ["moved:", "copy:", "replaced:"]
            .iter()
            .any(|m| p.starts_with(m))
    };
    assert!(!all[..closed].iter().any(moves), "{all:?}");
    assert!(all[closed..].iter().any(moves), "{all:?}");
    assert_eq!(all.iter().filter(|p| *p == "reopen:dashboard").count(), 1);
    let mut stops = 0;
    for (index, point) in all.iter().enumerate().skip(closed + 1) {
        if NEVER.iter().any(|n| point.starts_with(n)) {
            continue;
        }
        let (s, mut case) = older(true);
        let (seen, opened) = (Cell::new(0), Rc::new(Cell::new(0)));
        let count = Rc::clone(&opened);
        let guard = crate::points::observe(move |action, _| {
            if action == "reopen" {
                count.set(count.get() + 1);
            }
            seen.set(seen.get() + 1);
            if seen.get() == index + 1 {
                return Err(Unreadable::Denied);
            }
            Ok(())
        });
        let first = case.run_install(&s, ARGS, false);
        drop(guard);
        let told = format!("{index} {point}");
        // The setup program's own next step, in the same process.
        if let Err(stop) = first {
            stops += 1;
            let count = Rc::clone(&opened);
            let guard = crate::points::observe(move |action, _| {
                if action == "reopen" {
                    count.set(count.get() + 1);
                }
                Ok(())
            });
            let mut case = again();
            case.reopen = stop.reopen;
            let answer = case.run_install(&s, ARGS, false);
            drop(guard);
            let left = answer.err().and_then(|stop| stop.reopen).is_some();
            assert!(!left, "{told}: still owed {:?}", case.lines);
        }
        assert_eq!(opened.get(), 1, "{told}");
    }
    assert!(stops > 30, "{stops}");
}
