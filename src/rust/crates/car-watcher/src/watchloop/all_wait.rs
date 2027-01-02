use super::impossible;
use super::{Loop, Res, Store, TickEngine, World};
use car_machine::domain::public::note::{Field, StoredNote};
use car_machine::json::{Map, Value};
use car_machine::lax::Decode;
use car_machine::pyval::text;
use car_policy::classify::selfcheck::{WaitView, explanation};

struct Sample<'a> {
    cause: &'a str,
    count: i64,
    success: f64,
    proof: bool,
}

fn proven(cause: &str) -> bool {
    matches!(
        cause,
        "engine_missing"
            | "history_unreadable"
            | "conversation_unreadable"
            | "engine_incompatible"
            | "projection_table_missing"
            | "usage_probe_broken_answer"
            | "usage_probe_broken_request"
            | "held_elsewhere"
            | "locks_unread"
            | "stale_database"
    )
}

/// The saved wait as the next look reads it. A cell of another kind says what a missing one says; the saved object
/// itself is carried on as it is.
#[derive(Default)]
struct Saved<'a> {
    cause: Option<&'a str>,
    count: i64,
    since: i64,
    looks: i64,
    timed: bool,
    ready: bool,
    success: Option<f64>,
    told: &'a [Value],
}

impl<'a> Saved<'a> {
    fn of(note: &'a Map) -> Option<Self> {
        let Some(Value::Object(cell)) = note.get("all_wait") else {
            return None;
        };
        let number = |key: &str| cell.get(key).and_then(i64::decode).unwrap_or_default();
        let is = |key: &str| cell.get(key).and_then(bool::decode) == Some(true);
        Some(Self {
            cause: cell.get("cause").and_then(text),
            count: number("count"),
            since: number("since"),
            looks: number("looks"),
            timed: is("timed"),
            ready: is("ready"),
            success: cell.get("success").and_then(f64::decode),
            told: match cell.get("told") {
                Some(Value::Array(keys)) => keys,
                _ => &[],
            },
        })
    }

    fn told(&self) -> Vec<String> {
        self.told
            .iter()
            .take(LIMIT)
            .filter_map(text)
            .filter(|key| key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned)
            .collect()
    }
}

// At capacity, keep the warning visible but stop adding notices until a
// confirmed recovery. Evicting an old key would allow a repeat on rollback.
const LIMIT: usize = 48;

fn notice_key(cause: &str, version: &str) -> String {
    use car_machine::hash::{hex, sha256};
    hex(&sha256(format!("{cause}|{version}").as_bytes())[..16])
}

fn update(note: &mut Map, s: Sample<'_>, now: i64, version: &str, enabled: bool) -> Option<String> {
    let previous = Saved::of(note).unwrap_or_default();
    let last = previous.success.filter(|at| at.is_finite()).unwrap_or(0.);
    let progressed = s.success > last;
    let told = if progressed {
        Vec::new()
    } else {
        previous.told()
    };
    let mut wait = Map::new();
    let mut tell = None;
    if explanation(s.cause).is_some() {
        let since = previous.since;
        let prior = previous.cause;
        let ongoing =
            !progressed && prior.and_then(explanation).is_some() && (0..=now).contains(&since);
        let since = if ongoing { since } else { now };
        // A change in the evidence is not progress. Count only actual proofs,
        // and never substitute elapsed sleep for a missing proof.
        let proofs = if ongoing {
            previous.looks.clamp(0, impossible::TICKS)
        } else {
            0
        };
        let looks = (proofs + i64::from(s.proof)).min(impossible::TICKS);
        let timed = !s.proof || (ongoing && previous.timed);
        if timed {
            wait.insert("timed".into(), Value::Bool(true));
        }
        // After a warning, don't announce a different ordinary wait on its
        // very first observation. Keep the original clock for the next look.
        let switching = ongoing
            && prior != Some(s.cause)
            && previous.ready
            && !s.proof
            && prior.is_some_and(|cause| told.contains(&notice_key(cause, version)));
        let ready = !switching && (looks >= impossible::TICKS || (timed && now - since >= 1800));
        wait.insert("cause".into(), Value::from(s.cause));
        wait.insert("count".into(), Value::from(s.count.min(999_999)));
        wait.insert("since".into(), Value::from(since));
        wait.insert("looks".into(), Value::from(looks));
        wait.insert("ready".into(), Value::Bool(ready));
        if ready && enabled && told.len() < LIMIT {
            let key = notice_key(s.cause, version);
            if !told.contains(&key) {
                tell = Some(key);
            }
        }
    }
    if !told.is_empty() {
        wait.insert(
            "told".into(),
            Value::Array(told.into_iter().map(Value::from).collect()),
        );
    }
    if wait.is_empty() {
        note.shift_remove("all_wait");
    } else {
        wait.insert("success".into(), Value::Float(s.success.max(last)));
        note.insert("all_wait".into(), Value::Object(wait));
    }
    tell
}

