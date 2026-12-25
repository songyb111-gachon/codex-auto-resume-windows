use crate::{arm::Arm, frame::*, model::*, page::Features};
use car_machine::json::{Map, Value};
use car_surface::wire::Part;
use car_ui::{controls::button::Weight, theme::Token, tree::NodeId};
use car_window::{
    data::Data,
    display::{Words, conversation, object, text, yes},
    page::{Effect, Key, View},
    prompts,
};

const WAIT: [Key; 64] = [
    "send.now.0",
    "send.now.1",
    "send.now.2",
    "send.now.3",
    "send.now.4",
    "send.now.5",
    "send.now.6",
    "send.now.7",
    "send.now.8",
    "send.now.9",
    "send.now.10",
    "send.now.11",
    "send.now.12",
    "send.now.13",
    "send.now.14",
    "send.now.15",
    "send.now.16",
    "send.now.17",
    "send.now.18",
    "send.now.19",
    "send.now.20",
    "send.now.21",
    "send.now.22",
    "send.now.23",
    "send.now.24",
    "send.now.25",
    "send.now.26",
    "send.now.27",
    "send.now.28",
    "send.now.29",
    "send.now.30",
    "send.now.31",
    "send.now.32",
    "send.now.33",
    "send.now.34",
    "send.now.35",
    "send.now.36",
    "send.now.37",
    "send.now.38",
    "send.now.39",
    "send.now.40",
    "send.now.41",
    "send.now.42",
    "send.now.43",
    "send.now.44",
    "send.now.45",
    "send.now.46",
    "send.now.47",
    "send.now.48",
    "send.now.49",
    "send.now.50",
    "send.now.51",
    "send.now.52",
    "send.now.53",
    "send.now.54",
    "send.now.55",
    "send.now.56",
    "send.now.57",
    "send.now.58",
    "send.now.59",
    "send.now.60",
    "send.now.61",
    "send.now.62",
    "send.now.63",
];

