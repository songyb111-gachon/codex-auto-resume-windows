//! What a compatibility report is made of: the local checks, the engine, the data in force, and each capability's
//! standing. `to_map` and `to_value` are the one place the fields' names are written.

use car_machine::json::{Int, Map, Str, Value};
use car_machine::lax::{Decode, Lax};
use car_machine::pyval;
use car_machine::vocab_gen::compat_model as words;

use super::standing::{self, BETA_CHECKS, CAPABILITIES, SEND_GATE};

pub(super) fn text(found: Option<&str>) -> Value {
    found.map_or(Value::Null, Value::from)
}

fn whole(found: Option<i64>) -> Value {
    found.map_or(Value::Null, Value::from)
}

/// The word of `members` a value is.
pub(super) fn word_of(value: &Value, members: &[&'static str]) -> Option<&'static str> {
    members.iter().copied().find(|word| pyval::is(value, word))
}

/// What a local check came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    Unavailable,
    NotApplicable,
    /// A read was asked for and its answer said neither.
    Unknown,
    /// A value no check gives. It proves nothing and is refused in a report.
    Odd,
}

impl Verdict {
    const KNOWN: [Verdict; 5] = [
        Verdict::Pass,
        Verdict::Fail,
        Verdict::Unavailable,
        Verdict::NotApplicable,
        Verdict::Unknown,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Verdict::Pass => standing::PASS,
            Verdict::Fail => standing::FAIL,
            Verdict::Unavailable | Verdict::Odd => standing::UNAVAILABLE,
            Verdict::NotApplicable => standing::NOT_APPLICABLE,
            Verdict::Unknown => standing::UNKNOWN,
        }
    }

    pub fn of(value: &Value) -> Verdict {
        Verdict::KNOWN
            .into_iter()
            .find(|each| pyval::is(value, each.word()))
            .unwrap_or(Verdict::Odd)
    }

    pub(super) fn of_word(word: &str) -> Verdict {
        Verdict::KNOWN
            .into_iter()
            .find(|each| each.word() == word)
            .unwrap_or(Verdict::Odd)
    }

    /// Whether every check may come to it: only a read may stay unknown.
    pub(super) fn is_result(self) -> bool {
        !matches!(self, Verdict::Unknown | Verdict::Odd)
    }
}

/// The local checks that were made, each under its name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checks(Vec<(&'static str, Verdict)>);

impl Checks {
    pub fn get(&self, name: &str) -> Option<Verdict> {
        self.0
            .iter()
            .find(|(each, _)| *each == name)
            .map(|(_, verdict)| *verdict)
    }

    pub fn is(&self, name: &str, verdict: Verdict) -> bool {
        self.get(name) == Some(verdict)
    }

    pub fn put(&mut self, name: &'static str, verdict: Verdict) {
        match self.0.iter_mut().find(|(each, _)| *each == name) {
            Some(slot) => slot.1 = verdict,
            None => self.0.push((name, verdict)),
        }
    }

    /// `more` over these.
    pub(super) fn join(&mut self, more: &Checks) {
        for (name, verdict) in &more.0 {
            self.put(name, *verdict);
        }
    }

    /// The checks this version knows, out of a report's. Another name says nothing here.
    pub fn of_map(map: &Map) -> Checks {
        let known = words::CHECKS.iter().chain(&BETA_CHECKS);
        Checks(
            known
                .filter_map(|name| Some((*name, Verdict::of(map.get(*name)?))))
                .collect(),
        )
    }

    pub fn to_map(&self) -> Map {
        self.0
            .iter()
            .map(|(name, verdict)| (Str::lit(name), Value::lit(verdict.word())))
            .collect()
    }
}

/// An engine file's size and time.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature([Int; 2]);

impl Decode for Signature {
    fn decode(value: &Value) -> Option<Signature> {
        let Value::Array(parts) = value else {
            return None;
        };
        let [Value::Int(size), Value::Int(written)] = parts.as_slice() else {
            return None;
        };
        let fine = |part: &Int| !part.to_string().starts_with('-');
        (fine(size) && fine(written)).then(|| Signature([size.clone(), written.clone()]))
    }

    fn encode(&self) -> Value {
        Value::Array(self.0.iter().cloned().map(Value::Int).collect())
    }
}

