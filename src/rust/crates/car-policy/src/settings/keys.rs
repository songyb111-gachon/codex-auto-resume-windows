//! Scalar keys and the ordered field schema.

use super::*;
use Coerce as C;
use FieldDefault as D;
use car_machine::lax::Lax;

/// A declared setting whose default and decoded result have the same type.
///
/// ```compile_fail
/// use car_policy::settings::keys::{self, SettingKey};
/// let wrong: SettingKey<bool> = keys::max_no_progress();
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SettingKey<T> {
    name: &'static str,
    default: T,
}

impl<T> SettingKey<T> {
    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub fn default_value(self) -> T {
        self.default
    }

    /// Borrow the original entry before validation, preserving absence and explicit null.
    pub fn lookup<'a>(&self, values: &'a Map) -> Option<&'a Value> {
        values.get(self.name)
    }
}

/// A name resolved at runtime retains the declared type of its key.
#[derive(Clone, Copy, Debug)]
pub enum Scalar {
    Switch(SettingKey<bool>),
    Integer(SettingKey<i64>),
    Number(SettingKey<f64>),
}

impl Scalar {
    pub fn name(self) -> &'static str {
        match self {
            Self::Switch(key) => key.name(),
            Self::Integer(key) => key.name(),
            Self::Number(key) => key.name(),
        }
    }
}

macro_rules! entry {
    (field($name:expr, $default:expr, $coerce:expr $(,)?)) => {
        Field {
            name: $name,
            default: $default,
            coerce: $coerce,
        }
    };
    (Switch $name:ident($($args:tt)*)) => {
        entry!(field($name().name, D::Bool($name().default), C::Boolean))
    };
    (Integer $name:ident($value:expr, $min:expr, $max:expr)) => {
        entry!(field(
            $name().name,
            D::Int($name().default),
            C::Int($min, $max)
        ))
    };
    (Number $name:ident($value:expr, $min:expr, $max:expr)) => {
        entry!(field(
            $name().name,
            D::Float($name().default),
            C::Number($min, $max)
        ))
    };
}

macro_rules! declare {
    (field($($args:tt)*)) => {};
    (Switch $name:ident($value:expr)) => { declare!(Switch $name($value, stringify!($name))); };
    (Switch $name:ident($value:expr, $wire:expr)) => { declare!(@key bool, $name, $wire, $value); };
    (Integer $name:ident($($args:tt)*)) => { declare!(@key i64, $name, stringify!($name), $($args)*); };
    (Number $name:ident($($args:tt)*)) => { declare!(@key f64, $name, stringify!($name), $($args)*); };
    (@key $ty:ty, $name:ident, $wire:expr, $value:expr $(, $min:expr, $max:expr)?) => {
        pub const fn $name() -> SettingKey<$ty> {
            $(assert!($min <= $value && $value <= $max);)?
            SettingKey { name: $wire, default: $value }
        }
        impl Settings {
            pub fn $name(&self) -> Lax<$ty> {
                self.read_key($name())
            }
        }
    };
}

macro_rules! schema {
    ($($kind:ident $($name:ident)? ( $($args:tt)* )),* $(,)?) => {
        $(declare!($kind $($name)? ($($args)*));)*
        pub static FIELDS: &[Field] = &[$(entry!($kind $($name)? ($($args)*))),*];

        pub fn scalar(name: &str) -> Option<Scalar> {
            $($(if name == $name().name {
                return Some(Scalar::$kind($name()));
            })?)*
            None
        }
    };
}

