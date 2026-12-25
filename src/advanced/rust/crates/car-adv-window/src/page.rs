//! One serialized read chain. A later selection coalesces into one more pass.
use crate::{
    arm::{Arm, Confirmation},
    model::*,
};
use car_machine::json::{Map, Value};
use car_platform::ui::window::Event;
use car_surface::wire::Reply;
use car_ui::dialog::Outcome;
use car_window::{
    bridge::Answer,
    data::Data,
    display::yes,
    page::{Effect, Key, Message, Page, ResultOf, View},
    prompts,
};
use std::collections::VecDeque;

pub fn create() -> Box<dyn Page> {
    let mut f = Box::<Features>::default();
    f.remote.private_copy = Some(car_platform::ui::clipboard::put_private);
    f
}
#[derive(Default)]
pub(crate) struct Features {
    pub c: Catalog,
    pub draft: crate::work::Draft,
    pub examples: crate::examples::Examples,
    pub editor: Option<crate::editor::Editor>,
    pub shared: Option<crate::lists::Shared>,
    pub feed: std::rc::Rc<std::cell::Cell<bool>>,
    pub hold: std::rc::Rc<std::cell::Cell<bool>>,
    pub report: crate::report::Report,
    pub courier: crate::courier::Courier,
    pub remote: crate::remote::Remote,
    pub analytics: crate::analytics::Analytics,
    pub accounts: crate::accounts::Accounts,
    pub custom: Option<crate::usage::Custom>,
    pub question: Option<(Key, Map)>,
    pub rule_kind: usize,
    pub fields: crate::options::Fields,
    pub note: String,
    pub held: bool,
    pub reveal: bool,
    pub scroll_top: bool,
    pub last_y: f32,
    revision: u64,
    reading: Option<Key>,
    owner: String,
    again: bool,
    queue: VecDeque<(Key, Map)>,
    retry: Option<Arm>,
    need: Option<String>,
    confirm: Option<Confirmation>,
    action: Option<(Key, Map)>,
    reconnecting: bool,
}
impl Features {
    fn read(&mut self, cmd: Key, args: Map, out: &mut Vec<Effect>) {
        self.reading = Some(cmd);
        out.push(call(cmd, args, false));
    }
    pub fn card_read(&mut self, cmd: Key, args: Map, out: &mut Vec<Effect>) {
        if self.reading.is_none() {
            self.owner = self.c.open.clone();
            self.read(cmd, args, out)
        } else if self.owner == self.c.open {
            self.queue.push_back((cmd, args))
        } else {
            self.again = true
        }
    }
    fn poll_accounts(&mut self, now: f64, out: &mut Vec<Effect>) {
        if now < self.accounts.next || self.reading.is_some() {
            return;
        }
        self.accounts.next = now + 2.;
        if let Some(m) = self.c.saved() {
            if crate::accounts::poll(m) {
                self.card_read("advanced-accounts", Map::new(), out)
            } else if car_window::display::number(m, "read_next_at") > now - 2. {
                out.push(Effect::Rebuild)
            }
        }
        if self
            .c
            .cards
            .get("advanced-account")
            .is_some_and(crate::account::poll)
        {
            self.card_read("advanced-account", Map::new(), out)
        }
    }
    pub fn refresh(&mut self, out: &mut Vec<Effect>) {
        if self.reading.is_some() {
            self.again = true;
            return;
        }
        self.again = false;
        if self.c.words.is_empty() {
            self.read("advanced-words", self.c.locale_args(None), out)
        } else {
            self.read("advanced-list", Map::new(), out)
        }
    }
    pub fn open(&mut self, id: String, out: &mut Vec<Effect>) {
        if id == self.c.open {
            return;
        }
        self.fields.edits.retain(|key, _| {
            key.starts_with("wrap_custom_")
                || *key == "message.words"
                || key.starts_with("fleet.")
                || matches!(*key, "report.login" | "report.word")
        });
        self.c.select(id);
        self.scroll_top = true;
        self.retry = None;
        self.refresh(out);
        out.push(Effect::Rebuild);
    }
    fn next(&mut self, d: &Data, out: &mut Vec<Effect>) {
        if let Some((cmd, args)) = self.queue.pop_front() {
            self.read(cmd, args, out);
        } else if self.again {
            self.refresh(out)
        } else if let Some(arm) = self.retry.take() {
            self.arm(arm, d, out)
        }
    }
    pub fn counts(&mut self, out: &mut Vec<Effect>) {
        if self
            .shared
            .as_ref()
            .is_some_and(|s| s.borrow_mut().counts_changed())
        {
            self.card_read("advanced-resets", Map::new(), out);
            self.card_read("advanced-prompts", Map::new(), out);
        }
    }
    fn more(&mut self) {
        let c = &self.c;
        let Some(m) = c.row() else { return };
        for (k, cmd) in [
            ("rules_editor", "advanced-rules"),
            ("samples", "advanced-samples"),
        ] {
            if yes(m, k) {
                self.queue.push_back((cmd, Map::new()));
            }
        }
        if get(m, "kind") != "action" {
            self.queue.push_back(("advanced-watch-log", c.capability()));
        }
        c.tail(m, &mut self.queue);
    }
    pub fn tell(&self, body: String, out: &mut Vec<Effect>) {
        if !self.reconnecting {
            out.push(prompts::say(&self.c.locale, "advanced.notice", body, None))
        }
    }
    pub fn arm(&mut self, arm: Arm, d: &Data, out: &mut Vec<Effect>) {
        if self.reading.is_some() {
            self.retry = Some(arm);
            return;
        }
        if self.c.open == arm.id
            && self.c.statement().is_some()
            && self.c.admits(arm.state)
            && let Some(id) = arm
                .needs(&self.c)
                .into_iter()
                .find(|id| !self.c.statements.contains_key(id))
        {
            self.retry = Some(arm);
            self.read("advanced-statement", self.c.locale_args(Some(&id)), out);
            self.need = Some(id);
            return;
        }
        match arm.question(&self.c, d) {
            Ok(q) => {
                out.push(q.ask(&self.c));
                self.confirm = Some(q);
            }
            Err(s) => self.tell(s, out),
        }
    }
    pub fn act(&mut self, key: Key, args: Map, out: &mut Vec<Effect>) {
        if self.action.is_some() {
            return;
        }
        // Book coalesces pending calls by tag. A status read must never
        // take a copy reply or cause the copy request to be discarded.
        let retained = crate::courier::retained(key, &args);
        let mut request = call(key, args, true);
        let mut tag = key;
        if key == "advanced-api"
            && let Effect::Call(k, _, _) = &mut request
        {
            tag = crate::remote::COPY;
            *k = tag;
        }
        self.action = Some((tag, retained));
        out.push(request);
    }
    fn changed(&mut self, cmd: Key, args: Map, result: &Map, out: &mut Vec<Effect>) {
        if matches!(
            cmd,
            crate::remote::COPY | "advanced-api-token-new" | "advanced-remote-pair-start"
        ) {
            return self.remote_reply(cmd, &args, result, out);
        }
        if cmd == "advanced-analytics-csv" {
            return self.csv_done(result);
        }
        if cmd.starts_with("advanced-courier") {
            return self.courier_reply(cmd, &args, result, out);
        }
        if cmd.starts_with("advanced-account") {
            return self.account_reply(cmd, &args, result, out);
        }
        let c = &mut self.c;
        let done = yes(result, "done");
        let name = c.name(get(&args, "capability"));
        if cmd == "advanced-arm"
            && let Some(q) = self.confirm.take()
        {
            if done {
                let key = match (yes(&args, "keep_on"), q.arm.state, q.needs.is_empty()) {
                    (true, _, true) => "keep_on",
                    (true, _, false) => "keep_on_with",
                    (_, "shadow", _) => "watch",
                    (_, _, true) => "on",
                    _ => "on_with",
                };
                self.note = c
                    .fill(&format!("done.{key}"), "name", name)
                    .replace("{names}", &c.names(&q.needs));
            } else if matches!(
                get(result, "refusal"),
                "stale_generation"
                    | "stale_revision"
                    | "stale_confirmation"
                    | "requirement_refused"
            ) {
                for id in q.needs {
                    c.statements.remove(&id);
                }
                if q.arm.round < 2 {
                    self.retry = Some(Arm {
                        round: q.arm.round + 1,
                        ..q.arm
                    });
                }
            }
        } else if done {
            self.note = match cmd {
                "advanced-disarm-all" => c.w("done.all_off"),
                "advanced-disarm" => {
                    let also = c.names(&ids(result, "also_off"));
                    c.fill(
                        if also.is_empty() {
                            "done.off"
                        } else {
                            "done.also_off"
                        },
                        "name",
                        name,
                    )
                    .replace("{names}", &also)
                }
                "advanced-option" if get(result, "warning") == "stop_before_words" => {
                    c.w("warn.stop_before_words")
                }
                "advanced-option" => c.fill("done.option", "name", name),
                "advanced-ceiling" => c.fill("done.hourly", "n", int(&args, "global_hourly")),
                "advanced-rule-add" => {
                    self.fields.edits.retain(|key, _| {
                        key.starts_with("wrap_custom_")
                            || *key == "message.words"
                            || key.starts_with("fleet.")
                            || matches!(*key, "report.login" | "report.word")
                    });
                    self.rule_kind = 0;
                    c.w("done.rule_added")
                }
                "advanced-rule-remove" => c.w("done.rule_removed"),
                "advanced-keep-on" => c.fill(
                    if yes(&args, "keep_on") {
                        "done.keep_on"
                    } else {
                        "done.keep_on_off"
                    },
                    "name",
                    name,
                ),
                "advanced-headless-stop" => c.w("done.run_stop"),
                "advanced-send-now" => c.w("done.send_now"),
                "advanced-wording" => {
                    self.fields.edits.remove(get(&args, "key"));
                    c.fill("done.wording", "name", name)
                }
                "advanced-fleet-save" => {
                    self.fields.edits.remove("fleet.folder");
                    self.fields.edits.remove("fleet.alias");
                    c.w("fleet.saved")
                }
                _ => String::new(),
            };
        }
        self.refresh(out);
        if !done && self.retry.is_none() {
            let message = match (cmd, get(result, "refusal")) {
                ("advanced-option", "stale_generation") => self.c.w("refused.choice"),
                ("advanced-option", "option_invalid") => self.c.w("refused.option"),
                ("advanced-option", "option_order") => self.c.w("refused.option_order"),
                ("advanced-ceiling", "stale_generation") => self.c.w("refused.hourly"),
                (
                    "advanced-rule-add" | "advanced-rule-remove",
                    "unknown_rule" | "stale_generation",
                ) => self.c.w("refused.choice"),
                ("advanced-rule-add", "rules_full") => self.c.w("rules.full"),
                (
                    "advanced-rule-add",
                    k @ ("rule_shape" | "rule_known" | "rule_decision" | "rule_range"
                    | "rule_overlap"),
                ) => self.c.w(&format!("refused.{k}")),
                (_, "not_on") => self.c.w("refused.not_on"),
                ("advanced-wording", "wording_invalid") => {
                    let why = self
                        .c
                        .w(&format!("refused.wording.{}", get(result, "problem")));
                    if why.is_empty() {
                        self.c.w("refused.other")
                    } else {
                        why
                    }
                }
                ("advanced-fleet-save", _) => {
                    let problem = get(result, "problem");
                    let s = self.c.fleet_stand(problem);
                    if problem == "alias" {
                        self.c.w("fleet.refused_alias")
                    } else if !s.is_empty() {
                        s
                    } else {
                        self.c.card_error(result)
                    }
                }
                _ => self.c.refusal(result),
            };
            self.tell(message, out)
        }
    }
    fn reply(&mut self, cmd: Key, a: Answer, d: &Data, out: &mut Vec<Effect>) {
        if cmd == "schedule.listing" {
            if let Some(s) = &self.shared {
                s.borrow_mut()
                    .adopt("advanced-prompts", &crate::schedule::result(a), d)
            }
            return;
        }
        if cmd == "power-disarm" {
            if matches!(a, Ok(Reply::Ok(_))) {
                self.note = self.c.w("done.reset_cancelled");
            } else {
                prompts::report(&self.c.locale, &a, out);
            }
            self.card_read("advanced-power-tasks", Map::new(), out);
            return;
        }
        if cmd == "advanced-feed-refresh" {
            return;
        }
        let reconnected =
            matches!(&a,Ok(Reply::Refused(r)) if r.error_code.as_str()==Some("reconnecting"));
        if reconnected {
            self.note = d.word(&self.c.locale, "note.reconnecting");
            if !self.reconnecting || self.action.as_ref().is_some_and(|a| a.0 == cmd) {
                out.push(prompts::say(
                    &self.c.locale,
                    "advanced.notice",
                    self.note.clone(),
                    None,
                ));
            }
        }
        self.reconnecting = reconnected;
        let mut r = match a {
            Ok(Reply::Ok(mut m)) => match m.shift_remove("result") {
                Some(Value::Object(r)) => r,
                _ => Map::new(),
            },
            _ => Map::new(),
        };
        if cmd == "advanced-report-job" {
            return self.report_end(r, out);
        }
        if self.action.as_ref().is_some_and(|a| a.0 == cmd) {
            let (_, args) = self.action.take().unwrap();
            if cmd.starts_with("advanced-report-") {
                self.report_started(cmd, &r, d.now)
            } else if !self.special_done(cmd, &r, out) {
                self.changed(cmd, args, &r, out);
            }
            out.push(Effect::Rebuild);
            return;
        }
        if cmd == "advanced-api" {
            // Never retain a private field, even in a malformed status answer.
            r.shift_remove("copy_url");
            r.shift_remove("copy_token");
        }
        if self.reading != Some(cmd) {
            return;
        }
        self.reading = None;
        if let Some(s) = &self.shared {
            s.borrow_mut().adopt(cmd, &r, d)
        }
        if cmd == "advanced-conversations" {
            if self.owner == self.c.open {
                let sheet = crate::find::Sheet::find(&self.c, &r);
                out.push(sheet.ask(&self.c, "reset.find"));
                self.draft.find = Some(sheet);
            }
            self.next(d, out);
            return;
        }
        if cmd == "advanced-power-tasks" && car_window::display::object(&r, "armed").is_some() {
            self.draft.ticks.clear()
        }
        let done = yes(&r, "done");
        let mut rebuild = true;
        match cmd {
            "advanced-words" => {
                if done
                    && let Some(Value::Object(words)) = r.shift_remove("words")
                    && !words.is_empty()
                {
                    self.c.words = words;
                    self.refresh(out);
                }
            }
            "advanced-list" => {
                rebuild = self.c.list != r;
                self.c.adopt(r);
                self.on_listing(out);
                if self
                    .c
                    .rows()
                    .any(|m| get(m, "id") == "status_feed" && get(m, "state") == "armed")
                    && !self.feed.replace(true)
                {
                    out.push(call("advanced-feed-refresh", Map::new(), false))
                }
                if self.c.row().is_some() {
                    self.owner = self.c.open.clone();
                    self.read(
                        "advanced-statement",
                        self.c.locale_args(Some(&self.owner)),
                        out,
                    )
                } else {
                    self.next(d, out)
                }
            }
            "advanced-statement" => {
                if let Some(id) = self.need.take() {
                    self.c.read_statement(&id, r);
                    if !self.c.statements.contains_key(&id) {
                        self.retry = None;
                        self.tell(self.c.w("refused.unread"), out);
                    }
                } else {
                    rebuild = self.c.statements.get(&self.owner) != Some(&r);
                    self.c.read_statement(&self.owner, r);
                    if self.owner == self.c.open {
                        self.more();
                    }
                }
                self.next(d, out)
            }
            _ => {
                rebuild = false;
                if self.owner == self.c.open {
                    if done {
                        rebuild = self.c.cards.get(cmd) != Some(&r);
                        if cmd == "advanced-remote-pair-state" && !yes(&r, "pairing") {
                            self.remote.code = None
                        }
                        if cmd == "advanced-courier"
                            && !car_window::display::object(&r, "telegram")
                                .is_some_and(|t| yes(t, "pairing"))
                        {
                            self.courier.code = None;
                        }
                        self.c.cards.insert(cmd, r);
                    } else {
                        rebuild = self.c.cards.remove(cmd).is_some();
                    }
                }
                self.next(d, out)
            }
        }
        if rebuild {
            out.push(Effect::Rebuild)
        }
    }
}
impl Page for Features {
    fn render(
        &mut self,
        f: car_ui::render_job::window::Frame<'_>,
        v: &mut View<'_>,
        a: &car_ui::render_job::Answers,
        notes: &mut Vec<String>,
    ) {
        if let Err(e) = self.frame(f, v, a) {
            notes.push(e)
        }
    }
    fn build(&mut self, v: &mut View<'_>) {
        self.shared = crate::lists::shared(v);
        self.c.locale = v.locale.into();
        self.c.preference = preference(v.data);
        if let Some(feed) = v.plug.shared_flag("feed") {
            self.feed = feed;
        }
        if let Some(hold) = v.plug.shared_flag("report") {
            self.hold = hold;
        }
        if let Some(id) = v.plug.take_target("advanced") {
            self.c.requested = Some(id)
        }
        if self.c.words.is_empty() {
            self.c.words = v.plug.catalog().unwrap_or_default();
        }
        if self
            .shared
            .as_ref()
            .is_some_and(|s| std::mem::take(&mut s.borrow_mut().chat_note))
        {
            self.note = self.c.w("done.chat")
        }
        self.reveal = true;
        self.fields.reset();
        v.plug.adopt_catalog(v.locale, &self.c.words);
        self.build_frame(v);
    }
    fn update(&mut self, v: &mut View<'_>) {
        self.sync_fields(v);
        self.update_frame(v);
        self.reset_update(v)
    }
    fn input(
        &mut self,
        e: &Event,
        key: Option<Key>,
        v: &mut View<'_>,
        out: &mut Vec<Effect>,
    ) -> bool {
        self.field_input(e, key, v, out) || self.list_input(e, key, v, out)
    }
    fn dialog(
        &mut self,
        key: Key,
        s: &car_ui::dialog::Session,
        e: Option<&Event>,
        _: &Data,
        _: &mut Vec<Effect>,
    ) {
        if let Some(editor) = &mut self.editor {
            editor.route(key, s, e)
        }
        if key == "examples"
            && let Some(e) = e
        {
            self.examples.route(s, e)
        }
        if key == "reset.find"
            && let Some(f) = &mut self.draft.find
        {
            f.route(s, e)
        }
        if key == "custom"
            && let Some(c) = self.custom.as_mut()
        {
            c.route(s, e)
        }
    }
    fn receive(&mut self, m: Message, d: &Data, out: &mut Vec<Effect>) {
        if let Some(editor) = &mut self.editor
            && matches!(&m,Message::Answered(k,_)|Message::Reply(k,_) if crate::editor::Editor::handles(k))
        {
            match editor.receive(m, &self.c, self.shared.as_ref(), d, out) {
                crate::editor::Finish::Open => {}
                crate::editor::Finish::Closed => self.editor = None,
                crate::editor::Finish::Saved(note) => {
                    self.note = note;
                    self.editor = None;
                    self.refresh(out)
                }
            }
            return;
        }
        if matches!(m, Message::Tick) && !d.busy.waiting() {
            self.poll_report(d.now, out);
            self.hourly(d.now, out);
            self.poll_accounts(d.now, out);
        }
        match m {
            Message::Access(k, a, _) if !d.busy.waiting() => self.access(k, a, d.now, out),
            Message::Answered("report.save", r) => self.save_report(r, out),
            Message::Answered("analytics.csv", r) => self.save_csv(r, out),
            Message::Answered("fleet.pick", r) => self.picked_folder(r, out),
            Message::Answered("reset.find", r) => self.found(r, out),
            Message::Answered("custom", r) => self.custom_done(r, out),
            Message::Shown | Message::Tick
                if matches!(m, Message::Shown) || self.revision != d.snapshot_revision =>
            {
                self.revision = d.snapshot_revision;
                self.counts(out);
                self.refresh(out);
                if matches!(
                    self.c.open.as_str(),
                    "send_now"
                        | "window_anchor"
                        | "crash_restart"
                        | "headless_run"
                        | "compact_continue"
                        | "model_fallback"
                ) {
                    out.push(Effect::Rebuild)
                }
            }
            Message::Reply(cmd, a) => self.reply(cmd, a, d, out),
            Message::Press(k)
                if !d.busy.waiting()
                    && self.action.is_none()
                    && self.confirm.is_none()
                    && self.c.allowed(k) =>
            {
                match k {
                    "turn_on" | "watch" => self.arm(
                        Arm::new(
                            &self.c,
                            if k == "turn_on" { "armed" } else { "shadow" },
                            false,
                        ),
                        d,
                        out,
                    ),
                    "turn_off" => self.act("advanced-disarm", self.c.capability(), out),
                    "all_off" => self.act("advanced-disarm-all", Map::new(), out),
                    _ => {}
                }
            }
            Message::Press(k)
                if !d.busy.waiting() && self.action.is_none() && self.question.is_none() =>
            {
                self.rule_action(k, out);
                self.courier_action(k, out);
                self.report_action(k, out);
                self.remote_action(k, out);
                self.fleet_action(k, out);
                self.analytics_action(k, out);
                self.account_action(k, out);
                self.profile_action(k, d.now, out);
                self.save_words(k, out);
                self.work_press(k, d, out);
                self.kept_action(k, d, out);
            }
            Message::Answered("advanced.confirm", r) => {
                if let Some((cmd, args)) = self.question.take()
                    && matches!(r, ResultOf::Dialog(Outcome::Accept, _))
                    && !d.busy.waiting()
                {
                    self.act(cmd, args, out);
                }
            }
            Message::Answered("arm", result) => {
                if let Some(q) = &self.confirm
                    && self.action.is_none()
                {
                    if let ResultOf::Dialog(Outcome::Accept, tick) = result
                        && !d.busy.waiting()
                        && q.arm.id == self.c.open
                        && self.c.admits(q.arm.state)
                    {
                        self.act("advanced-arm", q.accepted(tick), out);
                    } else {
                        self.confirm = None
                    }
                }
            }
            _ => {}
        }
    }
}