pub(super) fn accepted(note: &mut Map, key: String) {
    if let Some(Value::Object(wait)) = note.get_mut("all_wait")
        && let Value::Array(keys) = wait
            .entry("told".into())
            .or_insert_with(|| Value::Array(Vec::new()))
    {
        keys.push(Value::from(key));
    }
}

#[derive(Default)]
struct Due {
    first: String,
    count: i64,
    mixed: bool,
    other_home: bool,
    any: bool,
    // Bounded by the public reason vocabulary, even for mixed backlogs.
    present: std::collections::BTreeSet<String>,
}
impl Due {
    fn add(&mut self, why: &str) {
        self.any = true;
        match why {
            "paused"
            | "thread_disabled"
            | "observe_only"
            | "held"
            | "cancel_requested"
            | "quiet_hours"
            | "not_due"
            | "waiting_reset"
            | "usage_unavailable"
            | "postponed"
            | "desktop_app_unavailable"
            | "after_sleep"
            | "workspace_changed"
            | "account_changed"
            | "context_cost" => return,
            _ => {}
        }
        if explanation(why).is_some() {
            self.present.insert(why.to_owned());
        }
        if self.count == 0 && explanation(why).is_some() {
            self.first = why.to_owned();
        }
        self.mixed |= self.first.is_empty() || self.first != why;
        self.count += 1;
    }

    fn in_home(&mut self, home: &str, reason: &str) {
        let before = self.count;
        self.add(reason);
        self.other_home |= !home.is_empty() && self.count != before;
    }

    fn handed(&mut self, home: &str, waits: &Map) {
        for reason in waits.values() {
            self.in_home(home, text(reason).unwrap_or(""));
        }
    }

    fn cause<'a>(
        &'a self,
        detection: Option<&'a str>,
        unmatched: Option<&'a str>,
        rule: Option<&'a str>,
    ) -> (&'a str, i64) {
        if let Some(problem) = detection {
            return (problem, self.count);
        }
        if !self.any {
            // With no record, only the independently verified writer and
            // growing rollout can prove a history stall.
            let silent = rule.filter(|r| *r == "stale_database");
            return (silent.or(unmatched).unwrap_or(""), 0);
        }
        if self.mixed || self.count == 0 {
            return ("", 0);
        }
        let raw = self.first.as_str();
        // Only the default home was probed. A common raw reason is still
        // valid across homes, but its local explanation does not travel.
        if self.other_home {
            return (raw, self.count);
        }
        let proved = rule.filter(|r| match *r {
            "held_elsewhere" => impossible::ELSEWHERE_REASONS.contains(&raw),
            "locks_unread" => impossible::LOCKS_UNREAD_REASONS.contains(&raw),
            "stale_database" => impossible::history_wait(raw),
            _ => false,
        });
        (proved.unwrap_or(raw), self.count)
    }
}
pub(crate) fn quiet_now(
    own: &Value,
    managed: &car_policy::settings::managed::Managed,
    now: f64,
) -> bool {
    car_policy::settings::managed::quiet_sources(own, managed)
        .iter()
        .any(|source| {
            car_policy::classify::quiet::quiet_until(
                &Value::Float(now),
                source,
                crate::notices::local_clock().as_ref(),
            )
            .map_or(true, |until| until.is_some())
        })
}

fn suppressed(enabled: bool, observing: bool, quiet: bool, power: bool) -> bool {
    !enabled || observing || quiet || power
}
pub(super) fn shown(state: &Loop) -> Value {
    state
        .self_check_written
        .as_ref()
        .and_then(StoredNote::read)
        .and_then(|note| note.field(Field::AllWait))
        .and_then(WaitView::read)
        .map_or(Value::Null, |view| view.to_value())
}

pub(crate) fn previous_check(path: &std::path::Path) -> Option<Value> {
    use std::io::Read;
    if car_platform::links::is_symlink(path) || !path.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(4097)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    let note = car_machine::json::from_slice(&bytes).ok()?;
    let format = StoredNote::read(&note)?
        .field(Field::Format)
        .and_then(text)?;
    (format == car_machine::vocab_gen::domain_public::SELF_CHECK_FORMAT).then_some(note)
}

#[derive(Default)]
pub(super) struct Look {
    pub detection: Option<&'static str>,
    pub rule: Option<&'static str>,
    pub sampled: bool,
    pub checked_labels: bool,
    pub power: bool,
}