schema! {
    Integer max_recovery_attempts(4, 1, 20),
    Integer max_no_progress(3, 1, 10),
    Integer max_chain_continuations(6, 1, 10),
    field(
        "retry_timing",
        D::Str(ladder::DEFAULT_TIMING),
        C::Choice(words::RETRY_TIMINGS),
    ),
    Number detection_lookback_hours(6.0, 0.0, 168.0),
    Switch notifications(true),
    Switch show_tray(true),
    Switch notification_card(true),
    Switch start_with_codex(false),
    field(
        "theme",
        D::Str(words::DEFAULT_THEME),
        C::Choice(words::THEMES),
    ),
    field(
        "panel_theme",
        D::Str(words::DEFAULT_PANEL_THEME),
        C::Choice(words::PANEL_THEMES),
    ),
    field(
        "design",
        D::Str(words::DEFAULT_DESIGN),
        C::Choice(words::DESIGNS),
    ),
    Switch reduce_motion(false),
    field("codex_exe", D::Null, C::OptionalText),
    Switch recover_usage_limit(true),
    Switch recover_network_transient(true),
    Switch recover_timeout(true),
    Switch recover_rate_limit_transient(true),
    Switch recover_server_5xx(true),
    Switch recover_stream_interrupted(true),
    Switch notify_interruption(true),
    Switch notify_starting(true),
    Switch notify_result(true),
    Switch notify_stopped(true),
    Switch notify_needs_you(false),
    Switch notify_needs_you_invalid(true),
    Switch notify_needs_you_policy(true),
    Switch notify_needs_you_auth(true),
    Switch notify_needs_you_failure(true),
    field(
        needsyou::STALL_FIELD,
        D::Str(needsyou::DEFAULT_STALL),
        C::Own(needsyou::STALL_WAITS, &needsyou::OWN_STALL),
    ),
    Switch needs_you_sound(false, needsyou::SOUND_FIELD),
    field(
        "interface_language",
        D::Str(l10n::SYSTEM),
        C::Choice(l10n::CHOICES),
    ),
    field(
        "continuation_language",
        D::Str(words::FOLLOW_INTERFACE),
        C::Choice(words::CONTINUATION_LANGUAGES),
    ),
    field(
        "continuation_style",
        D::Str(continuation::DEFAULT_STYLE),
        C::Style,
    ),
    field(
        "custom_message_mode",
        D::Str(continuation::DEFAULT_CUSTOM_MODE),
        C::Choice(continuation::CUSTOM_MODES),
    ),
    field("custom_message", D::Null, C::Custom),
    field("custom_message_usage_limit", D::Null, C::Custom),
    field("custom_message_rate_limit_transient", D::Null, C::Custom),
    field("custom_message_network_transient", D::Null, C::Custom),
    field("custom_message_timeout", D::Null, C::Custom),
    field("custom_message_server_5xx", D::Null, C::Custom),
    field("custom_message_stream_interrupted", D::Null, C::Custom),
    field(continuation::BY_THREAD_FIELD, D::Null, C::ByThread),
    field(
        "quiet_hours_start",
        D::Str(quiet::DEFAULT_START),
        C::Own(quiet::STARTS, &quiet::OWN_CLOCK),
    ),
    field(
        "quiet_hours_end",
        D::Str(quiet::DEFAULT_END),
        C::Own(quiet::TIMES, &quiet::OWN_CLOCK),
    ),
    field(
        "quiet_hours_days",
        D::Str(quiet::DEFAULT_DAYS),
        C::Own(quiet::DAY_CHOICES, &quiet::OWN_DAYS),
    ),
    field(
        "default_tier",
        D::Str(words::DEFAULT_TIER),
        C::Choice(words::TIERS),
    ),
    Integer objection_minutes(5, 1, 60),
    Switch observe_only(false),
    field(
        "new_conversation_policy",
        D::Str("resume"),
        C::Choice(words::NEW_CONVERSATION_POLICIES),
    ),
    field(
        "project_policy",
        D::Str(projects::DEFAULT_POLICY),
        C::Choice(words::PROJECT_POLICIES),
    ),
    field(projects::ALWAYS, D::Str(""), C::Keys),
    field(projects::NEVER, D::Str(""), C::Keys),
    field(
        "retry_wait_1",
        D::Str("s5"),
        C::Own(ladder::FIRST_WAITS, &ladder::OWN_FIRST),
    ),
    field(
        "retry_wait_2",
        D::Str("m15"),
        C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER),
    ),
    field(
        "retry_wait_3",
        D::Str("m15"),
        C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER),
    ),
    field(
        "retry_wait_4",
        D::Str("m15"),
        C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER),
    ),
    field(
        "retry_wait_5",
        D::Str("m15"),
        C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER),
    ),
    Switch retry_jitter(false),
    field(
        "chain_time_ceiling",
        D::Str(ladder::DEFAULT_CEILING),
        C::Own(ladder::CEILINGS, &ladder::OWN_CEILING),
    ),
    field(
        "task_changed_guard",
        D::Str(guards::DEFAULT_TASK_GUARD),
        C::Choice(guards::TASK_GUARDS),
    ),
    field(
        "context_guard",
        D::Str(guards::DEFAULT_CONTEXT_GUARD),
        C::Own(guards::CONTEXT_GUARDS, &guards::OWN_CONTEXT),
    ),
    field(
        power::SLEEP_FIELD,
        D::Str(power::DEFAULT_SLEEP),
        C::Own(power::SLEEP_WAITS, &power::OWN_SLEEP),
    ),
    Switch wait_for_network(false, power::NETWORK_FIELD),
    field(
        power::KEEP_AWAKE_FIELD,
        D::Str(power::DEFAULT_KEEP_AWAKE),
        C::Choice(power::KEEP_AWAKE_MODES),
    ),
    field(
        power::AWAKE_CAP_FIELD,
        D::Str(power::DEFAULT_AWAKE_CAP),
        C::Own(power::AWAKE_CAPS, &power::OWN_AWAKE_CAP),
    ),
    field(
        memguard::GUARD_FIELD,
        D::Str(memguard::DEFAULT_MODE),
        C::Choice(memguard::MODES),
    ),
    field(
        memguard::LIMIT_FIELD,
        D::Str(memguard::DEFAULT_LIMIT),
        C::Own(memguard::LIMITS, &memguard::LIMIT_OWN),
    ),
    Switch status_file(false, statusfile::FIELD),
    field(homes::FIELD, D::EmptyList, C::Homes),
    Switch home_suggestions(true, homefind::SWITCH),
    field(homefind::DISMISSED, D::EmptyList, C::Dismissed),
    field(
        "notice_click",
        D::Str("page"),
        C::Choice(words::NOTICE_CLICKS),
    ),
    field(notice_kinds::FIELD, D::EmptyList, C::NoticeKinds),
}
