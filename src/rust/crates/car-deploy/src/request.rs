//! Entry contracts. The bootstrap consumes Force before handing a change to the script.
use crate::output::{Message, Name};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Standard,
    Advanced,
}
impl fmt::Display for Edition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Standard => "standard",
            Self::Advanced => "advanced",
        })
    }
}
impl Edition {
    pub fn other(self) -> Self {
        match self {
            Self::Standard => Self::Advanced,
            Self::Advanced => Self::Standard,
        }
    }
    pub fn statement(self) -> Message<'static> {
        match self {
            Self::Advanced => Message::ToAdvanced,
            Self::Standard => Message::ToStandard,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desktop {
    Preserve,
    Make,
    Remove,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    Keep,
    Purge,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Install(Edition),
    Update(Edition),
    Repair(Edition),
    ToStandard { delete_accounts: bool },
    ToAdvanced,
    Remove(Removal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handover {
    Install,
    Update,
    Another,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Answers,
    Handed(Handover),
    Script,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal<'a> {
    Marketplace,
    Desktop,
    Parameter(&'a str),
    Duplicate(&'static str),
    Missing(&'static str),
    Change(Edition),
    WrongArchive,
    Usage,
    Changed,
    RemovalChanged,
    Busy,
}
impl Refusal<'_> {
    pub fn code(self) -> i32 {
        match self {
            Self::Change(_) | Self::WrongArchive => 14,
            Self::Usage => 2,
            _ => 1,
        }
    }
    pub fn lines(self) -> Vec<Message<'static>>
    where
        Self: 'static,
    {
        self.messages()
    }
}
impl<'a> Refusal<'a> {
    pub fn messages(self) -> Vec<Message<'a>> {
        use Message::*;
        match self {
            Self::Marketplace => vec![WrongMarket],
            Self::Desktop => vec![DesktopConflict],
            Self::Parameter(name) => vec![Binding(Name(name)), BindingId],
            Self::Duplicate(name) => vec![Duplicate(Name(name))],
            Self::Missing(name) => vec![MissingValue(Name(name))],
            Self::Change(to) => vec![
                Blank,
                to.statement(),
                OtherEdition(to, to.other()),
                AskChange,
                AllowChange,
            ],
            Self::WrongArchive | Self::Usage => vec![],
            Self::Changed => vec![Changed, NothingChanged],
            Self::RemovalChanged => vec![Changed],
            Self::Busy => vec![Busy, WaitForInstall],
        }
    }
}

/// Identity comes from the caller's snapshot. It gives no authority to access a location.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ObservedHome<'a> {
    pub edition: Option<Edition>,
    pub version: &'a str,
    pub manifest: &'a str,
    pub pending: Option<&'a str>,
    pub created: u64,
    pub app_created: u64,
    pub saved_accounts: bool,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ExpectedHome<'a> {
    pub edition: Option<Edition>,
    pub version: &'a str,
    pub manifest: Option<&'a str>,
    pub pending: Option<&'a str>,
}
impl ExpectedHome<'_> {
    pub fn matches(&self, now: &ObservedHome<'_>) -> bool {
        self.edition == now.edition
            && self.version == now.version
            && self.manifest.is_none_or(|m| m == now.manifest)
            && self.pending.is_none_or(|p| Some(p) == now.pending)
    }
}

/// Consume by value. Neither the claimed core path nor the home string can become a launch target.
/// The platform will compare both canonical identities before constructing this evidence.
pub struct Claim([u8; 32]);
impl Claim {
    pub fn matched(token: &str, home_matches: bool, core_matches: bool) -> Option<Self> {
        let bytes: [u8; 32] = token.as_bytes().try_into().ok()?;
        (home_matches && core_matches && bytes.iter().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
            .then_some(Self(bytes))
    }
    pub fn consume(self) -> [u8; 32] {
        self.0
    }
}
#[derive(Default)]
pub struct Answers {
    pub progress: bool,
    pub sign_in_answered: bool,
    pub claim: Option<Claim>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub silent: bool,
    pub progress: bool,
}
impl Display {
    pub fn prompt(self) -> bool {
        !self.silent
    }
    pub fn pause(self) -> bool {
        !self.silent
    }
    pub fn window(self) -> bool {
        !self.silent
    }
    pub fn open_after_success(self) -> bool {
        !self.silent
    }
}

pub struct Request<'a> {
    operation: Operation,
    entry: Entry,
    desktop: Desktop,
    skip_startup: bool,
    plugin: &'a str,
    display: Display,
    answers: Option<Answers>,
    expected: Option<ExpectedHome<'a>>,
    warn_accounts: bool,
}

pub enum Asked<'a> {
    AnswersOnly,
    Transaction(Request<'a>),
}

#[derive(Default)]
struct Flags<'a> {
    skip: bool,
    uninstall: bool,
    purge: bool,
    allow: bool,
    delete: bool,
    silent: bool,
    make: bool,
    remove: bool,
    plugin: Option<&'a str>,
    market: Option<&'a str>,
    answers: bool,
    mode: Option<Handover>,
    edition: Option<Edition>,
}

const KEYS: [&str; 13] = [
    "SkipStartup",
    "Uninstall",
    "Purge",
    "AllowEditionChange",
    "DeleteSavedAccounts",
    "Silent",
    "DesktopShortcut",
    "NoDesktopShortcut",
    "PluginName",
    "MarketplaceName",
    "Answers",
    "Handover",
    "Edition",
];

fn bind<'a>(args: &[&'a str], setup: bool) -> Result<Flags<'a>, Refusal<'a>> {
    let mut f = Flags::default();
    let mut seen = [false; KEYS.len()];
    let mut iter = args.iter().copied();
    while let Some(raw) = iter.next() {
        let Some(word) = raw.strip_prefix('-') else {
            if setup {
                return Err(Refusal::Usage);
            }
            if f.plugin.is_none() {
                f.plugin = Some(raw)
            } else if f.market.is_none() {
                f.market = Some(raw)
            } else {
                return Err(Refusal::Parameter(raw));
            }
            continue;
        };
        let Some(index) = KEYS.iter().position(|k| k.eq_ignore_ascii_case(word)) else {
            return Err(if setup {
                Refusal::Usage
            } else {
                Refusal::Parameter(word)
            });
        };
        if setup && !matches!(index,0|3..=5|10..=12) {
            return Err(Refusal::Usage);
        }
        if !setup && index >= 10 {
            return Err(Refusal::Parameter(word));
        }
        let key = KEYS[index];
        if !setup && seen[index] {
            return Err(Refusal::Duplicate(key));
        }
        seen[index] = true;
        let mut value = || {
            iter.next().ok_or(if setup {
                Refusal::Usage
            } else {
                Refusal::Missing(key)
            })
        };
        match key {
            "SkipStartup" => f.skip = true,
            "Uninstall" => f.uninstall = true,
            "Purge" => f.purge = true,
            "AllowEditionChange" => f.allow = true,
            "DeleteSavedAccounts" => f.delete = true,
            "Silent" => f.silent = true,
            "DesktopShortcut" => f.make = true,
            "NoDesktopShortcut" => f.remove = true,
            "PluginName" => f.plugin = Some(value()?),
            "MarketplaceName" => f.market = Some(value()?),
            "Answers" => f.answers = true,
            "Handover" => {
                f.mode = Some(match value()?.to_ascii_lowercase().as_str() {
                    "install" => Handover::Install,
                    "update" => Handover::Update,
                    "another" => Handover::Another,
                    _ => return Err(Refusal::Usage),
                })
            }
            "Edition" => {
                f.edition = Some(match value()?.to_ascii_lowercase().as_str() {
                    "standard" => Edition::Standard,
                    "advanced" => Edition::Advanced,
                    _ => return Err(Refusal::Usage),
                })
            }
            _ => unreachable!(),
        }
    }
    if setup && f.answers == f.mode.is_some() {
        return Err(Refusal::Usage);
    }
    if f.market.is_some_and(|m| m != "codex-auto-resume-windows") {
        return Err(Refusal::Marketplace);
    }
    if f.make && f.remove {
        return Err(Refusal::Desktop);
    }
    if f.plugin
        .is_some_and(|p| p.eq_ignore_ascii_case("-SkipStartup"))
    {
        f.skip = true;
        f.plugin = None;
    }
    Ok(f)
}

