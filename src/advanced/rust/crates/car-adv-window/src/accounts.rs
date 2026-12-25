use crate::{
    account::{ACCOUNT, AUTO},
    frame::*,
    keep_on::button,
    meter::{Shares, span},
    model::*,
    options::named,
    page::Features,
};
use car_machine::json::Map;
use car_ui::{
    chrome::Spoken,
    controls::{button::Weight, check::Check},
    layout::{Edges, Kind, Place, Style},
    theme::{Role, Token},
    tree::NodeId,
};
use car_window::{
    display::{Words, items, number, yes},
    page::{Effect, Key, Label, View},
};
use std::collections::{HashSet, VecDeque};
const ROWS: [(Key, Key); 32] = [
    ("profile.0", "switch.0"),
    ("profile.1", "switch.1"),
    ("profile.2", "switch.2"),
    ("profile.3", "switch.3"),
    ("profile.4", "switch.4"),
    ("profile.5", "switch.5"),
    ("profile.6", "switch.6"),
    ("profile.7", "switch.7"),
    ("profile.8", "switch.8"),
    ("profile.9", "switch.9"),
    ("profile.10", "switch.10"),
    ("profile.11", "switch.11"),
    ("profile.12", "switch.12"),
    ("profile.13", "switch.13"),
    ("profile.14", "switch.14"),
    ("profile.15", "switch.15"),
    ("profile.16", "switch.16"),
    ("profile.17", "switch.17"),
    ("profile.18", "switch.18"),
    ("profile.19", "switch.19"),
    ("profile.20", "switch.20"),
    ("profile.21", "switch.21"),
    ("profile.22", "switch.22"),
    ("profile.23", "switch.23"),
    ("profile.24", "switch.24"),
    ("profile.25", "switch.25"),
    ("profile.26", "switch.26"),
    ("profile.27", "switch.27"),
    ("profile.28", "switch.28"),
    ("profile.29", "switch.29"),
    ("profile.30", "switch.30"),
    ("profile.31", "switch.31"),
];
#[derive(Default)]
pub struct Accounts {
    pub ticked: HashSet<String>,
    pub deletes: VecDeque<String>,
    pub next: f64,
    pub meters: Shares,
}
pub fn poll(m: &Map) -> bool {
    get(m, "add_state") == "waiting"
        || get(m, "read_state") == "reading"
        || get(m, "switch_state") == "switching"
}
fn profiles(m: &Map) -> impl Iterator<Item = (&Map, (Key, Key))> {
    maps(m, "profiles")
        .filter(|o| !get(o, "id").is_empty())
        .zip(ROWS)
}
fn switchable(m: &Map, r: &Map) -> bool {
    !yes(r, "in_use") && yes(m, "offered") && matches!(get(r, "state"), "ready" | "exhausted")
}
impl Catalog {
    fn mask(&self, m: &Map, k: &str) -> String {
        let mask = get(m, k);
        if mask.is_empty() {
            self.w("account.signed_in_only")
        } else {
            mask.into()
        }
    }
    fn profile(&self, r: &Map) -> String {
        let mut parts = vec![self.mask(r, "mask")];
        if let Some(plan) = self.plan(r) {
            parts.push(plan);
        }
        let state = match get(r, "state") {
            s @ ("ready" | "exhausted" | "needs_sign_in") => s,
            _ => "damaged",
        };
        parts.push(self.w(&format!("accounts.state.{state}")));
        if yes(r, "unread") {
            parts.push(self.w("accounts.unread"));
        }
        parts.join(" · ")
    }
    pub fn saved(&self) -> Option<&Map> {
        if !matches!(self.open.as_str(), ACCOUNT | AUTO) {
            return None;
        }
        let m = self.cards.get("advanced-accounts")?;
        (standing(self.row()?) || !items(m, "profiles").is_empty()).then_some(m)
    }
    pub fn full_email(&self) -> Option<&Map> {
        if items(self.saved()?, "profiles").is_empty() {
            return None;
        }
        let auto = self.rows().find(|m| get(m, "id") == AUTO)?;
        maps(auto, "options").find(|m| get(m, "key") == "full_email")
    }
    fn account_state(&self, v: &mut View<'_>, p: NodeId, m: &Map, active: bool) {
        let w = Words {
            locale: v.locale,
            data: v.data,
        };
        let mut parts = vec![];
        let at = number(m, "read_at");
        if at > 0. {
            parts.push(self.fill("accounts.read_at", "time", w.age(v.data.now - at)));
        }
        match get(m, "candidate_state") {
            "found" if !get(m, "candidate").is_empty() => {
                parts.push(self.fill("accounts.candidate", "account", get(m, "candidate")))
            }
            "none_has_room" => parts.push(self.w("accounts.candidate_none")),
            _ => {}
        }
        if !items(m, "profiles").is_empty() {
            line(v, p, parts.join(" · "), Token::Secondary);
        }
        if active {
            let state = match get(m, "read_state") {
                "reading" => self
                    .fill("accounts.reading", "done", int(m, "read_done"))
                    .replace("{of}", &self.embed(int(m, "read_of"))),
                "held" => self.w("accounts.read_held"),
                "unknown" => self.w("accounts.read_unknown"),
                _ => String::new(),
            };
            line(v, p, state, Token::Secondary);
        }
        let key = match get(m, "switch_state") {
            "" => None,
            "switching" => Some("switching"),
            "switched" => Some("switched"),
            "not_started" => Some("switch_not_started"),
            "not_put_back" => Some("switch_not_put_back"),
            "unverified" => Some("switch_unverified"),
            "not_closed" | "held" | "locked" | "not_usable" => Some("switch_not_done"),
            _ => Some("switch_undone"),
        };
        if let Some(k) = key {
            line(
                v,
                p,
                self.fill(
                    &format!("accounts.{k}"),
                    "account",
                    self.mask(m, "switch_mask"),
                ),
                Token::Secondary,
            );
        }
        let state = match get(m, "add_state") {
            "waiting" => "account.waiting",
            "added" => "accounts.added",
            "not_added" => "accounts.not_added",
            _ => return,
        };
        line(v, p, self.w(state), Token::Secondary);
    }
}
impl Features {
    fn picked(&self, m: &Map) -> VecDeque<String> {
        profiles(m)
            .map(|(r, _)| get(r, "id"))
            .filter(|id| self.accounts.ticked.contains(*id))
            .map(String::from)
            .collect()
    }
    pub fn saved_accounts(&self, v: &mut View<'_>, p: NodeId, row: &Map) {
        let c = &self.c;
        let Some(m) = c.saved() else { return };
        let active = standing(row);
        let usable = get(m, "store") == "usable";
        let any = profiles(m).next().is_some();
        let panel = put(
            v,
            p,
            column(0.).pad(Edges::of(16., 18.)),
            car_window::header::Card,
        );
        let header = group(
            v,
            panel,
            Style::of(Kind::Row {
                gap: 8.,
                place: Place::Centre,
            }),
        );
        put(
            v,
            header,
            Style::default().grow(1),
            Label::new(c.w("accounts.title"), Role::Title, Token::Ink),
        );
        if active {
            let wait = number(m, "read_next_at") - v.data.now;
            let label = if wait > 0. {
                c.fill(
                    "accounts.read_wait",
                    "time",
                    span(
                        &Words {
                            locale: v.locale,
                            data: v.data,
                        },
                        wait,
                    ),
                )
            } else {
                c.w("accounts.read")
            };
            let id = v.button(header, "accounts.read", &label, Weight::Plain);
            let read = any && wait <= 0. && get(m, "read_state") != "reading";
            v.enable(id, read);
            if !read {
                v.nodes.stops.retain(|n| *n != id);
            }
        }
        line(
            v,
            panel,
            c.w(if c.open == AUTO {
                "accounts.help"
            } else {
                "accounts.help_switch"
            }),
            Token::Secondary,
        );
        if active && !usable {
            let key = match get(m, "store") {
                "no_file" => "accounts.no_file",
                "unreadable" => "accounts.unreadable",
                _ => "accounts.not_file",
            };
            line(v, panel, c.w(key), Token::Secondary);
        }
        self.accounts.meters.retain(m);
        for (r, (slot, switch)) in profiles(m) {
            let h = group(
                v,
                panel,
                Style::of(Kind::Row {
                    gap: 8.,
                    place: Place::Centre,
                }),
            );
            let check = Check::new(c.profile(r), self.accounts.ticked.contains(get(r, "id")));
            let id = put(v, h, Style::default(), Spoken(check));
            named(v, slot, id);
            if yes(r, "in_use") {
                put(
                    v,
                    h,
                    Style::default(),
                    Label::new(c.w("accounts.in_use"), Role::Body, Token::Accent),
                );
            }
            self.accounts.meters.draw(c, v, panel, r);
            if switchable(m, r) {
                button(
                    v,
                    panel,
                    switch,
                    &c.w("accounts.switch"),
                    usable && get(m, "switch_state") != "switching",
                );
            }
        }
        if !any {
            line(v, panel, c.w("accounts.none"), Token::Secondary);
        }
        c.account_state(v, panel, m, active);
        if active {
            button(
                v,
                panel,
                "accounts.add",
                &c.w("accounts.add"),
                (usable || get(m, "store") == "no_file") && get(m, "add_state") != "waiting",
            );
            button(v, panel, "accounts.save", &c.w("accounts.save"), usable);
        }
        button(
            v,
            panel,
            "accounts.delete",
            &c.w("accounts.delete"),
            !self.picked(m).is_empty(),
        );
        button(
            v,
            panel,
            "accounts.delete_all",
            &c.w("accounts.delete_all"),
            any,
        );
    }
    pub fn profile_action(&mut self, k: Key, now: f64, out: &mut Vec<Effect>) {
        let c = &self.c;
        let Some(m) = c.saved() else { return };
        let usable = get(m, "store") == "usable";
        let active = c.row().is_some_and(standing);
        let mut picked = self.picked(m);
        let (cmd, args, question, label) = match k {
            "accounts.read"
                if active
                    && number(m, "read_next_at") <= now
                    && get(m, "read_state") != "reading"
                    && profiles(m).next().is_some() =>
            {
                self.act("advanced-accounts-read", Map::new(), out);
                return;
            }
            "accounts.add"
                if active
                    && (usable || get(m, "store") == "no_file")
                    && get(m, "add_state") != "waiting" =>
            {
                (
                    "advanced-accounts-add",
                    Map::new(),
                    c.w("confirm.accounts_add"),
                    k,
                )
            }
            "accounts.save" if active && usable => (
                "advanced-accounts-save",
                Map::new(),
                c.w("confirm.accounts_save"),
                k,
            ),
            "accounts.delete_all" if profiles(m).next().is_some() => (
                "advanced-accounts-delete",
                fields([("all", true.into())]),
                c.w("confirm.accounts_delete_all"),
                k,
            ),
            "accounts.delete" if !picked.is_empty() => {
                let question = c.fill("confirm.accounts_delete", "n", picked.len());
                let id = picked.pop_front().unwrap();
                self.accounts.deletes = picked;
                (
                    "advanced-accounts-delete",
                    fields([("id", id.into())]),
                    question,
                    k,
                )
            }
            _ => {
                let Some((r, (slot, _))) = profiles(m).find(|(_, keys)| keys.0 == k || keys.1 == k)
                else {
                    return;
                };
                let id = get(r, "id");
                if k == slot {
                    if !self.accounts.ticked.remove(id) {
                        self.accounts.ticked.insert(id.into());
                    }
                    out.push(Effect::Rebuild);
                    return;
                }
                if !usable || get(m, "switch_state") == "switching" || !switchable(m, r) {
                    return;
                }
                (
                    "advanced-accounts-switch",
                    fields([("id", id.into())]),
                    c.fill("confirm.accounts_switch", "account", c.mask(r, "mask")),
                    "accounts.switch",
                )
            }
        };
        self.ask(cmd, args, question, c.w(label), out)
    }
    pub fn account_reply(&mut self, cmd: Key, args: &Map, r: &Map, out: &mut Vec<Effect>) {
        let many = cmd.starts_with("advanced-accounts-");
        let c = &self.c;
        if !yes(r, "done") {
            let k = get(r, "refusal");
            let key = match k {
                "sign_in_not_file" => "accounts.not_file".into(),
                "restart_busy" if many => "refused.accounts_switch_busy".into(),
                "restart_busy" => "account.restart.busy".into(),
                _ => format!("refused.{k}"),
            };
            let s = c.w(&key);
            self.tell(if s.is_empty() { c.refusal(r) } else { s }, out);
        } else if cmd == "advanced-accounts-delete" {
            if yes(args, "all") {
                self.note = c.w("done.accounts_deleted");
                self.accounts.ticked.clear();
            } else {
                self.accounts.ticked.remove(get(args, "id"));
                if let Some(id) = self.accounts.deletes.pop_front() {
                    self.act(cmd, fields([("id", id.into())]), out);
                    return;
                }
            }
        } else if cmd == "advanced-accounts-save" {
            if yes(r, "saved") {
                self.note = c.w("done.accounts_saved")
            } else {
                self.tell(c.w("refused.accounts_not_saved"), out)
            }
        }
        self.accounts.deletes.clear();
        self.card_read(
            if many {
                "advanced-accounts"
            } else {
                "advanced-account"
            },
            Map::new(),
            out,
        )
    }
}