impl Look {
    pub(super) fn apply(
        &self,
        world: &dyn World,
        store: &Store,
        state: &mut Loop,
        engine: Option<&dyn TickEngine>,
        note: &mut Map,
        time: (f64, Option<&str>),
    ) -> Res<Option<(Map, String)>> {
        use car_policy::settings;
        let (now, version) = time;
        let seen = engine.map_or(Value::Null, TickEngine::version_seen);
        let version = text(&seen).or(version).unwrap_or("");
        let settings = world.values();
        let managed = world.managed();
        let facts = store.settings_facts()?;
        let quiet = quiet_now(&world.personal_settings(), &managed, now);
        let skip = suppressed(
            facts.enabled && !managed.disable_auto_resume,
            facts.observe_only,
            quiet,
            self.power,
        );
        let mut due = Due::default();
        let success = store.visit_due_by_home(
            now,
            engine.map_or(0., TickEngine::reset_grace),
            |home, reason| due.in_home(home, reason),
        )?;
        if let Some(engine) = engine {
            due.handed("", &engine.handed_waits());
        }
        for run in state.homes.runs.iter().filter(|r| !r.retiring) {
            due.handed(&run.key, &run.engine.handed_waits());
        }
        let unmatched = world.unmatched();
        let old = Saved::of(note);
        let previous = old
            .as_ref()
            .and_then(|saved| saved.cause)
            .map(str::to_owned);
        let rule = if self.sampled {
            self.rule
        } else {
            // A record that disappeared is not evidence of a silent stall.
            previous
                .as_deref()
                .filter(|_| due.any || old.as_ref().is_some_and(|saved| saved.count == 0))
        };
        let mut present = std::mem::take(&mut due.present);
        let due_cause = due.cause(self.detection, unmatched, rule);
        let (cause, count) = if skip {
            ("", 0)
        } else if due_cause.0.is_empty() && engine.is_some() && state.labels.changed > 0 {
            // Hold the previous sample between minute looks. Fast ticks and a failed
            // read must never turn one skipped conversation into three observations.
            if !self.checked_labels {
                return Ok(None);
            }
            ("conversation_unreadable", state.labels.changed)
        } else {
            due_cause
        };
        if !self.sampled
            && matches!(cause, "locks_unread" | "stale_database" | "held_elsewhere")
            && old.is_some_and(|saved| saved.success == Some(success))
        {
            if let Some(Value::Object(cell)) = note.get_mut("all_wait") {
                cell.insert("count".into(), Value::from(count.min(999_999)));
            }
            return Ok(None);
        }
        if cause == "engine_missing" && state.build_retry.skipped {
            return Ok(None);
        }
        if !facts.enabled || managed.disable_auto_resume || facts.observe_only {
            present.clear();
        } else {
            for why in [
                Some(due_cause.0),
                Some(cause),
                self.detection,
                self.rule,
                unmatched,
            ]
            .into_iter()
            .flatten()
            {
                if explanation(why).is_some() {
                    present.insert(why.to_owned());
                }
            }
        }
        state
            .retry
            .clear
            .observe(note, &present, version, || world.awake_seconds());
        // A new proof series cannot borrow a count or a timed threshold from
        // the previous explanation. Flat, ordinary waits retain their clock.
        let proof = proven(cause);
        if proof
            && previous.as_deref() != Some(cause)
            && let Some(Value::Object(wait)) = note.get_mut("all_wait")
        {
            wait.shift_remove("cause");
        }
        let enabled = settings::notification_enabled(&settings, "all_wait").unwrap_or(false);
        if let Some(key) = update(
            note,
            Sample {
                cause,
                count,
                proof,
                success,
            },
            now as i64,
            version,
            enabled && super::selfcheck::Retry::due(state.retry.notice, now),
        ) && let Some(view) = WaitView::from_note(note)
        {
            let mut detail = view.to_row();
            detail.insert("now".into(), Value::from(now as i64));
            return Ok(Some((detail, key)));
        }
        Ok(None)
    }
}

// Only completed looks advance this timer. A restart retains every receipt
// and starts measuring absence again, never treating downtime as clear.
#[derive(Default)]
pub(super) struct Clear(std::collections::HashMap<String, f64>);
impl Clear {
    fn observe(
        &mut self,
        note: &mut Map,
        present: &std::collections::BTreeSet<String>,
        version: &str,
        clock: impl FnOnce() -> Option<f64>,
    ) {
        let Some(Value::Object(wait)) = note.get_mut("all_wait") else {
            self.0.clear();
            return;
        };
        let Some(Value::Array(told)) = wait.get_mut("told") else {
            self.0.clear();
            return;
        };
        told.truncate(LIMIT);
        self.0
            .retain(|key, _| told.iter().any(|k| text(k) == Some(key)));
        let active: Vec<_> = present
            .iter()
            .map(|reason| notice_key(reason, version))
            .collect();
        let lives = |key: &Value| text(key).is_some_and(|id| active.iter().any(|key| key == id));
        let now = if told.iter().any(|key| !lives(key)) {
            clock()
        } else {
            None
        };
        told.retain(|key| {
            let Some(id) = text(key).filter(|id| id.len() == 32) else {
                return false;
            };
            if lives(key) {
                self.0.remove(id);
                return true;
            }
            let Some(at) = now else {
                self.0.remove(id);
                return true;
            };
            let start = self.0.entry(id.to_owned()).or_insert(at);
            if at < *start {
                *start = at;
            }
            if at - *start < 600. {
                return true;
            }
            self.0.remove(id);
            false
        });
    }
}

#[cfg(test)]
#[path = "all_wait_tests.rs"]
mod tests;
