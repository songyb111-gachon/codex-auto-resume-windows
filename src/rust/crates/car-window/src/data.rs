//! Page reads in submission order. The UI drains requests and posts replies
//! back with the original Read, including the role of each status request.
use crate::{
    bridge::{Answer, Call},
    reopen::{PAGES, SECTIONS},
};
use car_machine::{
    json::{Map, Str, Value},
    lax::Lax,
};
use car_surface::wire::{Dashboard, Part, PendingRow, Reply, StatusSnapshot, Strings};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod gaps;
#[cfg(test)]
pub(crate) mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Read {
    Page(u64),
    Recovered(u64),
    Strings,
    Describe,
    Settings,
    Observe,
    Dashboard,
    Statistics,
    Plugin,
    Access,
    Host,
    Compatibility,
    Status,
    StatusAt(u64),
    Failure,
    Seen,
    Power,
    Homes,
    Preview(u64),
}
impl Read {
    pub fn command(self) -> &'static str {
        match self {
            Self::Page(_) => unreachable!("page supplies its call"),
            Self::Strings => "strings",
            Self::Describe => "describe",
            Self::Settings | Self::Observe => "settings",
            Self::Dashboard => "dashboard",
            Self::Statistics | Self::Recovered(_) => "statistics",
            Self::Plugin => "plugin-copy",
            Self::Access => "state-access",
            Self::Host => "host-app",
            Self::Compatibility => "compatibility",
            Self::Status | Self::StatusAt(_) | Self::Failure => "status",
            Self::Seen => "failure-seen",
            Self::Power => "power-action",
            Self::Homes => "home-suggestion",
            Self::Preview(_) => "preview-continuation",
        }
    }
}

#[derive(Default)]
pub struct Busy {
    actions: u32,
    cards: u32,
    pub managed: bool,
    pub starting: bool,
    pub power_can_switch: bool,
}
impl Busy {
    pub fn change(&mut self, card: bool, on: bool) {
        let n = if card {
            &mut self.cards
        } else {
            &mut self.actions
        };
        *n = if on {
            n.saturating_add(1)
        } else {
            n.saturating_sub(1)
        };
    }
    pub fn waiting(&self) -> bool {
        self.actions != 0
    }
    pub fn reading_card(&self) -> bool {
        self.cards != 0
    }
    pub fn update(&self) -> bool {
        !self.waiting() && !self.managed
    }
    pub fn start(&self) -> bool {
        !self.waiting() && !self.starting
    }
    pub fn power(&self) -> bool {
        !self.waiting() && self.power_can_switch
    }
}

#[derive(Default, Debug, PartialEq)]
pub struct Counts {
    pub waiting: usize,
    pub running: usize,
    pub next: Option<f64>,
}
impl Counts {
    pub(crate) fn is_waiting(code: Option<&str>) -> bool {
        matches!(
            code,
            Some(
                "waiting_reset"
                    | "waiting_usage"
                    | "waiting_thread"
                    | "scheduled"
                    | "failed_retryable"
            )
        )
    }
    pub fn read(rows: &[PendingRow]) -> Self {
        let mut counts = Self::default();
        for row in rows {
            if Self::is_waiting(row.code().and_then(Str::as_str)) {
                counts.waiting += 1;
                use car_machine::lax::Number;
                let at = match row.eligible_at() {
                    Lax::Typed(Some(Number::Float(n))) => n,
                    Lax::Typed(Some(Number::Int(n))) => n.as_i64().unwrap_or_default() as f64,
                    _ => 0.,
                };
                if at > 0. && counts.next.is_none_or(|n| n > at) {
                    counts.next = Some(at)
                }
            } else if row.code().and_then(Str::as_str) == Some("turn_running") {
                counts.running += 1
            }
        }
        counts
    }
}

