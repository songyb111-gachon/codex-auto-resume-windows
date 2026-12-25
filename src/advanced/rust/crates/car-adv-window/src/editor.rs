//! One draft per editor. The dialog may give way to Find or a file picker.
//! Only accepting the editor can submit a draft. A refusal restores the draft.
use crate::{find::Sheet, lists::Shared, model::*, schedule::result, work::Choices};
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
use std::{cell::RefCell, io::Read, rc::Rc};

#[derive(Clone)]
pub struct Draft {
    pub names: Choices,
    pub thread: String,
    pub id: Option<i32>,
    pub trigger: String,
    pub steer: bool,
    pub words: String,
    pub hour: i32,
    pub times: i32,
    pub depends: bool,
    pub queue: bool,
    pub images: Vec<Map>,
    pub had_images: bool,
    pub limits: Map,
    pub error: String,
    pub next: Option<Step>,
}
#[derive(Clone, Copy)]
pub enum Step {
    Find,
    File,
    Remove(usize),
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
pub fn picture(head: &[u8]) -> bool {
    head.starts_with(b"\x89PNG\r\n\x1a\n")
        || head.starts_with(&[255, 216, 255])
        || head.starts_with(b"GIF87a")
        || head.starts_with(b"GIF89a")
        || (head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"))
}
pub fn mb(bytes: f64) -> String {
    format!("{:.1}", bytes / 1048576.)
        .trim_end_matches(".0")
        .into()
}
impl Draft {
    pub fn new(c: &Catalog, prompts: &Map, mut names: Choices, edit: Option<&Map>) -> Option<Self> {
        if c.list.is_empty()
            || prompts.is_empty()
            || edit.is_some_and(|r| get(r, "state") != "waiting")
        {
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
        let images: Vec<_> = maps(r, "images")
            .filter_map(|m| Some(fields([("id", text(m, "id")?.into())])))
            .collect();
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
    fn add_file(&mut self, c: &Catalog, path: &std::path::Path) {
        let check = || -> std::io::Result<bool> {
            let mut f = std::fs::File::open(path)?;
            let mut head = [0; 12];
            let n = f.read(&mut head)?;
            Ok(picture(&head[..n]))
        };
        self.error = if self.images.len() >= self.limit("images") {
            self.image_word(c, "refused.images_full")
        } else if path
            .metadata()
            .is_ok_and(|m| m.len() > self.limit("image_bytes") as u64)
        {
            self.image_word(c, "refused.image_too_large")
        } else if let Some(path) = path.to_str()
            && check().unwrap_or(false)
        {
            self.images.push(fields([("path", path.into())]));
            String::new()
        } else {
            c.w("refused.image_refused")
        }
    }
    pub fn ready(&self) -> bool {
        !self.words.trim().is_empty() && !self.thread.is_empty()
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
                a.insert("at".into(), next_hour(now, self.hour)?.into());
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
        a.insert("depends".into(), self.depends.into());
        if self.had_images || !self.images.is_empty() {
            a.insert(
                "images".into(),
                Value::Array(self.images.iter().cloned().map(Value::Object).collect()),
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
pub struct Editor {
    pub draft: Rc<RefCell<Draft>>,
    pub ui: crate::compose::Form,
    find: Option<Sheet>,
    pending: Option<Key>,
    prompts: Map,
}
impl Editor {
    pub fn open(
        c: &Catalog,
        prompts: &Map,
        names: Choices,
        edit: Option<&Map>,
        out: &mut Vec<Effect>,
    ) -> Option<Self> {
        let draft = Draft::new(c, prompts, names, edit)?;
        let mut editor = Self {
            draft: Rc::new(RefCell::new(draft)),
            ui: Default::default(),
            find: None,
            pending: None,
            prompts: prompts.clone(),
        };
        editor.show(c, out);
        Some(editor)
    }
    fn show(&mut self, c: &Catalog, out: &mut Vec<Effect>) {
        self.ui = Default::default();
        out.push(self.ui.ask(c, &self.prompts, self.draft.clone()))
    }
    pub fn route(&mut self, k: Key, s: &Session, e: Option<&Event>) {
        if k == "compose" {
            self.ui.route(s, e, &self.draft)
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
            "compose" | "compose.pick" | "compose.find" | "advanced-conversations"
        ) || SAVE.contains(&k)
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
            Message::Answered("compose", answer) => {
                let step = self.draft.borrow_mut().next.take();
                match step {
                    Some(Step::Find) => {
                        self.pending = Some("advanced-conversations");
                        out.push(call("advanced-conversations", Map::new(), false))
                    }
                    Some(Step::File) => out.push(Effect::Ask(
                        "compose.pick",
                        Ask::Windows(Native::File {
                            title: c.w("editor.images.add").trim_end_matches('.').into(),
                            save_as: None,
                            folder: false,
                        }),
                    )),
                    Some(Step::Remove(i)) => {
                        if i < self.draft.borrow().images.len() {
                            self.draft.borrow_mut().images.remove(i);
                        }
                        self.draft.borrow_mut().error.clear();
                        self.show(c, out)
                    }
                    None if matches!(answer, ResultOf::Dialog(Outcome::Accept, _)) => {
                        if self.pending.is_some() {
                            return Finish::Open;
                        }
                        let command = if d.busy.waiting() || c.list.is_empty() {
                            None
                        } else {
                            self.draft.borrow().command(d.now, c.generation())
                        };
                        if let Some((cmd, args)) = command {
                            self.pending = Some(cmd);
                            out.push(call(cmd, args, true))
                        } else {
                            self.show(c, out)
                        }
                    }
                    _ => return Finish::Closed,
                }
            }
            Message::Answered("compose.pick", answer) => {
                if let ResultOf::Windows(Picked::File(path)) = answer {
                    self.draft.borrow_mut().add_file(c, &path)
                }
                self.show(c, out)
            }
            Message::Answered("compose.find", answer) => {
                if matches!(answer, ResultOf::Dialog(Outcome::Accept, _))
                    && let Some(pair) = self.find.take().and_then(Sheet::picked)
                {
                    if let Some(s) = shared {
                        s.borrow_mut().remember(pair.clone())
                    }
                    let mut draft = self.draft.borrow_mut();
                    draft.thread = pair.0.clone();
                    crate::lists::add_conversation(&mut draft.names, pair);
                }
                self.show(c, out)
            }
            Message::Reply(k, answer) if self.pending == Some(k) => {
                self.pending = None;
                let r = result(answer);
                if k == "advanced-conversations" {
                    let sheet = Sheet::find(c, &r);
                    out.push(sheet.ask(c, "compose.find"));
                    self.find = Some(sheet)
                } else if yes(&r, "done") {
                    if let Some(s) = shared {
                        let mut state = s.borrow_mut();
                        state.adopt("advanced-prompts", &r, d);
                        if k != "advanced-steer" && crate::joined::numeric(&r, "prompt") {
                            state.saved = Some(format!("prompt {}", int(&r, "prompt")))
                        }
                    }
                    return Finish::Saved(c.w(if k == "advanced-steer" {
                        "done.steer_sent"
                    } else {
                        "done.prompt_saved"
                    }));
                } else {
                    let msg = self.draft.borrow().refusal(c, &r);
                    self.draft.borrow_mut().error = msg;
                    self.show(c, out)
                }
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