pub struct Archive<'a> {
    pub edition: Edition,
    pub version: &'a str,
}
pub enum Origin<'a> {
    Script {
        expected: Option<ExpectedHome<'a>>,
        updating: bool,
        confirmation: Option<&'a str>,
    },
    Setup {
        expected: Option<ExpectedHome<'a>>,
    },
}
impl<'a> Request<'a> {
    pub fn parse(
        origin: Origin<'a>,
        args: &[&'a str],
        archive: Archive<'_>,
        now: &ObservedHome<'_>,
        answers: Answers,
    ) -> Result<Asked<'a>, Refusal<'a>> {
        let setup = matches!(origin, Origin::Setup { .. });
        let f = bind(args, setup)?;
        let to = archive.edition;
        if f.edition.is_some_and(|e| e != to) {
            return Err(Refusal::WrongArchive);
        }
        if f.answers {
            return Ok(Asked::AnswersOnly);
        }
        let (expected, updating, confirmation) = match origin {
            Origin::Script {
                expected,
                updating,
                confirmation,
            } => (expected, updating, confirmation),
            Origin::Setup { expected } => (
                expected,
                matches!(f.mode, Some(Handover::Update | Handover::Another)),
                None,
            ),
        };
        let operation = if f.uninstall {
            if let Some(proof) = confirmation {
                let Some((id, suffix)) = proof.split_once('|') else {
                    return Err(Refusal::RemovalChanged);
                };
                let mut numbers = id.split('-');
                let valid = (0..3).all(|_| {
                    numbers
                        .next()
                        .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                });
                let snapshot = format!(
                    "{}|{}|{}|{}|{}|{}",
                    now.created,
                    now.app_created,
                    now.edition.map(|e| e.to_string()).unwrap_or_default(),
                    now.manifest,
                    u8::from(now.saved_accounts),
                    u8::from(f.purge)
                );
                if !valid || numbers.next().is_some() || snapshot != suffix {
                    return Err(Refusal::RemovalChanged);
                }
            }
            Operation::Remove(if f.purge {
                Removal::Purge
            } else {
                Removal::Keep
            })
        } else {
            if expected.as_ref().is_some_and(|e| !e.matches(now))
                || (updating
                    && now.version.is_empty()
                    && !expected.as_ref().is_some_and(|e| {
                        e.pending.is_some() || e.manifest.is_some_and(|m| !m.is_empty())
                    }))
            {
                return Err(Refusal::Changed);
            }
            match now.edition {
                None => Operation::Install(to),
                Some(old) if old != to => {
                    if !f.allow {
                        return Err(Refusal::Change(to));
                    }
                    match to {
                        Edition::Standard => Operation::ToStandard {
                            delete_accounts: f.delete,
                        },
                        Edition::Advanced => Operation::ToAdvanced,
                    }
                }
                Some(_) if !now.version.is_empty() && now.version == archive.version => {
                    Operation::Repair(to)
                }
                Some(_) => Operation::Update(to),
            }
        };
        let desktop = match (f.uninstall, f.make, f.remove) {
            (false, true, _) => Desktop::Make,
            (false, _, true) => Desktop::Remove,
            _ => Desktop::Preserve,
        };
        Ok(Asked::Transaction(Self {
            operation,
            entry: f.mode.map_or(Entry::Script, Entry::Handed),
            desktop,
            skip_startup: !f.uninstall && f.skip,
            plugin: f.plugin.unwrap_or("codex-auto-resume"),
            display: Display {
                silent: f.silent,
                progress: answers.progress,
            },
            answers: Some(answers),
            expected: if f.uninstall { None } else { expected },
            warn_accounts: !f.uninstall
                && f.delete
                && !matches!(operation, Operation::ToStandard { .. }),
        }))
    }
    pub fn operation(&self) -> Operation {
        self.operation
    }
    pub fn entry(&self) -> Entry {
        self.entry
    }
    pub fn desktop(&self) -> Desktop {
        self.desktop
    }
    pub fn skip_startup(&self) -> bool {
        self.skip_startup
    }
    pub fn plugin(&self) -> &str {
        self.plugin
    }
    pub fn display(&self) -> Display {
        self.display
    }
    pub fn answers(&mut self) -> Option<Answers> {
        self.answers.take()
    }
    pub fn expected(&self) -> Option<&ExpectedHome<'a>> {
        self.expected.as_ref()
    }
    pub fn warn_accounts(&self) -> bool {
        self.warn_accounts
    }
}