/// The fabricated entries are local to this window and never enter a core snapshot.
pub struct Demo {
    pub(crate) pending: Option<Map>,
    pub(crate) history: Map,
    pub(crate) note: String,
    pub(crate) select: Option<u64>,
    until: f64,
    gone: f64,
}
impl Demo {
    pub(crate) fn new(result: &Map, d: &Data, locale: &str) -> Option<Self> {
        use crate::display::{number, object, yes};
        let mut pending = object(result, "pending")?.clone();
        let mut history = object(result, "history")?.clone();
        let seconds = number(result, "seconds").max(1.);
        let until = d.now + seconds;
        for (row, at) in [(&mut pending, "eligible_at"), (&mut history, "outcome_at")] {
            row.insert("name".into(), d.word(locale, "demo.conversation").into());
            row.insert("demo".into(), Value::Bool(true));
            row.insert(at.into(), Value::Float(until));
        }
        let mut note = d.word(locale, "demo.started");
        if !yes(result, "asked") {
            note.push(' ');
            note.push_str(&d.word(locale, "demo.no_card"));
        }
        Some(Self {
            pending: Some(pending),
            history,
            note,
            select: None,
            until,
            gone: d.now + 2. * seconds,
        })
    }
    pub(crate) fn row(&self, pending: bool) -> Option<&Map> {
        if pending {
            self.pending.as_ref()
        } else {
            self.pending.is_none().then_some(&self.history)
        }
    }
}
#[derive(Default)]
pub struct Data {
    pub(crate) demo: Option<Demo>,
    /// The live shell's mailbox only. Offline pictures and tests have none.
    pub(crate) completed: Option<car_platform::ui::r#loop::Sender<crate::page::Key>>,
    pub now: f64,
    pub still_shift: Option<f64>,
    pub start_hold: bool,
    pub start_detail: Option<&'static str>,
    pub(crate) next_detail: Option<&'static str>,
    pub stuck: Option<String>,
    pub(crate) queued_row: Option<String>,
    pub row_request: Option<String>,
    pub(crate) row_generation: u64,
    pub extra_pages: Vec<crate::page::Key>,
    pub page: String,
    pub section: String,
    pub busy: Busy,
    pub words: Option<Strings>,
    pub schema: Option<Vec<Value>>,
    pub settings: Option<Map>,
    pub(crate) saved_messages: HashMap<String, Option<String>>,
    pub observed: Option<Map>,
    pub settings_failed: bool,
    pub settings_generation: u64,
    pub(crate) settings_error: Option<String>,
    pub(crate) separate_status: bool,
    pub snapshot: Option<Dashboard>,
    pub(crate) recent: Option<Vec<PendingRow>>,
    retained_facts: Option<StatusSnapshot>,
    pub status: Option<StatusSnapshot>,
    pub enabled: Option<bool>,
    pub results: HashMap<Read, Map>,
    pub live_compatibility: Option<(u64, Map)>,
    pub active: bool,
    pub unseen: (bool, bool),
    pub snapshot_wait: bool,
    pub snapshot_revision: u64,
    pub stats_wait: bool,
    pub compat_wait: bool,
    pub diagnostic_generation: u64,
    pub(crate) power_generation: u64,
    pub(crate) homes_generation: u64,
    ticks: u64,
    stamp: u64,
    observing: u64,
    statuses: usize,
    latest_status: Option<Read>,
    status_serial: u64,
    editors: bool,
    visited: HashSet<String>,
    stats_days: Option<u32>,
    last_seen: Option<u64>,
    last_good: u64,
    refreshing_again: bool,
    stats_again: bool,
    preview: Option<(u64, String)>,
    preview_token: u64,
    loading: HashSet<Read>,
    out: Vec<(Read, Call)>,
}

