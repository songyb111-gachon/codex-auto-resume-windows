//! A proxy request may supply its own locale environment.
use std::collections::HashMap;

thread_local! {
    /// A test seam (seat proxy5j2, the advanced proxy; the product sets none): the environment of the process that asked
    /// - the variables `l10n` reads - where it is another process than this one ([`with_environ`]).
    pub(super) static ENVIRON: std::cell::RefCell<Option<HashMap<String, String>>> = const { std::cell::RefCell::new(None) };
}

/// `body` with `locale` reading the language variables of `environ` (a name absent is unset), not this process's own.
pub fn with_environ<R>(environ: Option<HashMap<String, String>>, body: impl FnOnce() -> R) -> R {
    struct Restore(Option<HashMap<String, String>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            ENVIRON.with(|held| *held.borrow_mut() = before);
        }
    }
    let before = ENVIRON.with(|held| std::mem::replace(&mut *held.borrow_mut(), environ));
    let _restore = Restore(before);
    body()
}
