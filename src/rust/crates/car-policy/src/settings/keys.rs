//! Typed keys and the ordered field schema.

pub use super::choices::*;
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
    (Choice $name:ident($ty:ident::$default:ident)) => {
        entry!(Choice $name($ty::$default, C::Choice($ty::WORDS)))
    };
    (Choice $name:ident($ty:ident::$default:ident, $coerce:expr)) => {
        entry!(field($name().name, D::Str($name().default.as_str()), $coerce))
    };
    (Text $name:ident($default:expr, $coerce:expr)) => {
        entry!(field($name().name, D::Str($default), $coerce))
    };
    (Optional $name:ident($coerce:expr)) => {
        entry!(field($name().name, D::Null, $coerce))
    };
    (Object $name:ident($coerce:expr)) => {
        entry!(field($name().name, D::Null, $coerce))
    };
    (List $name:ident($coerce:expr)) => {
        entry!(field($name().name, D::EmptyList, $coerce))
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
    (Choice $name:ident($ty:ident::$default:ident $(, $coerce:expr)?)) => {
        pub const fn $name() -> SettingKey<$ty> {
            SettingKey { name: stringify!($name), default: $ty::$default }
        }
        declare!(@text $name);
    };
    (Text $name:ident($default:expr, $coerce:expr)) => {
        pub const fn $name<'a>() -> SettingKey<&'a Str> {
            static DEFAULT: Str = Str::lit($default);
            SettingKey { name: stringify!($name), default: &DEFAULT }
        }
        declare!(@text $name);
    };
    (Optional $name:ident($coerce:expr)) => {
        pub const fn $name<'a>() -> SettingKey<Option<&'a Str>> {
            SettingKey { name: stringify!($name), default: None }
        }
        declare!(@text $name);
    };
    (@text $name:ident) => {
        impl Settings {
            pub fn $name(&self) -> Lax<Str> {
                self.read_text($name().name)
            }
        }
    };
    (List $name:ident($coerce:expr)) => {
        pub const fn $name<'a>() -> SettingKey<&'a [Value]> {
            SettingKey { name: stringify!($name), default: &[] }
        }
        impl Settings {
            pub fn $name(&self) -> Lax<Vec<Value>> {
                match self.borrow($name()) {
                    Ok(items) => Lax::Typed(items.to_vec()),
                    Err(raw) => Lax::Odd(raw.clone()),
                }
            }
        }
    };
    (Object $name:ident($coerce:expr)) => {
        pub const fn $name<'a>() -> SettingKey<Option<&'a Map>> {
            SettingKey { name: stringify!($name), default: None }
        }
        impl Settings {
            pub fn $name(&self) -> Lax<Map> {
                match self.borrow($name()) {
                    Ok(Some(items)) => Lax::Typed(items.clone()),
                    Ok(None) => Lax::Odd(Value::Null),
                    Err(raw) => Lax::Odd(raw.clone()),
                }
            }
        }
    };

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

macro_rules! resolve {
    ($input:ident, Switch $name:ident) => { resolve!(@scalar $input,Switch $name); };
    ($input:ident, Integer $name:ident) => { resolve!(@scalar $input,Integer $name); };
    ($input:ident, Number $name:ident) => { resolve!(@scalar $input,Number $name); };
    ($input:ident, $other:ident $name:ident) => {};
    (@scalar $input:ident,$kind:ident $name:ident) => {
        if $input == $name().name { return Some(Scalar::$kind($name())); }
    };
}

macro_rules! schema {
    ($($kind:ident $name:ident ( $($args:tt)* )),* $(,)?) => {
        $(declare!($kind $name ($($args)*));)*
        pub static FIELDS: &[Field] = &[$(entry!($kind $name ($($args)*))),*];

        pub fn scalar(name: &str) -> Option<Scalar> {
            $(resolve!(name, $kind $name);)*
            None
        }
    };
}

schema! {
    Integer max_recovery_attempts(4, 1, 20),
    Integer max_no_progress(3, 1, 10),
    Integer max_chain_continuations(6, 1, 10),
    Choice retry_timing(RetryTiming::Normal),
    Number detection_lookback_hours(6.0, 0.0, 168.0),
    Switch notifications(true),
    Switch show_tray(true),
    Switch notification_card(true),
    Switch start_with_codex(false),
    Switch allow_agent_created_threads(false),
    Choice theme(Theme::System),
    Choice panel_theme(PanelTheme::Same),
    Choice design(Design::Soft),
    Switch reduce_motion(false),
    Optional codex_exe(C::OptionalText),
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
    Text stall_after(needsyou::DEFAULT_STALL, C::Own(needsyou::STALL_WAITS, &needsyou::OWN_STALL)),
    Switch needs_you_sound(false, needsyou::SOUND_FIELD),
    Choice interface_language(InterfaceLanguage::System),
    Choice continuation_language(ContinuationLanguage::Follow),
    Choice continuation_style(Style::Standard, C::Style),
    Choice custom_message_mode(MessageMode::Global),
    Optional custom_message(C::Custom),
    Optional custom_message_usage_limit(C::Custom),
    Optional custom_message_rate_limit_transient(C::Custom),
    Optional custom_message_network_transient(C::Custom),
    Optional custom_message_timeout(C::Custom),
    Optional custom_message_server_5xx(C::Custom),
    Optional custom_message_stream_interrupted(C::Custom),
    Object custom_message_by_thread(C::ByThread),
    Text quiet_hours_start(quiet::DEFAULT_START, C::Own(quiet::STARTS, &quiet::OWN_CLOCK)),
    Text quiet_hours_end(quiet::DEFAULT_END, C::Own(quiet::TIMES, &quiet::OWN_CLOCK)),
    Text quiet_hours_days(quiet::DEFAULT_DAYS, C::Own(quiet::DAY_CHOICES, &quiet::OWN_DAYS)),
    Choice default_tier(Tier::Automatic),
    Integer objection_minutes(5, 1, 60),
    Switch observe_only(false),
    Choice new_conversation_policy(NewConversation::Resume),
    Choice project_policy(ProjectPolicy::Every),
    Text project_keys_always("", C::Keys),
    Text project_keys_never("", C::Keys),
    Text retry_wait_1("s5", C::Own(ladder::FIRST_WAITS, &ladder::OWN_FIRST)),
    Text retry_wait_2("m15", C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER)),
    Text retry_wait_3("m15", C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER)),
    Text retry_wait_4("m15", C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER)),
    Text retry_wait_5("m15", C::Own(ladder::LATER_WAITS, &ladder::OWN_LATER)),
    Switch retry_jitter(false),
    Text chain_time_ceiling(ladder::DEFAULT_CEILING, C::Own(ladder::CEILINGS, &ladder::OWN_CEILING)),
    Choice task_changed_guard(TaskGuard::Off),
    Text context_guard(guards::DEFAULT_CONTEXT_GUARD, C::Own(guards::CONTEXT_GUARDS, &guards::OWN_CONTEXT)),
    Text ask_after_sleep_minutes(power::DEFAULT_SLEEP, C::Own(power::SLEEP_WAITS, &power::OWN_SLEEP)),
    Switch wait_for_network(false, power::NETWORK_FIELD),
    Choice keep_awake(KeepAwake::Off),
    Text keep_awake_hours(power::DEFAULT_AWAKE_CAP, C::Own(power::AWAKE_CAPS, &power::OWN_AWAKE_CAP)),
    Choice memory_guard(MemoryGuard::Off),
    Text memory_guard_limit(memguard::DEFAULT_LIMIT, C::Own(memguard::LIMITS, &memguard::LIMIT_OWN)),
    Switch status_file(false, statusfile::FIELD),
    List codex_homes(C::Homes),
    Switch home_suggestions(true, homefind::SWITCH),
    List home_suggestions_dismissed(C::Dismissed),
    Choice notice_click(NoticeClick::Page),
    List notices_stay(C::NoticeKinds),
}

/// Resolve a configurable failure category without constructing a field name.
pub fn recovery(category: &str) -> Option<SettingKey<bool>> {
    Some(match category {
        "usage_limit" => recover_usage_limit(),
        "network_transient" => recover_network_transient(),
        "timeout" => recover_timeout(),
        "rate_limit_transient" => recover_rate_limit_transient(),
        "server_5xx" => recover_server_5xx(),
        "stream_interrupted" => recover_stream_interrupted(),
        _ => return None,
    })
}

/// Resolve an event through the switch that governs it.
pub fn notification(event: &str) -> Option<SettingKey<bool>> {
    let event = GOVERNED_BY
        .iter()
        .find(|(name, _)| *name == event)
        .map_or(event, |(_, by)| *by);
    Some(match event {
        "interruption" => notify_interruption(),
        "starting" => notify_starting(),
        "result" => notify_result(),
        "stopped" => notify_stopped(),
        "needs_you" => notify_needs_you(),
        "needs_you_invalid" => notify_needs_you_invalid(),
        "needs_you_policy" => notify_needs_you_policy(),
        "needs_you_auth" => notify_needs_you_auth(),
        "needs_you_failure" => notify_needs_you_failure(),
        _ => return None,
    })
}
