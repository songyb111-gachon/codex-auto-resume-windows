//! `plug.py` (seat S7.2a): the one module core reaches of this edition - its plug, `AdvancedPlug`, and its kinds of
//! notice.
//!
//! core (car-policy's `edition::load`) takes the plug only when [`PLUG_API`] is the number core was built with, and
//! makes it once for each home ([`create`]). Every hook hands its question to the runtime (`crate::runtime`), which asks
//! the registry's capabilities in the state each one is in; nothing is opened, read or written until a hook needs it,
//! and with no capability on every decision point answers as NULL does. What it adds is on its surfaces (P10,
//! `crate::surfaces::answer`, seat S7.3a).

mod hooks;

use std::sync::{Arc, OnceLock};

use car_config::Paths;
use car_machine::json::{Map, Str, Value};
use car_policy::plug::{
    Alternative, Answer, Channel, Edition, Errand, Hook, HookFailed, Ledger, Plug, Point,
    StartRoute, Surface, Unloaded, View,
};

use crate::capabilities::Said;
use crate::runtime::{Options, Raise, Shared};

/// `PLUG_API`: written out rather than read from core - the check is whether this crate was written for the core
/// beside it, and a number taken from that core would agree with any core at all. 9 (v0.6.27 beta, seat GF1): core asks
/// P23 (`verify`), which this plug wants only while goal_continuation (the one capability that answers there, seat GF2's
/// try) is on or watched.
pub const PLUG_API: i64 = 9;

/// `NOTICE_KINDS`: this edition's kinds of notice a person can keep on screen until clicked - an id, the notifier kinds
/// it covers, and the key of its words in every language. `python_returned` stays registered and is never raised (D8,
/// the maintainer's Q1 (a)).
pub const NOTICE_KINDS: &[(&str, &[&str], &str)] = &[
    ("near_limit", &["near_limit"], "msg.toast_near_limit"),
    (
        "near_limit_not_stopped",
        &["near_limit_not_stopped"],
        "msg.toast_near_limit_not_stopped",
    ),
    (
        "near_limit_press_resume",
        &["near_limit_press_resume"],
        "msg.toast_near_limit_press_resume",
    ),
    (
        "near_limit_not_continued",
        &["near_limit_not_continued"],
        "msg.toast_near_limit_not_continued",
    ),
    (
        "update_offered",
        &["update_offered"],
        "msg.toast_update_offered",
    ),
    (
        "restart_gave_up",
        &["restart_gave_up"],
        "msg.toast_restart_gave_up",
    ),
    (
        "account_changed",
        &["account_changed"],
        "msg.toast_account_changed",
    ),
    (
        "accounts_exhausted",
        &["accounts_exhausted"],
        "msg.toast_accounts_exhausted",
    ),
    (
        "python_returned",
        &["python_returned"],
        "msg.toast_python_returned",
    ),
];

/// `register_notice_kinds()`: NOTICE_KINDS registered with core; registering again replaces, so a second plug in one
/// process changes nothing.
pub fn register_notice_kinds() {
    for (kind, notices, key) in NOTICE_KINDS {
        let mut words = Map::new();
        for locale in car_words::l10n::LOCALES {
            let text = car_words::l10n::text(key, locale, &[]).unwrap_or_else(|| (*key).to_owned());
            words.insert((*locale).into(), Value::Str(text.into()));
        }
        let notices = Value::Array(
            notices
                .iter()
                .map(|notice| Value::Str((*notice).into()))
                .collect(),
        );
        let _ = car_policy::settings::notice_kinds::register(
            &Value::Str((*kind).into()),
            &notices,
            &Value::Object(words),
        );
    }
}

/// What the plug's own runtime is made with, asked once, at the first hook that needs it.
pub type MakeOptions = Box<dyn Fn() -> Options + Send + Sync>;

/// What `codex` and `served_elsewhere` reach (car-config's `Os`, for `inuse.tell`'s `Path.resolve()`).
pub type OsSource = Box<dyn Fn() -> car_config::Os + Send + Sync>;

/// `AdvancedPlug(paths, **options)`: the advanced edition's plug. Every capability is off until a person turns it on,
/// and while none is on every decision answers as NULL does.
pub struct AdvancedPlug {
    pub paths: Paths,
    options: MakeOptions,
    os: OsSource,
    runtime: OnceLock<Arc<Shared>>,
}

fn failed<T>(result: Result<T, Raise>) -> Result<T, HookFailed> {
    result.map_err(|_| HookFailed)
}

/// A decision point's answer as core takes it: a word of its closed set, else DEFER (core checks it again).
pub(crate) fn decided(said: Said) -> Answer<Alternative> {
    match said.text().and_then(Alternative::parse) {
        Some(word) => Answer::Is(word),
        None => Answer::Defer,
    }
}

impl AdvancedPlug {
    pub fn new(paths: Paths, options: MakeOptions, os: OsSource) -> AdvancedPlug {
        AdvancedPlug {
            paths,
            options,
            os,
            runtime: OnceLock::new(),
        }
    }

    /// `self.runtime`: made at the first hook that needs it.
    pub fn runtime(&self) -> &Arc<Shared> {
        self.runtime.get_or_init(|| {
            let made = Shared::new(self.paths.clone(), (self.options)());
            #[cfg(feature = "soak-probe")]
            crate::memprobe::watch(&made);
            made
        })
    }

    /// The runtime if one was made (`self._runtime`).
    pub fn made(&self) -> Option<&Arc<Shared>> {
        self.runtime.get()
    }

    fn ask(&self, point: Point, args: &[&Value]) -> Result<Said, HookFailed> {
        failed(self.runtime().enter(|runtime| runtime.ask(point, args)))
    }
}

/// `create(paths)`: the plug for the installation whose home is `paths`, and this edition's kinds of notice registered
/// with core as it is made.
pub fn create(paths: Paths, options: MakeOptions, os: OsSource) -> AdvancedPlug {
    register_notice_kinds();
    AdvancedPlug::new(paths, options, os)
}
