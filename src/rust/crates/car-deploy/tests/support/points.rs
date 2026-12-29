//! Per-test observer. No environment switch or callback in the worker.
use crate::event::Answer;
use std::cell::RefCell;

type Listener = Box<dyn FnMut(&str, &str) -> Answer<()>>;
thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}
pub(crate) struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        LISTENER.with(|slot| *slot.borrow_mut() = None);
    }
}
pub(crate) fn observe(listener: impl FnMut(&str, &str) -> Answer<()> + 'static) -> Guard {
    LISTENER.with(|slot| assert!(slot.replace(Some(Box::new(listener))).is_none()));
    Guard
}
pub(crate) fn at(action: &str, name: &str) -> Answer<()> {
    LISTENER.with(|slot| match slot.borrow_mut().as_mut() {
        Some(listener) => listener(action, name),
        None => Ok(()),
    })
}
