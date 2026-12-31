use super::Data;
use car_machine::json::{Map, Value};

/// The fabricated entries are local to this window and never enter a core snapshot.
pub struct Demo {
    pub(crate) pending: Option<Map>,
    pub(crate) history: Map,
    pub(crate) note: String,
    pub(crate) select: Option<u64>,
    pub(super) until: f64,
    pub(super) gone: f64,
}
impl Data {
    /// Now, or the newest end History shows if a clock was set back: what ends later is no part of a question put now.
    pub(crate) fn history_through(&self) -> f64 {
        use car_surface::wire::Part;
        let Some(Part::Got(rows)) = self.snapshot.as_ref().map(|s| &s.history) else {
            return self.now;
        };
        rows.iter()
            .map(|r| crate::display::number(r.record().to_row(), "outcome_at"))
            .fold(self.now, f64::max)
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
    /// Whether History shows its rows, the edition's among them: it was read, or it stands for the demonstration's.
    pub fn shows_history(&self) -> bool {
        use car_surface::wire::Part;
        self.snapshot.as_ref().is_some_and(|s| {
            matches!(s.history, Part::Got(_))
                || self.demo.as_ref().is_some_and(|d| d.row(false).is_some())
        })
    }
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