/// The engine a report is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engine {
    pub found: bool,
    pub version: Option<String>,
    /// A list of another form comes from a record of discovery. No report holds one.
    pub signature: Option<Lax<Signature>>,
    pub path_digest: Option<String>,
    pub candidates: Option<i64>,
}

impl Engine {
    /// Bound to one file: its path and its stamp are known.
    pub(super) fn bound(&self) -> bool {
        self.found
            && self.signature.is_some()
            && self
                .path_digest
                .as_deref()
                .is_some_and(|digest| !digest.is_empty())
    }

    pub(super) fn version_value(&self) -> Value {
        text(self.version.as_deref())
    }

    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert(Str::lit("found"), Value::Bool(self.found));
        out.insert(Str::lit("version"), self.version_value());
        out.insert(
            Str::lit("signature"),
            self.signature.as_ref().map_or(Value::Null, Lax::to_value),
        );
        out.insert(Str::lit("path_digest"), text(self.path_digest.as_deref()));
        out.insert(Str::lit("candidates"), whole(self.candidates));
        Value::Object(out)
    }
}

/// The registry data in force when a report was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub bundled: &'static str,
    pub bundled_sequence: Option<i64>,
    pub cache: &'static str,
    pub cache_sequence: Option<i64>,
    pub cache_origin: Option<&'static str>,
    pub fetched_at: Option<f64>,
    pub source: &'static str,
    pub expired: bool,
}

impl Data {
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert(Str::lit("bundled"), Value::lit(self.bundled));
        out.insert(Str::lit("bundled_sequence"), whole(self.bundled_sequence));
        out.insert(Str::lit("cache"), Value::lit(self.cache));
        out.insert(Str::lit("cache_sequence"), whole(self.cache_sequence));
        out.insert(Str::lit("cache_origin"), text(self.cache_origin));
        out.insert(
            Str::lit("fetched_at"),
            self.fetched_at.map_or(Value::Null, Value::Float),
        );
        out.insert(Str::lit("source"), Value::lit(self.source));
        out.insert(Str::lit("expired"), Value::Bool(self.expired));
        Value::Object(out)
    }
}

/// One capability's state, and what decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub name: &'static str,
    pub state: &'static str,
    pub reason: &'static str,
    /// The local checks, or the document that decided.
    pub source: Option<String>,
    pub tier: &'static str,
    /// Why a document refuses it.
    pub registry_reason: Option<String>,
}

impl Standing {
    /// Not established, for `reason`.
    pub(super) fn unknown(
        name: &'static str,
        tier: &'static str,
        reason: &'static str,
    ) -> Standing {
        Standing {
            name,
            state: standing::UNKNOWN,
            reason,
            source: Some("local".to_owned()),
            tier,
            registry_reason: None,
        }
    }

    fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert(Str::lit("state"), Value::lit(self.state));
        out.insert(Str::lit("reason"), Value::lit(self.reason));
        out.insert(Str::lit("source"), text(self.source.as_deref()));
        out.insert(Str::lit("tier"), Value::lit(self.tier));
        if let Some(why) = &self.registry_reason {
            out.insert(Str::lit("registry_reason"), Value::from(why.as_str()));
        }
        Value::Object(out)
    }
}

/// Every capability's standing, in the order of [`CAPABILITIES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capabilities(pub(super) Vec<Standing>);

impl Capabilities {
    pub(super) fn unknown(reason: &'static str) -> Capabilities {
        Capabilities(
            CAPABILITIES
                .iter()
                .map(|(name, _, tier)| Standing::unknown(name, tier, reason))
                .collect(),
        )
    }

    pub fn iter(&self) -> impl Iterator<Item = &Standing> {
        self.0.iter()
    }

    /// The send gate's word.
    pub fn overall(&self) -> &'static str {
        let gate = SEND_GATE.iter().map(|name| {
            self.iter()
                .find(|each| each.name == *name)
                .map_or(standing::UNKNOWN, |each| each.state)
        });
        standing::worst(gate)
    }

    pub fn to_map(&self) -> Map {
        self.iter()
            .map(|each| (Str::lit(each.name), each.to_value()))
            .collect()
    }
}