impl Data {
    /// Use only the adopted catalog. A late answer in another language waits for reopen.
    pub fn lookup(&self, locale: &str, key: &str) -> Option<String> {
        self.words
            .as_ref()
            .filter(|w| w.language.as_str() == Some(locale))
            .and_then(|w| crate::display::text(&w.strings, key))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| car_words::l10n::text(key, locale, &[]))
    }
    pub fn word(&self, locale: &str, key: &str) -> String {
        self.lookup(locale, key).unwrap_or_default()
    }
    pub(crate) fn demo_tick(&mut self) -> bool {
        let Some(demo) = &mut self.demo else {
            return false;
        };
        if demo.pending.is_some() && self.now >= demo.until {
            demo.pending = None;
            self.snapshot_revision += 1;
            let follow = self.page == "pending" && self.snapshot.is_some();
            demo.select = follow.then_some(self.snapshot_revision);
            return follow;
        } else if demo.pending.is_none() && self.now >= demo.gone {
            self.demo = None;
            self.snapshot_revision += 1;
        }
        false
    }
    /// RenderClock re-applies the already recorded snapshot at each new time.
    pub fn frame_time(&mut self, now: f64) {
        if self.now == now {
            return;
        }
        self.now = now;
        if let Some(Dashboard {
            status: Part::Got(s),
            ..
        }) = &self.snapshot
        {
            self.separate_status = false;
            self.status = StatusSnapshot::read(Value::Object(s.as_map().clone()));
        }
        self.snapshot_revision += 1;
    }
    pub fn new() -> Self {
        let mut data = Self {
            page: "overview".into(),
            section: "general".into(),
            stats_days: Some(7),
            snapshot_wait: true,
            ..Self::default()
        };
        data.ask(Read::Strings);
        data
    }
    pub fn drain(&mut self) -> Vec<(Read, Call)> {
        std::mem::take(&mut self.out)
    }
    pub fn loading(&self, read: Read) -> bool {
        self.loading.contains(&read)
    }
    pub(crate) fn submit(&mut self, r: Read, c: Call) {
        self.out.push((r, c))
    }
    pub(crate) fn ask(&mut self, mut r: Read) {
        if r == Read::Status {
            if self.statuses > 0 && (self.start_hold || self.latest_status != Some(r)) {
                self.status_serial += 1;
                r = Read::StatusAt(self.status_serial);
            }
            self.latest_status = Some(r);
            self.statuses += 1;
        }
        if !self.loading.insert(r)
            && !matches!(r, Read::Status | Read::Plugin | Read::Access | Read::Host)
        {
            return;
        }
        if matches!(r, Read::Describe | Read::Settings) {
            self.busy.change(false, true)
        }
        if matches!(r, Read::Power | Read::Homes) {
            self.busy.change(true, true)
        }
        let mut call = Call::read(r.command());
        if r == Read::Statistics {
            call.argument = self
                .stats_days
                .map_or_else(|| "{}".into(), |days| format!("{{\"days\":{days}}}"));
        }
        self.out.push((r, call));
    }
    pub fn load(&mut self, page: &str, section: &str, stamp: u64, now: u64) {
        self.stamp = stamp;
        self.ask(Read::Describe);
        if SECTIONS.contains(&section) {
            self.section = section.into()
        }
        self.show(page, now)
    }
    pub fn show(&mut self, page: &str, now: u64) {
        self.page = if PAGES.contains(&page) || self.extra_pages.contains(&page) {
            page
        } else {
            "overview"
        }
        .into();
        if self.visited.insert(self.page.clone()) {
            self.stats_wait |= self.page == "statistics";
            self.compat_wait |= self.page == "diagnostics";
        }
        self.supplement();
        self.cards();
        if self.page == "settings" {
            self.retry_initial();
        }
        if self.page != "settings"
            && (self.snapshot.is_none() || now.saturating_sub(self.last_good) >= 2000)
        {
            self.ask(Read::Dashboard)
        }
    }
    pub fn select_section(&mut self, section: &str) {
        self.section = if SECTIONS.contains(&section) {
            section
        } else {
            "general"
        }
        .into();
        self.cards()
    }
    fn cards(&mut self) {
        if self.editors && self.page == "settings" {
            match self.section.as_str() {
                "general" => self.ask(Read::Power),
                "advanced" => self.ask(Read::Homes),
                _ => {}
            }
        }
    }
    /// First visible asynchronous editor build (SettingsPage.BuildOnScreen).
    pub fn building_on_screen(&mut self) {
        self.ask(Read::Status)
    }
    pub fn editors_ready(&mut self) {
        self.editors = true;
        self.cards();
        self.ask(Read::Status);
    }
    pub fn schedule_preview(&mut self, now: u64, payload: String) {
        self.preview = Some((now + 350, payload))
    }
    pub(crate) fn wait(
        &self,
        tick: std::time::Duration,
        elapsed: std::time::Duration,
    ) -> std::time::Duration {
        let deadline = self.preview.as_ref().map_or(tick, |(ms, _)| {
            tick.min(std::time::Duration::from_millis(*ms))
        });
        deadline.saturating_sub(elapsed)
    }
    pub fn preview_due(&mut self, now: u64) {
        if self.preview.as_ref().is_some_and(|(at, _)| now >= *at) {
            let (_, argument) = self.preview.take().unwrap();
            self.preview_token += 1;
            let r = Read::Preview(self.preview_token);
            self.loading.insert(r);
            self.out.push((
                r,
                Call {
                    argument,
                    ..Call::read(r.command())
                },
            ));
        }
    }
    fn supplement(&mut self) {
        match self.page.as_str() {
            "statistics" => self.ask(Read::Statistics),
            "diagnostics" => self.diagnostics(),
            _ => {}
        }
    }
    pub(crate) fn diagnostics(&mut self) {
        if self.loading(Read::Compatibility) {
            return;
        }
        for r in [Read::Plugin, Read::Access, Read::Host, Read::Compatibility] {
            self.ask(r)
        }
    }
    pub fn period(&mut self, days: Option<u32>) {
        if self.stats_days != days {
            self.stats_wait = true;
            self.results.remove(&Read::Statistics);
        }
        self.stats_days = days;
        if self.loading(Read::Statistics) {
            self.stats_again = true
        } else {
            self.ask(Read::Statistics)
        }
    }
    pub fn after_change(&mut self) {
        if self.loading(Read::Dashboard) {
            self.refreshing_again = true
        } else {
            self.ask(Read::Dashboard)
        }
    }
    fn retry_initial(&mut self) {
        if self.settings_failed && self.settings.is_none() && !self.busy.waiting() {
            use Read::{Describe, Settings};
            self.ask(if self.schema.is_some() {
                Settings
            } else {
                Describe
            });
        }
    }
    pub fn f5(&mut self) {
        if self.page == "settings" && self.settings_failed && self.schema.is_some() {
            self.ask(Read::Settings);
        } else {
            self.retry_initial();
        }
        self.refresh()
    }
    fn refresh(&mut self) {
        self.ask(Read::Dashboard);
        self.supplement()
    }
    /// One call per actual one-second tick, even after sleep.
    pub fn tick(&mut self, now: u64, stamp: u64, reopening: bool) {
        self.ticks += 1;
        self.acknowledge(now);
        if self.ticks.is_multiple_of(5) {
            if self.page == "settings" {
                self.ask(Read::Failure)
            } else {
                self.refresh()
            }
        }
        if self.ticks.is_multiple_of(2)
            && !reopening
            && !self.busy.waiting()
            && self.settings.is_some()
            && !self.loading(Read::Observe)
            && self.stamp != stamp
        {
            self.observing = stamp;
            self.ask(Read::Observe)
        }
    }
    fn acknowledge(&mut self, now: u64) {
        if self.active
            && self.unseen != (false, false)
            && !self.loading(Read::Seen)
            && self
                .last_seen
                .is_none_or(|at| now.saturating_sub(at) >= 10_000)
        {
            self.last_seen = Some(now);
            self.ask(Read::Seen)
        }
    }
    fn flags(&mut self, status: &StatusSnapshot) {
        self.unseen = (
            matches!(status.failure_unseen(), Lax::Typed(true)),
            matches!(status.unconfirmed_unseen(), Lax::Typed(true)),
        )
    }
    /// ApplySnapshot writes the Now and usage facts only for a dashboard status.
    /// Standalone status answers can change the header but never replace these facts.
    pub fn dashboard_status(&self) -> Option<&StatusSnapshot> {
        match &self.snapshot.as_ref()?.status {
            Part::Got(status) => Some(status),
            Part::Failed(_) => self.retained_facts.as_ref(),
        }
    }
    fn apply(&mut self, reply: Option<Map>, now: u64) {
        self.snapshot_revision += 1;
        self.snapshot_wait = false;
        self.start_detail = None;
        if !self.settings_failed || self.settings.is_some() {
            self.settings_error = None;
        }
        let mut reply = reply;
        self.recent = match reply.as_mut().and_then(|m| m.shift_remove("recent")) {
            Some(Value::Array(rows)) => rows.into_iter().map(PendingRow::read).collect(),
            _ => None,
        };
        let next = reply.and_then(|m| Dashboard::read(Value::Object(m)));
        if matches!(next.as_ref().map(|d| &d.status), Some(Part::Failed(_))) {
            if let Some(Part::Got(status)) = self.snapshot.take().map(|d| d.status) {
                self.retained_facts = Some(status);
            }
        } else {
            self.retained_facts = None;
        }
        self.snapshot = next;
        let Some(dash) = &self.snapshot else {
            self.enabled = None;
            self.status = None;
            self.unseen = (false, false);
            self.results.remove(&Read::Statistics);
            return;
        };
        self.last_good = now;
        if let Part::Got(status) = &dash.status {
            if matches!(status.as_map().get("settings"), Some(Value::Object(_))) {
                self.saved_messages.clear();
            }
            self.enabled = Some(matches!(status.enabled(), Lax::Typed(true)));
            self.busy.managed = matches!(status.managed(),Some(Value::Array(keys)) if keys.contains(&Value::from("DisableUpdateCheck")));
            let status = StatusSnapshot::read(Value::Object(status.as_map().clone())).unwrap();
            self.flags(&status);
            self.separate_status = false;
            self.status = Some(status);
            self.acknowledge(now)
        }
    }
    pub fn counts(&self) -> Option<Counts> {
        match &self.snapshot.as_ref()?.pending {
            Part::Got(rows) => Some(Counts::read(rows)),
            Part::Failed(_) => None,
        }
    }
    pub fn unreadable(&self) -> &'static str {
        if let Some(Dashboard {
            status: Part::Got(s),
            ..
        }) = &self.snapshot
            && matches!(s.upgrade_pending(), Lax::Typed(true))
        {
            "diag.upgrade_pending"
        } else {
            "pending.unavailable"
        }
    }
    pub fn complete(&mut self, r: Read, answer: Answer, now: u64) {
        self.loading.remove(&r);
        if matches!(r, Read::Status | Read::StatusAt(_)) {
            self.statuses = self.statuses.saturating_sub(1);
            if self.busy.starting || self.latest_status.is_some_and(|last| last != r) {
                return;
            }
        }
        let detail = match &answer {
            Ok(Reply::Refused(r)) => r.error.as_str().unwrap_or_default().to_owned(),
            _ => String::new(),
        };
        let mut map = match answer {
            Ok(Reply::Ok(m)) => Some(m),
            _ => None,
        };
        let mut take = |key: &str| map.as_mut()?.shift_remove(key);
        match r {
            Read::Strings => self.words = map.and_then(|m| Strings::read(Value::Object(m))),
            Read::Describe => {
                self.busy.change(false, false);
                self.schema = take("schema").and_then(|v| v.into_array().ok());
                self.settings_failed = self.schema.is_none();
                self.settings_error = self.settings_failed.then_some(detail);
                if !self.settings_failed {
                    self.ask(Read::Settings)
                }
            }
            Read::Settings => {
                self.settings_generation = self.settings_generation.wrapping_add(1);
                self.busy.change(false, false);
                let settings = take("settings").and_then(|v| v.into_object().ok());
                self.settings_failed = self.schema.is_none() || settings.is_none();
                self.settings_error = self.settings_failed.then_some(detail);
                if !self.settings_failed {
                    self.settings = settings
                }
            }
            Read::Observe => {
                if let Some(Value::Object(settings)) = take("settings") {
                    self.stamp = self.observing;
                    self.observed = Some(settings)
                }
            }
            Read::Dashboard => {
                if std::mem::take(&mut self.refreshing_again) {
                    self.ask(r)
                } else {
                    self.apply(map, now);
                    if self.page == "pending"
                        && self.snapshot.is_some()
                        && self.queued_row.is_some()
                    {
                        self.row_generation += 1;
                        self.row_request = self.queued_row.take();
                    }
                }
            }
            Read::Status | Read::StatusAt(_) | Read::Failure => {
                let status = take("status").and_then(StatusSnapshot::read);
                if let Some(s) = &status {
                    if r == Read::Failure || self.snapshot.is_none() {
                        self.flags(s)
                    }
                    if self.snapshot.is_none() {
                        self.acknowledge(now)
                    }
                }
                if r != Read::Failure {
                    self.snapshot_revision += 1;
                    self.separate_status = true;
                    self.start_hold = false;
                    self.start_detail = self.next_detail.take();
                    self.settings_error = None;
                    self.status = status
                }
            }
            Read::Seen => {
                if self.page == "settings" || self.snapshot.is_none() {
                    self.ask(Read::Failure)
                } else {
                    self.after_change()
                }
            }
            Read::Statistics if std::mem::take(&mut self.stats_again) => self.ask(r),
            Read::Preview(token) if token != self.preview_token => {}
            _ => {
                if matches!(r, Read::Power | Read::Homes) {
                    self.busy.change(true, false)
                }
                let key = if r == Read::Compatibility {
                    "compatibility"
                } else {
                    "result"
                };
                if r == Read::Compatibility {
                    self.diagnostic_generation = self.diagnostic_generation.wrapping_add(1);
                    self.compat_wait = false
                }
                if r == Read::Statistics {
                    self.stats_wait = false
                }
                let target = if matches!(r, Read::Preview(_)) {
                    Read::Preview(0)
                } else {
                    r
                };
                if let Some(Value::Object(result)) = take(key) {
                    if r == Read::Power {
                        self.power_generation = self.power_generation.wrapping_add(1);
                    }
                    if r == Read::Homes {
                        self.homes_generation = self.homes_generation.wrapping_add(1);
                    }
                    self.results.insert(target, result);
                } else if !matches!(r, Read::Power | Read::Homes) {
                    self.results.remove(&target);
                    if r == Read::Compatibility
                        && self
                            .live_compatibility
                            .as_ref()
                            .is_some_and(|(at, _)| now.saturating_sub(*at) >= 4_500_000)
                    {
                        self.live_compatibility = None
                    }
                }
            }
        }
    }
}
