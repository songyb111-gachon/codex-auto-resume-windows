//! DashboardCompat. A button refresh is the only explicit network read here.
use crate::{
    bridge::{Answer, Call, Mode},
    data::{Data, Read},
    display::{Words, number, object, text, yes},
    page::{Effect, View, Work},
};
use car_machine::json::{Map, Value};
use car_surface::wire::Reply;
use car_ui::tree::NodeId;
mod card;
mod gates;
mod model;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct Compatibility {
    card: Option<card::Card>,
    report: Option<Map>,
    live: Option<Live>,
    note: String,
    refreshing: bool,
    changed: bool,
    painted: bool,
    waiting: bool,
    last_age: Option<u64>,
}
struct Live {
    view: Map,
    over: Option<(String, f64)>,
}
fn reading(view: Option<&Map>) -> Option<(String, f64)> {
    view.map(|v| {
        (
            text(v, "status").unwrap_or("invalid").to_owned(),
            number(v, "checked_at"),
        )
    })
}
impl Live {
    fn stands(&self, report: Option<&Map>, now: f64) -> bool {
        let at = number(&self.view, "checked_at");
        if now - at >= 4500. {
            return false;
        }
        match reading(report) {
            None => true,
            Some((state, when)) if state == "ok" => when < at,
            other => other == self.over,
        }
    }
}
pub(crate) fn install_free() -> bool {
    let gate = car_platform::sync::KeptMutex::new(car_platform::names::INSTALL_LOCK);
    if gate.take().is_err() {
        return false;
    }
    gate.give();
    true
}
impl Compatibility {
    pub fn build(&mut self, v: &mut View<'_>, root: NodeId) {
        self.card = Some(card::Card::build(v, root));
        self.painted = false;
    }
    fn accept(&mut self, m: Map) {
        self.live = Some(Live {
            over: reading(self.report.as_ref()),
            view: m,
        });
        self.changed = true;
    }
    pub fn update(&mut self, v: &mut View<'_>, view: Option<&Map>, enabled: bool) {
        let d = v.data;
        if self.report.as_ref() != view {
            self.report = view.cloned();
            self.changed = true;
        }
        if self
            .live
            .as_ref()
            .is_some_and(|live| !live.stands(self.report.as_ref(), d.now))
        {
            self.live = None;
            self.changed = true;
        }
        let answer = self.live.as_ref().map(|l| &l.view).or(self.report.as_ref());
        let waiting = d.compat_wait && answer.is_none();
        let card = self.card.as_ref().unwrap();
        card.state(
            v,
            self.refreshing || waiting,
            &self.note,
            enabled && !self.refreshing,
        );
        let age = Some(d.now as u64 / 5);
        if self.changed || !self.painted || self.waiting != waiting || self.last_age != age {
            let model = model::Report::read(
                &Words {
                    locale: v.locale,
                    data: d,
                },
                answer,
                waiting,
            );
            card.write(v, &model, self.painted);
            self.painted = true;
            self.changed = false;
            self.waiting = waiting;
            self.last_age = age;
        }
    }
    pub fn refresh(
        &mut self,
        w: &Words<'_>,
        free: impl FnOnce() -> bool,
        out: &mut Vec<Effect>,
    ) -> bool {
        if self.refreshing || w.data.busy.waiting() {
            return false;
        }
        if !free() {
            self.note = w.s("diag.compat_busy");
            return true;
        }
        self.refreshing = true;
        self.note = w.s("diag.compat_refreshing");
        out.push(Effect::Call(
            "compat-refresh",
            Call {
                mode: Mode::Once,
                ..Call::read("compat-refresh")
            },
            Work::Action,
        ));
        false
    }
    pub fn finish(
        &mut self,
        w: &Words<'_>,
        answer: Answer,
        reads: &mut Supplements,
        out: &mut Vec<Effect>,
    ) {
        if !std::mem::take(&mut self.refreshing) {
            return;
        }
        let result = match &answer {
            Ok(Reply::Ok(m)) => object(m, "result"),
            _ => None,
        };
        let view = result.and_then(|m| object(m, "compatibility"));
        let sequence = result
            .and_then(|m| m.get("sequence"))
            .filter(|n| !matches!(n, Value::Null))
            .or_else(|| view.and_then(|v| object(v, "data"))?.get("cache_sequence"));
        let seq = match sequence {
            Some(Value::Int(n)) => n.as_i64().map(|n| (n as i32).to_string()),
            Some(Value::Float(n)) => Some((*n as i32).to_string()),
            _ => None,
        };
        let outcome = result
            .and_then(|m| text(m, "answer"))
            .filter(|s| matches!(*s, "refreshed" | "refused" | "unavailable" | "incomplete"))
            .unwrap_or("failed");
        self.note = model::said(
            w,
            outcome,
            seq.as_deref().unwrap_or("?"),
            result.and_then(|m| text(m, "reason")),
        );
        match view {
            Some(m) if yes(m, "live") => self.accept(m.clone()),
            Some(m) => reads.set(w.data, Read::Compatibility, Some(m.clone())),
            None => reads.reread(w.data, out),
        }
    }
    pub fn after_check(&mut self, w: &Words<'_>, line: &str, live: Option<&Map>) {
        let (key, value) = line.split_once(' ').unwrap_or((line, "?"));
        self.note = model::said(w, key, value, Some(value));
        if let Some(v) = live.filter(|v| yes(v, "live")) {
            self.accept(v.clone())
        }
    }
}

// The shared F5 effect also fetches a dashboard. The C# refresh instead
// asks just the supplements, even if its owner is no longer on screen.
const READS: [Read; 4] = [Read::Plugin, Read::Access, Read::Host, Read::Compatibility];
#[derive(Default)]
pub(crate) struct Supplements {
    overrides: std::collections::HashMap<Read, (Option<Map>, Option<Map>)>,
    pending: bool,
    loading: bool,
}
impl Supplements {
    pub fn reread(&mut self, d: &Data, out: &mut Vec<Effect>) {
        if self.pending || d.loading(Read::Compatibility) {
            return;
        }
        self.pending = true;
        for r in READS {
            out.push(Effect::Call(
                r.command(),
                Call::read(r.command()),
                Work::Read,
            ))
        }
    }
    fn set(&mut self, d: &Data, r: Read, value: Option<Map>) {
        self.overrides
            .insert(r, (d.results.get(&r).cloned(), value));
    }
    pub fn reply(&mut self, d: &Data, k: &str, answer: Answer) {
        if let Some(r) = READS.into_iter().find(|r| r.command() == k) {
            if r == Read::Compatibility {
                self.pending = false
            }
            let value = match answer {
                Ok(Reply::Ok(mut m)) => m
                    .shift_remove(if r == Read::Compatibility {
                        "compatibility"
                    } else {
                        "result"
                    })
                    .and_then(|v| v.into_object().ok()),
                _ => None,
            };
            self.set(d, r, value)
        }
    }
    pub fn follow(&mut self, d: &Data) {
        let loading = d.loading(Read::Compatibility);
        if self.loading && !loading {
            self.overrides.clear()
        }
        self.loading = loading;
        self.overrides
            .retain(|r, (base, _)| base.as_ref() == d.results.get(r));
    }
    pub fn get<'a>(&'a self, d: &'a Data, r: Read) -> Option<&'a Map> {
        match self.overrides.get(&r) {
            Some((_, v)) => v.as_ref(),
            None => d.results.get(&r),
        }
    }
}
