//! The engine supplied by the proxy, scoped to this thread.
use super::{Backend, Path, Value};

/// A test seam of the advanced proxy (advserve `ops_proxy5d2`): the probe's engine as a test stands in for it - the
/// signature's answer, core's engine check and the children. The product stands none in: car-codex's own and
/// car-platform's starter answer ([`stand_in`] is never called outside advserve).
pub trait Hands {
    /// `pairing.official_engine(exe)[0] is True`; None: car-codex's own answer.
    fn official(&self, exe: &str) -> Option<bool>;
    /// `backend._compatible()` on the backend made for the scratch home: the `engine_version` it left (a value, as the
    /// reference's `safe_version` reads it), or the class it raised.
    fn compatible(&self, backend: &Backend) -> Result<Value, &'static str>;
    /// `subprocess.run(argv, ...)` for one child (`keep`: its output piped as text, as `_child`'s; else
    /// `_bare_schema`'s): (whether its `returncode == 0`, the `stdout` text it answered), None where it could not
    /// start (OSError, SubprocessError, ValueError) or answered no text where it was kept, or the class of any other
    /// raise.
    fn child(
        &self,
        argv: &[String],
        cwd: &Path,
        env: &[(std::ffi::OsString, std::ffi::OsString)],
        keep: bool,
    ) -> Result<Option<(bool, String)>, &'static str>;
}

thread_local! {
    /// The hands a test stands in for the probe's engine with, on this thread ([`stand_in`]).
    static HANDS: std::cell::RefCell<Option<std::rc::Rc<dyn Hands>>> = const { std::cell::RefCell::new(None) };
}

/// The hands stand while this lives; the ones before come back after.
pub struct Standing(Option<std::rc::Rc<dyn Hands>>);

impl Drop for Standing {
    fn drop(&mut self) {
        let before = self.0.take();
        HANDS.with(|hands| *hands.borrow_mut() = before);
    }
}

/// Stand `hands` in for the probe's engine on this thread (advserve's test seam).
pub fn stand_in(hands: std::rc::Rc<dyn Hands>) -> Standing {
    Standing(HANDS.with(|held| held.borrow_mut().replace(hands)))
}

pub(super) fn hands() -> Option<std::rc::Rc<dyn Hands>> {
    HANDS.with(|hands| hands.borrow().clone())
}
