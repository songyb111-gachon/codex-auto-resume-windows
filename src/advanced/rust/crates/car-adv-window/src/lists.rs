//! Per-window snapshot shared by both flat lists and the feature cards.
use crate::{model::*, schedule::Bar};
use car_machine::json::{Map, Value};
use car_surface::wire::{Dashboard, Part, PendingRow};
use car_window::{
    data::Data,
    display::{conversation, object, text, yes},
    page::{Key, View},
    pages::PageSpec,
    plug::{ListExt, ListKind},
};
use std::{cell::RefCell, rc::Rc};
pub type Shared = Rc<RefCell<State>>;
pub fn shared(v: &View<'_>) -> Option<Shared> {
    v.plug.page_state()?.downcast().ok()
}
#[derive(Default)]
pub struct State {
    pub c: Catalog,
    pub status: Map,
    pub prompts: Map,
    pub resets: Map,
    pub history: Vec<Map>,
    pub pending: Vec<Map>,
    pub names: Vec<(String, String)>,
    pub picked: Vec<(String, String)>,
    pub counts: Vec<Value>,
    pub opening: Option<String>,
    pub clear: bool,
    pub known: bool,
    pub saying: Option<Key>,
    pub chat_note: bool,
    pub saved: Option<String>,
    pub composing: RefCell<std::rc::Weak<RefCell<crate::editor::Draft>>>,
}
pub fn add_conversation(names: &mut Vec<(String, String)>, (id, mut name): (String, String)) {
    if names.iter().any(|p| p.0 == id) {
        return;
    }
    if names.iter().any(|(other, label)| {
        *label == name
            || other
                .get(..8)
                .is_some_and(|prefix| *label == format!("{name} ({prefix})"))
    }) && let Some(prefix) = id.get(..8)
    {
        name += &format!(" ({prefix})");
    }
    names.push((id, name))
}
impl State {
    pub fn composing(&self) -> bool {
        self.composing.borrow().upgrade().is_some()
    }
    pub fn track(&self, editor: &Option<crate::editor::Editor>) {
        if let Some(editor) = editor {
            *self.composing.borrow_mut() = Rc::downgrade(&editor.draft);
        }
    }
    pub fn name(&self, id: &str) -> String {
        self.names
            .iter()
            .chain(&self.picked)
            .find(|p| p.0 == id)
            .map_or_else(|| id.chars().take(8).collect(), |p| p.1.clone())
    }
    pub fn remember(&mut self, pair: (String, String)) {
        if !self.picked.iter().any(|p| p.0 == pair.0) {
            self.picked.push(pair.clone())
        }
        add_conversation(&mut self.names, pair);
    }
    pub fn snapshot(&mut self, s: Option<&Dashboard>) {
        self.status = s
            .and_then(|s| match &s.status {
                Part::Got(m) => object(m.as_map(), "advanced"),
                _ => None,
            })
            .cloned()
            .unwrap_or_default();
        let mut names = vec![];
        if let Some(s) = s {
            for part in [&s.pending, &s.history] {
                if let Part::Got(rows) = part {
                    for row in rows {
                        let m = row.record().to_row();
                        if let Some(id) = text(m, "thread_id")
                            && !yes(m, "demo")
                            && m.get("thread_enabled") != Some(&Value::Bool(false))
                            && !names.iter().any(|(k, _): &(String, String)| k == id)
                        {
                            names.push((id.to_string(), conversation(m)))
                        }
                    }
                }
            }
        }
        for p in &self.picked {
            if !names.iter().any(|(k, _)| k == &p.0) {
                names.push(p.clone())
            }
        }
        let mut counts = std::collections::HashMap::new();
        for (_, s) in &names {
            *counts.entry(s.clone()).or_insert(0) += 1;
        }
        for (id, s) in &mut names {
            if counts[s] > 1
                && let Some(prefix) = id.get(..8)
            {
                *s += &format!(" ({prefix})")
            }
        }
        self.names = names;
    }
    pub fn counts_changed(&mut self) -> bool {
        let keys = [
            "messages",
            "credit_rules",
            "ready",
            "prompts",
            "prompt_revision",
            "steers_waiting",
        ];
        let next = if keys
            .iter()
            .any(|k| *k != "ready" && crate::joined::numeric(&self.status, k))
        {
            keys.iter()
                .map(|k| self.status.get(*k).cloned().unwrap_or(Value::Null))
                .collect()
        } else {
            vec![]
        };
        let changed = self.counts != next;
        self.counts = next;
        changed
    }
    pub fn standing(&self, id: &str) -> bool {
        self.c.rows().any(|m| get(m, "id") == id && standing(m))
    }
    pub fn adopt(&mut self, cmd: Key, r: &Map, d: &Data) {
        let result = || {
            if yes(r, "done") {
                r.clone()
            } else {
                Map::new()
            }
        };
        match cmd {
            "advanced-list" => {
                self.c.adopt(r.clone());
                self.known |= !self.c.list.is_empty();
                if !crate::chat::armed(&self.c) {
                    self.saying = None
                }
            }
            "advanced-resets" => self.resets = result(),
            "advanced-prompts" | "advanced-prompts-clear-done" => self.prompts = result(),
            _ => return,
        }
        self.rebuild(d)
    }
    pub fn completed(&self) -> impl Iterator<Item = i32> + '_ {
        self.history
            .iter()
            .filter(|m| get(m, "row_kind") == "message_done")
            .filter_map(|m| object(m, "row_source"))
            .map(|m| int(m, "prompt_id"))
    }
}
pub struct Lists {
    pub shared: Shared,
    pending: Extension,
    history: Extension,
}
impl Default for Lists {
    fn default() -> Self {
        let shared = Shared::default();
        Self {
            pending: Extension(shared.clone(), true),
            history: Extension(shared.clone(), false),
            shared,
        }
    }
}
impl Lists {
    pub fn snapshot(&self, s: Option<&Dashboard>) {
        let mut state = self.shared.borrow_mut();
        state.snapshot(s);
        state.rebuild(&crate::figures::today())
    }
    pub fn extension(&self, list: ListKind) -> &dyn ListExt {
        match list {
            ListKind::Pending => &self.pending,
            ListKind::History => &self.history,
        }
    }
}
struct Extension(Shared, bool);
impl ListExt for Extension {
    fn parts(&self) -> Option<PageSpec> {
        Some(if self.1 {
            PageSpec {
                name: "edition.pending",
                tab: "",
                create: || Box::new(Bar::new(true)),
            }
        } else {
            PageSpec {
                name: "edition.history",
                tab: "",
                create: || Box::new(Bar::new(false)),
            }
        })
    }
    fn join(&self, rows: &mut Vec<PendingRow>) {
        let s = self.0.borrow();
        let extra = if self.1 { &s.pending } else { &s.history };
        rows.extend(
            extra
                .iter()
                .filter_map(|r| PendingRow::read(r.clone().into())),
        )
    }
    fn cells(&self, row: &PendingRow, cells: &mut Vec<String>) {
        let m = row.record().to_row();
        if let Some(Value::Array(own)) = m.get("row_cells") {
            for (dest, v) in cells.iter_mut().zip(own) {
                if let Some(s) = string(v) {
                    *dest = s.to_owned()
                }
            }
        } else {
            let s = self.0.borrow();
            s.c.decorate(&s.status, m, self.1, cells);
        }
    }
    fn open(&self, row: &PendingRow) -> bool {
        let m = row.record().to_row();
        // A waiting message its editor, a delivered one its follow-through (AdvancedFollow.cs Followable).
        let opens = if self.1 {
            get(m, "row_kind") == "message"
        } else {
            get(m, "row_kind") == "message_done"
                && object(m, "row_source").is_some_and(|m| get(m, "reason") == "delivered")
        };
        if opens {
            self.0.borrow_mut().opening = text(m, "row_key").map(str::to_owned);
            return true;
        }
        false
    }
    fn clear(&self) -> bool {
        let mut s = self.0.borrow_mut();
        if !self.1 && !s.c.list.is_empty() && s.completed().next().is_some() {
            s.clear = true;
            return true;
        }
        false
    }
}
