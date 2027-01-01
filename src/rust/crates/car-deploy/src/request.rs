//! Entry contracts. The bootstrap consumes Force before handing a change to the script.
use crate::outcome::{Failure, Outcome};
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
    Handed(Handover),
    Script,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal<'a> {
    Marketplace,
    Desktop,
    Parameter(&'a str),
    Positional(&'a str),
    Ambiguous(&'a str, &'static str),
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
}
impl<'a> Refusal<'a> {
    pub fn messages(self) -> Vec<Message<'a>> {
        use Message::*;
        match self {
            Self::Marketplace => vec![WrongMarket],
            Self::Desktop => vec![DesktopConflict],
            Self::Parameter(name) => vec![Binding(Name(name)), BindingId],
            Self::Positional(word) => vec![Extra(Name(word)), ExtraId],
            Self::Ambiguous(word, options) => {
                vec![Ambiguous(Name(word), Name(options)), AmbiguousId]
            }
            Self::Duplicate(name) => vec![Duplicate(Name(name)), DuplicateId],
            Self::Missing(name) => vec![MissingValue(Name(name)), MissingId],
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
    /// The gate sees no version without a runtime. Repair still sees the manifest.
    pub version: &'a str,
    pub manifest: &'a str,
    pub pending: Option<&'a str>,
    pub resume: Option<Previous<'a>>,
    /// Store::previous_sign_in, when there is a kept choice and no newer answer.
    pub sign_in_left: Option<bool>,
    pub created: u64,
    pub app_created: u64,
    pub saved_accounts: bool,
}

/// A validated interrupted install or removal overrides the partially replaced app tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Previous<'a> {
    First { skip_startup: bool },
    Existing { edition: Edition, version: &'a str },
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
    /// The verifier supplies the consumed marker and compares both ordinary locations.
    /// Discard both strings immediately, including on a malformed or stale answer.
    pub fn from_reply(
        reply: &str,
        written: &str,
        same_home_and_core: impl FnOnce(&str, &str) -> bool,
    ) -> Option<Self> {
        let mut lines = reply.lines();
        if lines.next()? != "answers: home, core, token" {
            return None;
        }
        let (home, core, token) = (lines.next()?, lines.next()?, lines.next()?);
        if lines.next().is_some()
            || token != written
            || home.trim().is_empty()
            || core.trim().is_empty()
        {
            return None;
        }
        let bytes: [u8; 32] = token.as_bytes().try_into().ok()?;
        (bytes.iter().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
            && same_home_and_core(home, core))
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
pub(crate) struct Flags<'a> {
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

impl Flags<'_> {
    pub(crate) fn destructive(&self) -> bool {
        self.uninstall || self.delete || self.purge
    }

    pub(crate) fn installs(&self) -> bool {
        !self.uninstall && !self.answers
    }

    /// What was answered or worked out before the cut, on as well as off.
    pub(crate) fn carry_startup(&mut self, saved: &crate::records::phase::Intent) -> bool {
        self.skip |= saved.skip_startup;
        // An answer stays one. Otherwise an earlier note would turn it off again.
        saved.answered
    }

    // Presentation switches can change on retry. A saved off answer
    // survives omission of SkipStartup by a silent caller.
    pub(crate) fn binding(&self, origin: &Origin<'_>) -> String {
        self.binding_for(origin, self.purge)
    }
    pub(crate) fn binding_for(&self, origin: &Origin<'_>, purge: bool) -> String {
        use car_machine::hash::{hex, sha256};
        let source = match origin {
            Origin::Setup { .. } => "setup",
            Origin::Script { updating: true, .. } => "update",
            Origin::Script { .. } => "script",
        };
        let plugin = self.plugin.unwrap_or("codex-auto-resume");
        let operation = (
            self.uninstall,
            purge,
            self.allow,
            self.delete,
            self.make,
            self.remove,
            self.answers,
            self.mode,
            self.edition,
        );
        hex(&sha256(
            format!("{source} {operation:?} {plugin:?}").as_bytes(),
        ))
    }
    /// Whether to skip the start at sign-in, where this run was told so and the one that was cut short was told otherwise.
    /// Nobody turns it on again with an update.
    pub(crate) fn other_startup(
        &self,
        intent: &crate::records::phase::Intent,
        answered: bool,
    ) -> Option<bool> {
        let told = self.skip || (answered && intent.source.is_none());
        (told && self.skip != intent.skip_startup).then_some(self.skip)
    }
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
                return Err(Refusal::Positional(raw));
            }
            continue;
        };
        let limit = if setup { KEYS.len() } else { 10 };
        let mut candidates = KEYS[..limit].iter().enumerate().filter(|(_, key)| {
            key.eq_ignore_ascii_case(word)
                || (!setup
                    && !word.is_empty()
                    && key.len() >= word.len()
                    && key[..word.len()].eq_ignore_ascii_case(word))
        });
        let Some((index, &key)) = candidates.next() else {
            return Err(if setup {
                Refusal::Usage
            } else {
                Refusal::Parameter(word)
            });
        };
        if setup
            && !matches!(
                key,
                "SkipStartup"
                    | "AllowEditionChange"
                    | "DeleteSavedAccounts"
                    | "Silent"
                    | "Answers"
                    | "Handover"
                    | "Edition"
            )
        {
            return Err(Refusal::Usage);
        }
        if candidates.next().is_some() {
            let options = match key {
                "SkipStartup" => "-SkipStartup -Silent",
                "Purge" => "-Purge -PluginName",
                _ => "-DeleteSavedAccounts -DesktopShortcut",
            };
            return Err(Refusal::Ambiguous(word, options));
        }
        if !setup && seen[index] {
            return Err(Refusal::Duplicate(key));
        }
        seen[index] = true;
        let mut value = || {
            iter.next()
                .filter(|s| {
                    !s.starts_with('-')
                        || (key == "PluginName" && s.eq_ignore_ascii_case("-SkipStartup"))
                })
                .ok_or(if setup {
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
    if f.market.is_some_and(|m| m != crate::plugin::MARKET) {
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
#[derive(Debug)]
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
/// Bound switches and the snapshot used by the early version gate. The
/// caller cannot obtain an installation operation until preflight succeeds.
pub struct Bound<'a, 'h> {
    flags: Flags<'a>,
    expected: Option<ExpectedHome<'a>>,
    answers: Answers,
    archive: Archive<'h>,
    now: &'h ObservedHome<'h>,
}

impl<'a> Request<'a> {
    pub fn parse<'h>(
        origin: Origin<'a>,
        args: &[&'a str],
        archive: Archive<'h>,
        now: &'h ObservedHome<'h>,
        answers: Answers,
    ) -> Result<Bound<'a, 'h>, Refusal<'a>> {
        let flags = Self::switches(&origin, args)?;
        Self::gate(origin, flags, archive, now, answers)
    }

    pub(crate) fn switches(
        origin: &Origin<'a>,
        args: &[&'a str],
    ) -> Result<Flags<'a>, Refusal<'a>> {
        bind(args, matches!(origin, Origin::Setup { .. }))
    }

    pub(crate) fn gate<'h>(
        origin: Origin<'a>,
        f: Flags<'a>,
        archive: Archive<'h>,
        now: &'h ObservedHome<'h>,
        answers: Answers,
    ) -> Result<Bound<'a, 'h>, Refusal<'a>> {
        let to = archive.edition;
        if f.edition.is_some_and(|e| e != to) {
            return Err(Refusal::WrongArchive);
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
        if f.uninstall {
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
        } else if !f.answers
            && (expected.as_ref().is_some_and(|e| !e.matches(now))
                || (updating
                    && now.version.is_empty()
                    && !expected.as_ref().is_some_and(|e| {
                        e.pending.is_some() || e.manifest.is_some_and(|m| !m.is_empty())
                    })))
        {
            return Err(Refusal::Changed);
        }
        Ok(Bound {
            flags: f,
            expected,
            answers,
            archive,
            now,
        })
    }
}

impl<'a, 'h> Bound<'a, 'h> {
    pub(crate) fn explicit_skip(&self) -> bool {
        self.flags.skip
    }
    pub(crate) fn forward_only(&self) -> bool {
        self.flags.installs()
    }

    /// Only after ownership is proven can interrupted state supersede the gate snapshot.
    pub(crate) fn verified<'b>(self, now: &'b ObservedHome<'b>) -> Bound<'a, 'b>
    where
        'h: 'b,
    {
        Bound { now, ..self }
    }

    /// For installation, consume the claim, check desktop and plugin support,
    /// verify the payload and prove ownership in the callback (PS 3066-3154).
    /// Only then can a change of edition refuse or authorize use of the payload.
    pub fn after_checks(
        self,
        check: impl FnOnce(&mut Option<Claim>) -> Result<(), Failure<'a>>,
    ) -> Result<Asked<'a>, Outcome<'a>> {
        let Self {
            flags: f,
            expected,
            mut answers,
            archive,
            now,
        } = self;
        if f.answers {
            return Ok(Asked::AnswersOnly);
        }
        let to = archive.edition;
        let operation = if f.uninstall {
            Operation::Remove(if f.purge {
                Removal::Purge
            } else {
                Removal::Keep
            })
        } else {
            check(&mut answers.claim).map_err(Outcome::Failed)?;
            let (previous, version) = match &now.resume {
                Some(Previous::First { .. }) => (None, ""),
                Some(Previous::Existing { edition, version }) => (Some(*edition), *version),
                None if now.manifest.is_empty() => (now.edition, now.version),
                None => (now.edition, now.manifest),
            };
            match previous {
                None => Operation::Install(to),
                Some(old) if old != to => {
                    if !f.allow {
                        return Err(Outcome::Refused(Refusal::Change(to)));
                    }
                    match to {
                        Edition::Standard => Operation::ToStandard {
                            delete_accounts: f.delete,
                        },
                        Edition::Advanced => Operation::ToAdvanced,
                    }
                }
                Some(_) if !version.is_empty() && version == archive.version => {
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
        Ok(Asked::Transaction(Request {
            operation,
            entry: f.mode.map_or(Entry::Script, Entry::Handed),
            desktop,
            skip_startup: !f.uninstall
                && (f.skip
                    || (matches!(operation, Operation::Install(_))
                        && !answers.sign_in_answered
                        && match now.resume {
                            Some(Previous::First { skip_startup }) => skip_startup,
                            None => now.sign_in_left == Some(false),
                            Some(Previous::Existing { .. }) => false,
                        })),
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
}

impl<'a> Request<'a> {
    pub(crate) fn resumed(
        i: &crate::records::phase::Intent,
        flags: Flags<'a>,
        progress: bool,
    ) -> Self {
        Self {
            operation: i.operation,
            entry: Entry::Script,
            desktop: i.desktop,
            skip_startup: i.skip_startup,
            plugin: flags.plugin.unwrap_or("codex-auto-resume"),
            display: Display {
                silent: flags.silent,
                progress,
            },
            answers: None,
            expected: None,
            warn_accounts: false,
        }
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