fn waiting(d: &Data) -> impl Iterator<Item = &Map> {
    d.snapshot
        .iter()
        .filter_map(|s| match &s.pending {
            Part::Got(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .map(|row| row.record().to_row())
        .filter(|r| {
            text(r, "interruption_id").is_some()
                && matches!(
                    get(r, "code"),
                    "waiting_reset"
                        | "waiting_usage"
                        | "waiting_thread"
                        | "scheduled"
                        | "failed_retryable"
                )
        })
}
pub fn affirm(s: &str) -> &str {
    s.trim_end_matches(['.', '…', ' ', '。'])
}
pub fn button(v: &mut View<'_>, p: NodeId, key: Key, title: &str, enabled: bool) {
    let r = group(
        v,
        p,
        wrap().pad(car_ui::layout::Edges {
            top: 2.,
            bottom: 8.,
            ..Default::default()
        }),
    );
    let id = v.button(r, key, title, Weight::Plain);
    v.enable(id, enabled);
    if !enabled {
        v.nodes.stops.retain(|&n| n != id)
    }
}
impl Catalog {
    fn again(&self, m: &Map) -> bool {
        kept(m) && !yes(m, "send_again") && yes(m, "send_again_offered")
    }
    fn again_allowed(&self) -> bool {
        self.admits("shadow")
            && object(&self.list, "policy").is_none_or(|p| {
                !matches!(p.get("allowed"), Some(Value::Array(_)))
                    || ids(p, "allowed")
                        .iter()
                        .any(|s| s == "once_more_when_unsure")
            })
    }
    fn keep_args(&self, again: bool) -> Map {
        let mut a = self.capability();
        a.insert("keep_on".into(), again.into());
        a.insert("send_again".into(), again.into());
        if again {
            a.insert("generation".into(), self.generation());
            a.insert(
                "confirmed".into(),
                vec!["keep_on".into(), "send_again".into()].into(),
            );
        }
        a
    }
    pub fn keep(&self, v: &mut View<'_>, p: NodeId, m: &Map) {
        caption(v, p, self.w("keep_on"));
        line(
            v,
            p,
            self.w(if !kept(m) {
                "keep_on.off"
            } else if yes(m, "send_again") {
                "keep_on.again"
            } else {
                "keep_on.on"
            }),
            Token::Ink,
        );
        if !kept(m) {
            button(
                v,
                p,
                "keep",
                &self.w("keep_on.turn_on"),
                self.statement().is_some() && self.admits("armed"),
            );
        } else {
            if self.again(m) {
                button(
                    v,
                    p,
                    "again",
                    &self.w("keep_on.send_again"),
                    self.again_allowed(),
                );
            }
            button(v, p, "let.go", &self.w("keep_on.turn_off"), true);
        }
        let notice = get(m, "notice");
        if !matches!(get(m, "stored"), "" | "off")
            && (yes(m, "keep_on") || notice == "engine_changed")
        {
            prose(
                v,
                p,
                self.w(&format!("kept.{notice}")),
                Token::Accent,
                8.,
                0.,
            );
        }
    }
    pub fn waiting(&self, v: &mut View<'_>, p: NodeId, m: &Map) {
        if self.open != "send_now" || get(m, "state") != "armed" {
            return;
        }
        let panel = card(v, p, self.w("send_now.title"));
        if waiting(v.data).next().is_none() {
            line(v, panel, self.w("send_now.none"), Token::Secondary);
        }
        let words = Words {
            locale: v.locale,
            data: v.data,
        };
        for (slot, r) in WAIT.into_iter().zip(waiting(v.data)) {
            line(
                v,
                panel,
                format!("{} · {}", conversation(r), words.code_label(r)),
                Token::Ink,
            );
            button(v, panel, slot, &self.w("send_now.button"), true)
        }
    }
}
impl Features {
    pub fn ask(
        &mut self,
        cmd: Key,
        args: Map,
        question: String,
        accept: String,
        out: &mut Vec<Effect>,
    ) {
        if self.question.is_some() {
            return;
        }
        self.question = Some((cmd, args));
        out.push(prompts::say(
            &self.c.locale,
            "advanced.confirm",
            question,
            Some(affirm(&accept)),
        ));
    }
    pub fn kept_action(&mut self, k: Key, d: &Data, out: &mut Vec<Effect>) {
        let c = &self.c;
        let Some(m) = c.row() else { return };
        match k {
            "keep" if !kept(m) && c.admits("armed") && c.statement().is_some() => {
                self.arm(Arm::new(c, "armed", true), d, out)
            }
            "again" if c.again(m) && c.again_allowed() => self.ask(
                "advanced-keep-on",
                c.keep_args(true),
                c.fill("confirm.send_again", "name", c.name(&c.open)),
                c.w("keep_on.send_again"),
                out,
            ),
            "let.go" if kept(m) => self.act("advanced-keep-on", c.keep_args(false), out),
            "feature.logs" => {
                if let Some(q) = c.log_query() {
                    out.push(Effect::Tool("logs", q.into()));
                }
            }
            _ if c.open == "send_now" && get(m, "state") == "armed" => {
                if let Some(i) = WAIT.iter().position(|s| *s == k)
                    && let Some(r) = waiting(d).nth(i)
                {
                    self.ask(
                        "advanced-send-now",
                        fields([("interruption_id", get(r, "interruption_id").into())]),
                        c.w("confirm.send_now"),
                        c.w("send_now.button"),
                        out,
                    );
                }
            }
            _ => {}
        }
    }
}
#[test]
fn policy_must_admit_both_and_releasing_needs_no_generation() {
    let mut c = Catalog::default();
    c.adopt(crate::tests::map(r#"{"done":true,"capabilities":[{"id":"example","state":"armed","keep_on":true,"send_again_offered":true}],"policy":{"allowed":["example"]}}"#));
    assert!(c.again(c.row().unwrap()));
    assert!(!c.again_allowed());
    assert_eq!(c.keep_args(false).len(), 3);
    assert_eq!(
        ids(&c.keep_args(true), "confirmed"),
        ["keep_on", "send_again"]
    );
}
