//! Copy results are transient. Never put a token on the ordinary clipboard.
use crate::{dropdown, frame::*, keep_on::button, model::*, options::named, page::Features};
use car_machine::json::{Map, Value};
use car_ui::{theme::Token, tree::NodeId};
use car_window::{
    display::{text, yes},
    page::{Effect, Key, View},
};

#[derive(Default)]
pub struct Remote {
    pub host: Option<String>,
    pub code: Option<String>,
    // Set only by a host that can suppress history, monitoring and cloud upload.
    pub private_copy: Option<fn(&str) -> bool>,
}
fn hosts(m: &Map) -> Vec<String> {
    if !yes(m, "lan") {
        return vec![];
    }
    ids(m, "lan_urls")
        .into_iter()
        .filter_map(|s| {
            let (scheme, rest) = s.split_once("://")?;
            if !matches!(scheme, "http" | "https") {
                return None;
            }
            let addr = rest.split('/').next()?;
            let host = if addr.starts_with('[') {
                addr.split_once(']')?.0.to_owned() + "]"
            } else {
                addr.split(':').next()?.to_owned()
            };
            (!host.is_empty() && !host.contains('@') && !host.contains(char::is_whitespace))
                .then_some(host)
        })
        .collect()
}
impl Features {
    pub fn remote_card(&self, v: &mut View<'_>, p: NodeId, m: &Map) {
        if !standing(m) {
            return;
        }
        let c = &self.c;
        let api = c.open == "local_api";
        let (kind, key) = if api {
            ("api", "advanced-api")
        } else if c.open == "telegram_remote" {
            ("remote", "advanced-remote-pair-state")
        } else {
            return;
        };
        let Some(r) = c.cards.get(key) else { return };
        let panel = card(v, p, c.w(&format!("{kind}.card")));
        let state = get(r, "state");
        line(
            v,
            panel,
            c.w(&format!("{kind}.state.{state}")),
            if state == "running" {
                Token::Ink
            } else {
                Token::Accent
            },
        );
        let kept = yes(r, "token_saved");
        if api {
            line(
                v,
                panel,
                c.fill("api.address", "url", get(r, "url")),
                Token::Secondary,
            );
            line(
                v,
                panel,
                c.w(if kept {
                    "api.token_kept"
                } else {
                    "api.no_token"
                }),
                Token::Secondary,
            );
            let up = kept && state == "running";
            if yes(r, "lan") {
                line(v, panel, c.w("api.lan"), Token::Accent);
                for url in ids(r, "lan_urls") {
                    line(
                        v,
                        panel,
                        c.fill("api.lan_address", "url", url),
                        Token::Secondary,
                    );
                }
                let mut options = hosts(r);
                if up && !options.is_empty() {
                    options.push("127.0.0.1".into());
                    let title = c.w("api.copy_which");
                    caption(v, panel, title.clone());
                    let id = dropdown::add(
                        v.tree,
                        panel,
                        v.measure,
                        v.locale,
                        dropdown::Pick {
                            title,
                            options: options.into_iter().map(|h| (h.clone(), h)).collect(),
                            selected: self.remote.host.as_deref().unwrap_or_default(),
                            live: true,
                            width: Some(260.),
                        },
                    )
                    .0;
                    named(v, "api.host", id)
                }
            }
            if up {
                for k in ["api.copy", "api.copy_token"] {
                    button(v, panel, k, &c.w(k), self.remote.private_copy.is_some());
                }
            }
            button(v, panel, "api.new_token", &c.w("api.new_token"), true);
        } else {
            let note = if let Some(code) = &self.remote.code {
                c.fill("courier.pair_code", "code", code)
            } else if yes(r, "paired") {
                if get(r, "chat").is_empty() {
                    c.w("remote.paired")
                } else {
                    c.fill("remote.paired_chat", "chat", get(r, "chat"))
                }
            } else {
                c.w(if kept {
                    "remote.not_paired_token"
                } else {
                    "remote.not_paired"
                })
            };
            line(v, panel, note, Token::Secondary);
            let label = c.w(if kept {
                "courier.pair"
            } else {
                "remote.open_notices"
            });
            button(v, panel, "remote.pair", &label, true);
            caption(v, panel, c.w("remote.commands"));
            for k in [
                "status",
                "list",
                "cancel",
                "pause",
                "continue",
                "lift_pause",
            ] {
                if k != "continue" || yes(r, "continue") {
                    line(
                        v,
                        panel,
                        c.w(&format!("remote.command.{k}")),
                        Token::Secondary,
                    );
                }
            }
        }
    }
    pub fn remote_pick(&mut self, i: usize) {
        if let Some(m) = self.c.cards.get("advanced-api") {
            self.remote.host = Some(
                hosts(m)
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| "127.0.0.1".into()),
            );
        }
    }
    pub fn remote_action(&mut self, k: Key, out: &mut Vec<Effect>) {
        let c = &self.c;
        if !c.row().is_some_and(standing) {
            return;
        }
        if k == "remote.pair"
            && let Some(m) = c.cards.get("advanced-remote-pair-state")
        {
            if yes(m, "token_saved") {
                self.act("advanced-remote-pair-start", Map::new(), out)
            } else if c.rows().any(|m| get(m, "id") == "push_notices") {
                self.open("push_notices".into(), out);
            }
            return;
        }
        let Some(m) = c.cards.get("advanced-api") else {
            return;
        };
        let kept = yes(m, "token_saved");
        match k {
            "api.new_token" if kept => self.ask(
                "advanced-api-token-new",
                Map::new(),
                c.w("confirm.api_token"),
                c.w("api.new_token_yes"),
                out,
            ),
            "api.new_token" => self.act("advanced-api-token-new", Map::new(), out),
            "api.copy" | "api.copy_token"
                if kept && get(m, "state") == "running" && self.remote.private_copy.is_some() =>
            {
                let mut args = fields([(
                    if k == "api.copy" {
                        "copy"
                    } else {
                        "copy_token"
                    },
                    true.into(),
                )]);
                let options = hosts(m);
                if k == "api.copy"
                    && let Some(host) = self.remote.host.as_ref().or(options.first())
                    && options.contains(host)
                {
                    args.insert("host".into(), Value::from(host.clone()));
                }
                self.act("advanced-api", args, out)
            }
            _ => {}
        }
    }
    pub fn remote_reply(&mut self, cmd: Key, args: &Map, r: &Map, out: &mut Vec<Effect>) {
        let done = yes(r, "done");
        let token = yes(args, "copy_token");
        let copied = done
            && self.remote.private_copy.is_some_and(|copy| {
                text(r, if token { "copy_token" } else { "copy_url" })
                    .filter(|s| !s.is_empty())
                    .is_some_and(copy)
            });
        if cmd == "advanced-api" {
            if copied {
                self.note = self.c.w(if token {
                    "done.api_token_copied"
                } else {
                    "done.api_copied"
                });
            } else {
                self.tell(
                    self.c.w(if token {
                        "refused.api_token_not_copied"
                    } else {
                        "refused.api_not_copied"
                    }),
                    out,
                )
            }
            return;
        }
        if cmd == "advanced-remote-pair-start" {
            self.remote.code = text(r, "code").filter(|_| done).map(String::from);
            self.card_read("advanced-remote-pair-state", Map::new(), out)
        } else {
            if done {
                self.note = self.c.w(if copied {
                    "done.api_token"
                } else {
                    "done.api_token_kept"
                });
            }
            self.card_read("advanced-api", Map::new(), out)
        }
        if !done {
            self.tell(self.c.card_error(r), out)
        }
    }
}
impl Catalog {
    pub fn card_error(&self, r: &Map) -> String {
        let reason = get(r, "refusal");
        let s = self.w(&format!("refused.{reason}"));
        if s.is_empty() { self.refusal(r) } else { s }
    }
}
#[test]
fn no_private_clipboard_never_requests_a_copy() {
    let mut f = crate::tests::loaded();
    f.c.select("early_reset".into());
    f.c.cards.insert(
        "advanced-api",
        crate::tests::map(r#"{"token_saved":true,"state":"running"}"#),
    );
    let mut out = vec![];
    f.remote_action("api.copy_token", &mut out);
    assert!(out.is_empty());
    f.remote_action("api.new_token", &mut out);
    assert!(matches!(out.as_slice(), [Effect::Ask(..)]));
}
