use super::*;
use car_machine::lax::Decode;

// The existing vocabularies own the spellings. Variant order follows their display order.
macro_rules! choices {
    ($type:ident, $words:path, $($variant:ident),+ $(,)?) => {
        #[doc = concat!("A supported ", stringify!($type), " choice in display order.")]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $type { $($variant),+ }

        impl $type {
            pub const WORDS: &'static [&'static str] = $words;
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub const fn as_str(self) -> &'static str {
                Self::WORDS[self as usize]
            }

            pub fn parse(word: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|choice| choice.as_str() == word)
            }
        }

        const _: () = assert!($type::ALL.len() == $type::WORDS.len());

        impl Decode for $type {
            fn decode(raw: &Value) -> Option<Self> {
                let Value::Str(word) = raw else {return None};
                Self::parse(word.as_str()?)
            }

            fn encode(&self) -> Value {
                Value::lit(self.as_str())
            }
        }
    };
}

choices!(
    RetryTiming,
    words::RETRY_TIMINGS,
    Conservative,
    Normal,
    Aggressive,
    Custom
);
choices!(Theme, words::THEMES, System, Light, Dark);
choices!(PanelTheme, words::PANEL_THEMES, Same, System, Light, Dark);
choices!(Design, words::DESIGNS, Soft, Classic, Plain);
choices!(
    Style,
    continuation::STYLES,
    Minimal,
    Standard,
    Detailed,
    Custom
);
choices!(MessageMode, continuation::CUSTOM_MODES, Global, PerReason);
choices!(
    Tier,
    words::TIERS,
    Automatic,
    ObjectionWindow,
    AskFirst,
    NotifyOnly
);
choices!(
    NewConversation,
    words::NEW_CONVERSATION_POLICIES,
    Resume,
    NotifyOnly
);
choices!(
    ProjectPolicy,
    words::PROJECT_POLICIES,
    Every,
    OnlyListed,
    ExceptListed
);
choices!(TaskGuard, guards::TASK_GUARDS, Off, Hold, Tell);
choices!(KeepAwake, power::KEEP_AWAKE_MODES, Off, OnAc, Always);
choices!(MemoryGuard, memguard::MODES, Off, Warn, Stop);
choices!(NoticeClick, words::NOTICE_CLICKS, Page, Chat, Codex);

macro_rules! languages {
    ($ty:ident, $words:path, $first:ident) => {
        choices!(
            $ty, $words, $first, En, Ko, Ja, ZhCn, ZhTw, Es, De, Fr, PtBr, Ru, It, Tr, Pl, Uk, Vi,
            Id, Ar, He, Fa, Cs, Hu, Th
        );
    };
}

languages!(InterfaceLanguage, l10n::CHOICES, System);
languages!(ContinuationLanguage, words::CONTINUATION_LANGUAGES, Follow);
