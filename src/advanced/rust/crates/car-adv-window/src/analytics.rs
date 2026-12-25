use crate::{frame::*, keep_on::button, model::*, page::Features, status::digits};
use car_machine::json::{Map, Value};
use car_platform::ui::desktop::{Native, Picked};
use car_ui::{layout::Edges, theme::Token, tree::NodeId};
use car_window::{
    display::{Words, number, object, text, yes},
    page::{Ask, Effect, Key, ResultOf, View},
};
use std::collections::HashSet;
const TOGGLE: [Key; 64] = [
    "project.0",
    "project.1",
    "project.2",
    "project.3",
    "project.4",
    "project.5",
    "project.6",
    "project.7",
    "project.8",
    "project.9",
    "project.10",
    "project.11",
    "project.12",
    "project.13",
    "project.14",
    "project.15",
    "project.16",
    "project.17",
    "project.18",
    "project.19",
    "project.20",
    "project.21",
    "project.22",
    "project.23",
    "project.24",
    "project.25",
    "project.26",
    "project.27",
    "project.28",
    "project.29",
    "project.30",
    "project.31",
    "project.32",
    "project.33",
    "project.34",
    "project.35",
    "project.36",
    "project.37",
    "project.38",
    "project.39",
    "project.40",
    "project.41",
    "project.42",
    "project.43",
    "project.44",
    "project.45",
    "project.46",
    "project.47",
    "project.48",
    "project.49",
    "project.50",
    "project.51",
    "project.52",
    "project.53",
    "project.54",
    "project.55",
    "project.56",
    "project.57",
    "project.58",
    "project.59",
    "project.60",
    "project.61",
    "project.62",
    "project.63",
];
#[derive(Default)]
pub struct Analytics {
    open: HashSet<String>,
    told: String,
    days: Option<i32>,
}
fn left(used: f64) -> f64 {
    if used >= 100. {
        0.
    } else {
        ((100. - used.max(0.)) * 10.).round_ties_even().max(1.) / 10.
    }
}
fn counted(m: &Map, k: &str) -> bool {
    matches!(m.get(k), Some(Value::Int(_) | Value::Float(_)))
}
impl Catalog {
    fn tokens(&self, name: &str, m: &Map) -> String {
        let count = |k| digits(number(m, k).round_ties_even() as i64);
        let mut s = name.to_owned();
        if ["input", "output", "turns"]
            .iter()
            .any(|k| number(m, k) > 0.)
        {
            let mut n = self.w("analytics.numbers");
            for k in ["input", "cached", "output", "reasoning", "turns"] {
                n = n.replace(&format!("{{{k}}}"), &self.embed(count(k)))
            }
            s.push_str(" · ");
            s.push_str(&n);
        }
        if counted(m, "lifetime") {
            s.push_str(" · ");
            s.push_str(&self.fill("analytics.lifetime", "n", count("lifetime")))
        }
        s
    }
    fn pace(&self, v: &mut View<'_>, p: NodeId, m: &Map) {
        let pace = card(v, p, self.w("analytics.pace"));
        let w = Words {
            locale: v.locale,
            data: v.data,
        };
        let mut seen = false;
        for r in maps(m, "paces").filter(|m| counted(m, "used")) {
            seen = true;
            let percent = left(number(r, "used"));
            let mut s = self
                .fill(
                    "analytics.left",
                    "window",
                    w.window_name(number(r, "minutes")),
                )
                .replace("{percent}", &percent.to_string());
            if counted(r, "change_hour") {
                s.push_str(" · ");
                s.push_str(&self.fill(
                    "analytics.change",
                    "change",
                    (number(r, "change_hour") * 10.).round_ties_even() / 10.,
                ));
            }
            line(v, pace, s, Token::Ink);
            let eta = number(r, "eta");
            let reset = number(r, "reset_at");
            let mut next = if eta > 0. {
                self.fill("analytics.eta", "time", w.clock_time(eta))
            } else {
                self.w("analytics.not_enough")
            };
            if reset > 0. {
                next.push(' ');
                next.push_str(&self.fill("analytics.resets", "time", w.clock_time(reset)));
            }
            line(v, pace, next, Token::Secondary);
        }
        if !seen {
            line(v, pace, self.w("analytics.no_reading"), Token::Secondary);
        }
    }
    fn analytics(&self) -> Option<&Map> {
        if self.open != "usage_analytics" || !standing(self.row()?) {
            return None;
        }
        self.cards.get("advanced-analytics")
    }
}
impl Features {
    pub fn analytics_card(&self, v: &mut View<'_>, p: NodeId) {
        let c = &self.c;
        let Some(m) = c.analytics() else { return };
        c.pace(v, p, m);
        let panel = card(v, p, c.fill("analytics.tokens", "n", int(m, "days")));
        if get(m, "route") == "lifetime" {
            line(
                v,
                panel,
                c.w(if get(m, "route_by") == "check" {
                    "analytics.lifetime_checked"
                } else {
                    "analytics.lifetime_only"
                }),
                Token::Secondary,
            );
        }
        if yes(m, "behind") {
            line(v, panel, c.w("analytics.behind"), Token::Secondary);
        }
        for (r, slot) in maps(m, "projects").zip(TOGGLE) {
            let label = text(r, "label").map_or_else(|| c.w("analytics.other"), String::from);
            line(v, panel, c.tokens(&label, r), Token::Ink);
            let open = self.analytics.open.contains(get(r, "key"));
            if open {
                for item in maps(r, "conversations") {
                    let name = text(item, "label").map_or_else(
                        || get(item, "thread_id").chars().take(8).collect(),
                        String::from,
                    );
                    let nested = group(
                        v,
                        panel,
                        column(0.).pad(Edges {
                            start: 16.,
                            ..Default::default()
                        }),
                    );
                    line(v, nested, c.tokens(&name, item), Token::Secondary);
                }
            }
            button(
                v,
                panel,
                slot,
                &c.w(if open {
                    "analytics.hide"
                } else {
                    "analytics.show"
                }),
                true,
            )
        }
        if maps(m, "projects").next().is_none() {
            line(v, panel, c.w("analytics.none"), Token::Secondary)
        } else if let Some(total) = object(m, "total") {
            line(
                v,
                panel,
                c.tokens(&c.w("analytics.total"), total),
                Token::Ink,
            )
        }
        button(v, panel, "analytics.save", &c.w("analytics.save"), true);
        line(v, panel, self.analytics.told.clone(), Token::Secondary);
    }
    pub fn analytics_action(&mut self, key: Key, out: &mut Vec<Effect>) {
        let Some(m) = self.c.analytics() else { return };
        if key == "analytics.save" {
            self.analytics.days = Some(int(m, "days"));
            out.push(Effect::Ask(
                "analytics.csv",
                Ask::Windows(Native::File {
                    title: self.c.w(key),
                    save_as: Some("codex-usage.csv".into()),
                    folder: false,
                }),
            ));
        } else if let Some(i) = TOGGLE.iter().position(|k| *k == key)
            && let Some(r) = maps(m, "projects").nth(i)
        {
            let k = get(r, "key");
            if !self.analytics.open.remove(k) {
                self.analytics.open.insert(k.into());
            }
            out.push(Effect::Rebuild)
        }
    }
    pub fn save_csv(&mut self, r: ResultOf, out: &mut Vec<Effect>) {
        if let (Some(days), ResultOf::Windows(Picked::File(path))) = (self.analytics.days.take(), r)
            && let Some(s) = path.to_str()
        {
            self.act(
                "advanced-analytics-csv",
                fields([
                    ("days", days.into()),
                    ("path", s.into()),
                    ("replace", path.is_file().into()),
                ]),
                out,
            )
        }
    }
    pub fn csv_done(&mut self, m: &Map) {
        self.analytics.told = if yes(m, "done") {
            self.c.w("report.saved")
        } else {
            self.c.report_error(m)
        }
    }
}
#[test]
fn nonempty_usage_is_never_shown_as_zero_left() {
    assert_eq!(
        [left(f64::NAN), left(90.), left(99.99), left(100.)],
        [100., 10., 0.1, 0.]
    );
    let c = Catalog {
        words: crate::tests::english(),
        locale: "en".into(),
        ..Default::default()
    };
    let row = c.tokens(
        "example",
        &crate::tests::map(r#"{"input":1234,"lifetime":4567}"#),
    );
    assert!(row.contains("1,234") && row.contains("4,567"));
}
