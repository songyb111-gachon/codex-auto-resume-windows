//! One draft per editor, and one dialog, which stays until it is saved or closed: Find and the file prompt are asked over it,
//! and a refusal is said in it. Only accepting the editor can submit a draft.
use crate::{
    find::Sheet, lists::Shared, model::*, pictures::Image, schedule::result, work::Choices,
};
use car_machine::{
    json::{Map, Value},
    localclock::LocalClock,
};
use car_platform::{
    localclock::Crt,
    ui::{
        desktop::{Native, Picked},
        window::Event,
    },
};
use car_ui::dialog::{Outcome, Session};
use car_window::{
    data::Data,
    display::{number, object, text, yes},
    page::{Ask, Effect, Key, Message, ResultOf},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct Draft {
    pub names: Choices,
    pub thread: String,
    pub id: Option<i32>,
    request: Option<String>,
    revision: Option<Value>,
    original: (String, i32, Option<Value>),
    pub trigger: String,
    pub steer: bool,
    pub words: String,
    pub hour: i32,
    pub times: i32,
    pub depends: bool,
    pub queue: bool,
    pub images: Vec<Image>,
    pub had_images: bool,
    pub limits: Map,
    pub error: String,
    pub next: Option<Step>,
    /// The conversation, or those offered, are other ones than the dialog shows.
    pub found: bool,
    pub saving: bool,
}
#[derive(Clone, Copy)]
pub enum Step {
    Find,
    File,
    Remove(usize),
}
/// A message that waits, or one whose last save stopped before its pictures were in place.
pub fn editable(row: &Map) -> bool {
    get(row, "state") == "waiting" || get(row, "state") == "held" && get(row, "reason").is_empty()
}
fn next_hour(now: f64, hour: i32) -> Option<i64> {
    if !(0..24).contains(&hour) {
        return None;
    }
    let tm = Crt.localtime(now).ok()?;
    let at = |day| Crt.mktime(tm.year, tm.mon, day, hour.into(), 0, 0).ok();
    let today = at(tm.mday)?;
    Some(if today <= now + 60. {
        at(tm.mday + 1)?
    } else {
        today
    } as i64)
}
pub fn mb(bytes: f64) -> String {
    crate::figures::Numbers::user().megabytes(bytes)
}
impl Draft {
    pub fn new(c: &Catalog, prompts: &Map, mut names: Choices, edit: Option<&Map>) -> Option<Self> {
        if c.list.is_empty() || prompts.is_empty() || edit.is_some_and(|r| !editable(r)) {
            return None;
        }
        let empty = Map::new();
        let r = edit.unwrap_or(&empty);
        let thread = if edit.is_some() {
            let id = text(r, "thread_id")?;
            if !names.iter().any(|p| p.0 == id) {
                names.push((id.into(), id.chars().take(8).collect()))
            }
            id.into()
        } else {
            names.first().map(|p| p.0.clone()).unwrap_or_default()
        };
        let images: Vec<_> = maps(r, "images").filter_map(Image::kept).collect();
        let trigger = match get(r, "trigger") {
            "recurring" => get(r, "every"),
            "at_time" => "at_time",
            _ => "after_turn",
        };
        let due = number(r, "due_at");
        let hour = if due > 0. && trigger != "after_turn" {
            Crt.localtime(due).ok().map_or(9, |t| t.hour as i32)
        } else {
            9
        };
        Some(Self {
            names,
            thread,
            id: edit.map(|m| int(m, "prompt_id")),
            request: if edit.is_none() {
                Some(car_platform::random::token_hex(16).ok()?)
            } else {
                None
            },
            revision: edit
                .filter(|m| m.contains_key("sent_count"))
                .map(|m| Value::Object(m.clone())),
            original: (trigger.into(), hour, r.get("due_at").cloned()),
            trigger: trigger.into(),
            steer: edit.is_none()
                && c.rows()
                    .any(|m| get(m, "id") == "steer_send" && get(m, "state") == "armed"),
            words: get(r, "words").replace("\r\n", "\n").replace('\n', "\r\n"),
            hour,
            times: int(r, "occurrences").clamp(1, 30),
            depends: yes(r, "depends"),
            queue: get(r, "while_running") == "queue",
            had_images: !images.is_empty(),
            images,
            limits: object(prompts, "limits").cloned().unwrap_or_default(),
            error: String::new(),
            next: None,
            found: false,
            saving: false,
        })
    }
    pub fn limit(&self, k: &str) -> usize {
        let n = int(&self.limits, k);
        if n > 0 {
            n as usize
        } else {
            match k {
                "images" => 10,
                "image_bytes" => 20 * 1024 * 1024,
                _ => 2000,
            }
        }
    }
    pub fn image_word(&self, c: &Catalog, key: &str) -> String {
        c.fill(key, "n", self.limit("images"))
            .replace("{mb}", &c.embed(mb(self.limit("image_bytes") as f64)))
    }
    /// `files` after the pictures there are, each looked at as the core looks at it. The first refusal is said.
    pub fn add(&mut self, c: &Catalog, files: &[std::path::PathBuf]) {
        let mut refused = None;
        for file in files {
            if self.images.len() >= self.limit("images") {
                refused.get_or_insert("refused.images_full");
                break;
            }
            let problem = crate::pictures::problem(file, self.limit("image_bytes") as u64);
            match (
                problem,
                problem
                    .is_none()
                    .then(|| Image::selected(file, self.limit("image_bytes") as u64))
                    .flatten(),
            ) {
                (None, Some(image)) => self.images.push(image),
                (why, _) => _ = refused.get_or_insert(why.unwrap_or("refused.image_refused")),
            }
        }
        self.error = refused.map_or_else(String::new, |k| self.image_word(c, k));
    }
    pub fn ready(&self) -> bool {
        !self.words.trim().is_empty()
            && !self.thread.is_empty()
            && (self.trigger != "steer" || self.images.is_empty())
    }
    pub fn command(&self, now: f64, generation: Value) -> Option<(Key, Map)> {
        if !self.ready() {
            return None;
        }
        let mut a = Map::new();
        if let Some(id) = self.id {
            a.insert("prompt".into(), id.into());
        } else {
            a.insert("thread_id".into(), self.thread.clone().into());
        }
        a.insert("words".into(), self.words.replace("\r\n", "\n").into());
        if self.trigger == "steer" {
            if !self.steer || self.id.is_some() {
                return None;
            }
            a.insert("generation".into(), generation);
            return Some(("advanced-steer", a));
        }
        match self.trigger.as_str() {
            "after_turn" => {
                a.insert("trigger".into(), "after_turn".into());
                a.insert("while_running".into(), "queue".into());
            }
            t @ ("day" | "week" | "at_time") => {
                let series = t != "at_time";
                a.insert(
                    "trigger".into(),
                    if series { "recurring" } else { "at_time" }.into(),
                );
                let at =
                    if self.original.0 == t && self.original.1 == self.hour && self.id.is_some() {
                        self.original.2.clone()?
                    } else {
                        next_hour(now, self.hour)?.into()
                    };
                a.insert("at".into(), at);
                if series {
                    a.insert("every".into(), t.into());
                    a.insert("occurrences".into(), self.times.into());
                }
                a.insert(
                    "while_running".into(),
                    if self.queue { "queue" } else { "wait" }.into(),
                );
            }
            _ => return None,
        }
        if let Some(id) = &self.request {
            a.insert("request_id".into(), id.clone().into());
        }
        if let Some(old) = &self.revision {
            a.insert("revision".into(), old.clone());
        }
        a.insert("depends".into(), self.depends.into());
        if self.had_images || !self.images.is_empty() {
            a.insert(
                "images".into(),
                Value::Array(
                    self.images
                        .iter()
                        .map(|i| Value::Object(i.said.clone()))
                        .collect(),
                ),
            );
        }
        a.insert("generation".into(), generation);
        Some((
            if self.id.is_some() {
                "advanced-prompt-edit"
            } else {
                "advanced-prompt-add"
            },
            a,
        ))
    }
    fn refusal(&self, c: &Catalog, r: &Map) -> String {
        let k = match (self.trigger.as_str(), get(r, "refusal")) {
            ("steer", "no_turn_running") => "refused.no_turn_running",
            ("steer", "being_sent") => "refused.steer_waiting",
            ("steer", "queue_full") => "refused.steer_full",
            (_, "invalid_request") if self.id.is_some() => "refused.prompt_moved",
            (_, "images_full") => "refused.images_full",
            (_, "image_too_large") => "refused.image_too_large",
            _ => return c.schedule_error(r),
        };
        self.image_word(c, k)
    }
}
pub const SAVE: [Key; 3] = [
    "advanced-prompt-edit",
    "advanced-prompt-add",
    "advanced-steer",
];
/// Find's read, by a name of its own: the page may be reading the same for a picker of its own.
pub const FIND: Key = "compose.conversations";
pub struct Editor {
    pub draft: Rc<RefCell<Draft>>,
    pub ui: crate::compose::Form,
    find: Option<Sheet>,
    finding: bool,
    saving: Option<Key>,
    /// Save was pressed: the page is called to do it.
    pub asked: bool,
    /// What the dialog is to be told of the answer it asked to give.
    settled: Option<bool>,
    saved: Option<String>,
    closed: bool,
    initial_words: String,
    closing: bool,
    discard: bool,
}
impl Editor {
    pub fn open(
        c: &Catalog,
        prompts: &Map,
        names: Choices,
        edit: Option<&Map>,
        out: &mut Vec<Effect>,
    ) -> Option<Self> {
        let draft = Rc::new(RefCell::new(Draft::new(c, prompts, names, edit)?));
        let mut ui = crate::compose::Form::default();
        if !cfg!(test) {
            ui.shelf.borrow().sweep();
        }
        out.push(ui.ask(c, prompts, draft.clone()));
        let initial_words = draft.borrow().words.clone();
        Some(Self {
            initial_words,
            closing: false,
            discard: false,
            draft,
            ui,
            find: None,
            finding: false,
            saving: None,
            asked: false,
            settled: None,
            saved: None,
            closed: false,
        })
    }
    fn dirty(&self) -> bool {
        self.draft.borrow().words != self.initial_words
    }
    pub fn route(&mut self, k: Key, s: &Session, e: Option<&Event>) {
        if k == "compose" {
            if self.discard {
                s.discard();
                return;
            }
            self.ui.route(s, e, &self.draft);
            if s.guard_close(self.dirty()) {
                self.closing = true;
                s.call();
            }
            if let Some(taken) = self.settled.take() {
                s.reviewed(taken)
            }
            self.asked |= s.requested();
            if self.asked || self.draft.borrow().next.is_some() {
                s.call()
            }
        }
        if k == "compose.find"
            && let Some(find) = &mut self.find
        {
            find.route(s, e)
        }
    }
    pub fn handles(k: Key) -> bool {
        matches!(
            k,
            "compose" | "compose.pick" | "compose.find" | "compose.discard"
        ) || k == FIND
            || SAVE.contains(&k)
    }
    /// What was pressed in the dialog, which is open still.
    fn called(&mut self, c: &Catalog, d: &Data, out: &mut Vec<Effect>) {
        let step = self.draft.borrow_mut().next.take();
        match step {
            Some(Step::Find) if !self.finding => {
                self.finding = true;
                let mut read = call("advanced-conversations", Map::new(), false);
                if let Effect::Call(tag, ..) = &mut read {
                    *tag = FIND
                }
                out.push(read)
            }
            Some(Step::File) => out.push(Effect::Over(
                "compose.pick",
                Ask::Windows(Native::Files {
                    title: c.w("editor.images.add").trim_end_matches('.').into(),
                    kind: c.w("editor.images"),
                    patterns: crate::pictures::PATTERNS.into(),
                }),
            )),
            Some(Step::Remove(i)) => {
                let mut draft = self.draft.borrow_mut();
                if i < draft.images.len() {
                    draft.images.remove(i);
                }
                draft.error.clear();
            }
            _ => {}
        }
        if std::mem::take(&mut self.asked) {
            self.save(c, d, out)
        }
    }
    /// Save, or Steer now. What cannot be asked for now leaves the dialog as it is.
    pub fn save(&mut self, c: &Catalog, d: &Data, out: &mut Vec<Effect>) {
        if self.saving.is_some() {
            return;
        }
        let command = if d.busy.waiting() || c.list.is_empty() {
            None
        } else {
            self.draft.borrow().command(d.now, c.generation())
        };
        let Some((cmd, args)) = command else {
            self.settled = Some(false);
            return;
        };
        let mut draft = self.draft.borrow_mut();
        draft.error.clear();
        draft.saving = true;
        self.saving = Some(cmd);
        out.push(call(cmd, args, true))
    }
    pub fn receive(
        &mut self,
        m: Message,
        c: &Catalog,
        shared: Option<&Shared>,
        d: &Data,
        out: &mut Vec<Effect>,
    ) -> Finish {
        match m {
            Message::Answered("compose", ResultOf::Called) if std::mem::take(&mut self.closing) => {
                out.push(car_window::prompts::over(car_window::prompts::careful(
                    &c.locale,
                    "compose.discard",
                    d.word(&c.locale, "confirm.close_message"),
                    &d.word(&c.locale, "action.close"),
                )));
            }
            Message::Answered("compose.discard", answer) => {
                self.discard = matches!(answer, ResultOf::Dialog(Outcome::Accept, _));
            }
            Message::Answered("compose", ResultOf::Called) => self.called(c, d, out),
            Message::Answered("compose", _) => {
                self.closed = true;
                if let Some(note) = self.saved.take() {
                    return Finish::Saved(note);
                }
                // Closed over a Save under way: its answer is still to come.
                if self.saving.is_none() {
                    return Finish::Closed;
                }
            }
            Message::Answered("compose.pick", ResultOf::Windows(Picked::Files(files))) => {
                self.draft.borrow_mut().add(c, &files)
            }
            Message::Answered("compose.find", answer) => {
                let found = self.find.take();
                if matches!(answer, ResultOf::Dialog(Outcome::Accept, _))
                    && let Some(pair) = found.and_then(Sheet::picked)
                {
                    if let Some(s) = shared {
                        s.borrow_mut().remember(pair.clone())
                    }
                    let mut draft = self.draft.borrow_mut();
                    draft.thread = pair.0.clone();
                    crate::lists::add_conversation(&mut draft.names, pair);
                    draft.found = true;
                }
            }
            Message::Reply(FIND, answer) => {
                self.finding = false;
                if !self.closed {
                    let sheet = Sheet::find(c, &result(answer));
                    out.push(car_window::prompts::over(sheet.ask(c, "compose.find")));
                    self.find = Some(sheet)
                }
            }
            Message::Reply(k, answer) if self.saving == Some(k) => {
                self.saving = None;
                self.draft.borrow_mut().saving = false;
                let r = result(answer);
                let done = yes(&r, "done");
                if done {
                    if let Some(s) = shared {
                        let mut state = s.borrow_mut();
                        state.adopt("advanced-prompts", &r, d);
                        if k != "advanced-steer" && crate::joined::numeric(&r, "prompt") {
                            state.saved = Some(format!("prompt {}", int(&r, "prompt")))
                        }
                    }
                    let note = c.w(if k == "advanced-steer" {
                        "done.steer_sent"
                    } else {
                        "done.prompt_saved"
                    });
                    if self.closed {
                        return Finish::Saved(note);
                    }
                    self.saved = Some(note);
                } else {
                    if self.closed {
                        return Finish::Closed;
                    }
                    let msg = self.draft.borrow().refusal(c, &r);
                    self.draft.borrow_mut().error = msg;
                }
                self.settled = Some(done)
            }
            _ => {}
        }
        Finish::Open
    }
}
pub enum Finish {
    Open,
    Closed,
    Saved(String),
}

#[test]
fn dashboard_regression_discard_is_explicit_and_preserves_the_draft() {
    let mut c = Catalog {
        words: crate::tests::english(),
        locale: "en".into(),
        ..Default::default()
    };
    c.adopt(crate::tests::map(
        r#"{"done":true,"generation":3,"capabilities":[{"id":"prompt_queue","state":"armed"}]}"#,
    ));
    let prompts = crate::tests::map(r#"{"generation":3}"#);
    let d = Data::default();
    let mut out = vec![];
    let mut editor = Editor::open(&c, &prompts, vec![], None, &mut out).unwrap();
    assert!(!editor.dirty());
    editor.draft.borrow_mut().words = "draft".into();
    assert!(editor.dirty());
    for answer in [Outcome::Cancel, Outcome::Accept] {
        editor.closing = true;
        editor.receive(
            Message::Answered("compose", ResultOf::Called),
            &c,
            None,
            &d,
            &mut out,
        );
        let Effect::Over("compose.discard", ask) = out.pop().unwrap() else {
            panic!()
        };
        let dialog = crate::work_tests::build_dialog(Effect::Ask("compose.discard", ask));
        assert!(dialog.cancel.is_some());
        assert_eq!(dialog.focus, dialog.cancel);
        assert_eq!(dialog.default, dialog.cancel);
        editor.receive(
            Message::Answered("compose.discard", ResultOf::Dialog(answer, None)),
            &c,
            None,
            &d,
            &mut out,
        );
        assert_eq!(editor.discard, answer == Outcome::Accept);
        assert_eq!(editor.draft.borrow().words, "draft");
    }
}
