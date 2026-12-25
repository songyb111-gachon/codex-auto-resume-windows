use super::*;
use crate::runtime::outside_the_gil;
use car_policy::plug::Guarded;
use std::sync::mpsc::channel;

#[test]
fn recursion_and_a_cell_taken_by_a_surface_raise_the_same_class() {
    let home = Home::new("recursion");
    home.plain().runtime().enter(|runtime| {
        let def = runtime.registry.get(ID).unwrap();
        let ask = || runtime.call(def, |_| Ok(()));
        runtime
            .call(def, |_| {
                assert_eq!(ask().unwrap_err().class, "RecursionError");
                Ok(())
            })
            .unwrap();
        let cell = runtime.code(ID).unwrap();
        let held = cell.try_borrow_mut().unwrap();
        assert_eq!(ask().unwrap_err().class, "RecursionError");
        drop(held);
        ask().unwrap();
    });
}

#[test]
fn another_caller_waits_outside_the_turn_and_a_third_code_runs() {
    let home = Home::new("wait");
    let plug = home.plain();
    let shared = plug.runtime();
    let (busy, first) = channel();
    let (trying, second) = channel();
    let (release, resume) = channel();
    let (finished, done) = channel();
    let limit = Duration::from_secs(5);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            shared.enter(|r| {
                r.call(r.registry.get(ID).unwrap(), |_| {
                    outside_the_gil(|| {
                        busy.send(()).unwrap();
                        resume.recv_timeout(limit).unwrap();
                    });
                    Ok(())
                })
                .unwrap()
            })
        });
        first.recv_timeout(limit).unwrap();
        scope.spawn(move || {
            shared.enter(|r| {
                trying.send(()).unwrap();
                let answer = r.call(r.registry.get(ID).unwrap(), |_| Ok(42));
                finished.send(answer).unwrap();
            })
        });
        second.recv_timeout(limit).unwrap();
        // This entry is possible only once the second caller has yielded its turn.
        shared
            .enter(|r| r.call(r.registry.get("compact_continue").unwrap(), |_| Ok(())))
            .unwrap();
        assert!(done.try_recv().is_err());
        release.send(()).unwrap();
        assert_eq!(done.recv_timeout(limit).unwrap().unwrap(), 42);
    });
}

struct Once(bool);
impl Code for Once {
    fn tend(&mut self, _: &dyn View) -> Option<Spoke> {
        assert!(std::mem::replace(&mut self.0, true), "first call");
        Some(Ok(Said::Defer))
    }
    fn as_any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[test]
fn a_panicking_hook_is_counted_once_and_the_same_slot_is_usable_again() {
    let home = Home::new("panic");
    let plug = home.plug(Arc::new(|d, _| {
        if d.id == ID {
            Some(Box::new(Once(false)))
        } else {
            Some(Box::new(Empty))
        }
    }));
    let shared = plug.runtime().clone();
    let guarded = Guarded::new(Box::new(plug));
    let _ = guarded.tick(&NoView);
    assert_eq!(guarded.failures(), 1);
    shared.enter(|r| {
        assert!(r.calling.borrow().is_empty());
        r.call(r.registry.get(ID).unwrap(), |code| {
            assert!(code.as_any().unwrap().downcast_mut::<Once>().unwrap().0);
            code.tend(&NoView).unwrap().map(|_| ())
        })
        .unwrap()
    });
    let _ = guarded.tick(&NoView);
    assert_eq!(guarded.failures(), 1);
}
