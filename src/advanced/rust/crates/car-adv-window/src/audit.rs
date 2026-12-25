//! AdvancedLayoutAudit, on the actual retained page tree without an HWND.
//! audit.json is the fixture data in pagecase.audit_data, fullest_analytics
//! and report_states with a fixed clock and a synthetic conversation id.
use crate::{Advanced, model::*, page::Features, tests::map};
use car_machine::json::{Map, Value};
use car_platform::ui::{
    Colour, Drawing,
    text::{Reading, Typesetter},
};
use car_ui::{
    audit::{self, Checks},
    clock::{Clock, Motion},
    layout::{Flow, Style},
    paint::Skin,
    theme::{Appearance, Design, SystemColours, Theme},
    tree::{Room, Tree},
};
use car_window::{
    data::Data,
    display::{object, text},
    page::{Ask, Effect, Nodes, Page, View, measure},
};
use car_words::l10n;
use std::path::Path;

const REPORT: &str = "compat_report";
const WEB: &str = "report.web";
fn capability(i: usize, k: &str) -> Value {
    let mut m = fields([
        ("id", k.into()),
        ("state", "armed".into()),
        ("stored", "armed".into()),
        ("keep_on", (!i.is_multiple_of(3)).into()),
        ("send_again", (i % 3 == 2 && k != REPORT).into()),
        (
            "notice",
            if k == REPORT {
                "hook_exception"
            } else {
                "duplicate_seen"
            }
            .into(),
        ),
    ]);
    if k == REPORT {
        m.insert("kind".into(), "action".into());
    }
    if k == "structured_rules" {
        m.insert("rules_editor".into(), true.into());
        m.insert("samples".into(), true.into());
    }
    let opts = match k {
        "window_anchor" => {
            r#"{"options":[{"key":"anchor_at_1","custom":[2,1441],"choices":[1,2,420],"value":420},{"key":"anchor_after_reset","value":1}]}"#
        }
        "usage_wrap_up" => {
            r#"{"options":[{"key":"wrap_five_hour","value":90,"choices":[85,90],"custom":[1,100]},{"key":"wrap_style","value":5,"choices":[1,2,3,4,5]},{"key":"wrap_reset_time","value":1}]}"#
        }
        "account_auto_switch" => r#"{"options":[{"key":"full_email","value":1}]}"#,
        _ => "{}",
    };

    m.extend(map(opts));
    Value::Object(m)
}
fn state(words: &Map, id: &str) -> Features {
    let mut f = Features::default();
    let c = &mut f.c;
    c.words = words.clone();
    if id.is_empty() {
        return f;
    }
    let open = if id == WEB { REPORT } else { id };
    let mut listing = map(
        r#"{"done":true,"policy":{"force_shadow":true,"allowed":["early_reset"]},"global_hourly":6,"global_hourly_default":12}"#,
    );
    let rows = words
        .keys()
        .filter_map(|k| k.as_str()?.strip_prefix("name."))
        .enumerate()
        .map(|(i, k)| capability(i, k))
        .collect();
    listing.insert("capabilities".into(), Value::Array(rows));
    c.requested = Some(open.into());
    c.adopt(listing);
    assert_eq!(c.open, open);
    let mut statement = crate::tests::statement();
    statement.insert(
        "check".into(),
        map(r#"{"grade":"auto_checked","version":"codex-cli 0.166.0-alpha.5.1"}"#).into(),
    );
    statement.insert("capability".into(), open.into());
    let warnings = words
        .iter()
        .filter(|(k, _)| {
            k.as_str().unwrap().starts_with("warning.")
                && !matches!(k.as_str().unwrap(), "warning.title" | "warning.note")
        })
        .map(|(k, v)| {
            Value::Object(fields([
                ("warning", k.as_str().unwrap().into()),
                ("text", v.clone()),
            ]))
        })
        .collect();
    statement.insert(
        "warnings".into(),
        fields([
            ("items", Value::Array(warnings)),
            ("note", c.word("warning.note").into()),
            ("title", c.word("warning.title").into()),
        ])
        .into(),
    );
    let fields_ = words
        .iter()
        .filter(|(k, _)| {
            k.as_str()
                .unwrap()
                .starts_with(&format!("statement.{open}."))
        })
        .map(|(k, v)| {
            Value::Object(fields([
                ("title", k.as_str().unwrap().into()),
                ("text", v.clone()),
            ]))
        })
        .collect();
    statement.insert("fields".into(), Value::Array(fields_));
    c.read_statement(open, statement);
    let kept = map(include_str!("audit.json"));
    for cmd in [
        "advanced-account",
        "advanced-accounts",
        "advanced-analytics",
        "advanced-fleet",
    ] {
        c.cards.insert(cmd, object(&kept, cmd).unwrap().clone());
    }
    for (cmd, content) in [
        (
            "advanced-courier",
            r#"{"events":1,"channels":[{"channel":"ntfy","saved":true},{"channel":"webhook","saved":true},{"channel":"telegram","saved":true},{"channel":"email","saved":true}],"telegram":{"token_saved":true},"event_order":["usage_limit_detected","recovered","failed","needs_you","stopped_unexpectedly","restarted","update_offered"]}"#,
        ),
        (
            "advanced-api",
            r#"{"done":true,"state":"running","token_saved":true,"url":"http://127.0.0.1:8080","lan":true,"lan_urls":["http://192.0.2.1:8080"],"port":8080}"#,
        ),
        (
            "advanced-remote-pair-state",
            r#"{"done":true,"state":"running","token_saved":true,"paired":true,"continue":true}"#,
        ),
        (
            "advanced-rules",
            r#"{"limit":16,"rules":[{"tag":"brandNewVariant","known":true,"status_from":500,"status_to":599,"category":"stream_interrupted"}],"tags":["brandNewVariant","seenOnlyInTheSamples"]}"#,
        ),
        (
            "advanced-samples",
            r#"{"samples":[{"tag":"anotherVeryLongCodeOfCodexsOwnNamingSomethingNew","status":503,"form":"tagged","count":12,"last":"2027-01-15"}]}"#,
        ),
        (
            "advanced-watch-log",
            r#"{"done":true,"full":true,"days":30,"entries":[{"answer":null,"points":["schedule"],"count":123456,"last":"2027-01-15"}]}"#,
        ),
    ] {
        c.cards.insert(cmd, map(content));
    }
    if open == "usage_wrap_up" {
        c.cards.insert("advanced-wordings",map(r#"{"done":true,"limit":2000,"previews":{"300":"Example","10080":"Example"},"wordings":{}}"#));
    }
    if open == REPORT {
        let m = maps(&kept, "reports").nth(usize::from(id == WEB)).unwrap();
        f.report.built = object(m, "built").cloned();
        f.report.checked = object(m, "checked").cloned();
        f.report.last = object(m, "last").cloned();
        if let Some(k) = text(m, "job") {
            f.report.report_started_for_audit(k)
        }
        for (k, key) in [("report.login", "login"), ("report.word", "word")] {
            let e = f
                .fields
                .field(k, k, car_ui::edit::Kind::Line, 64, get(m, key));
            f.fields.edits.insert(k, e);
        }
    }
    f
}
fn check(mut f: Features, locale: &str, room: Room, skin: &Skin, setter: &Typesetter) {
    let mut data = Data::default();
    data.now = 1800000000.;
    let plug = Advanced::default();
    let clock = Clock::new(Motion::Nothing);
    let mut tree = Tree::new(Style::default(), None);
    let mut nodes = Nodes::default();
    let m = measure(setter, room);
    let host = tree.root();
    let mut view = View {
        tree: &mut tree,
        host,
        nodes: &mut nodes,
        data: &data,
        locale,
        theme: skin.theme(),
        clock: &clock,
        room,
        measure: m,
        plug: &plug,
    };
    f.build(&mut view);
    f.update(&mut view);
    tree.arrange(room, m);
    crate::frame::fit(&mut tree, &nodes, room, m);
    let scroll = nodes.scroll.unwrap();
    let clip = tree.pixels(scroll);
    let list_id = nodes.id(crate::frame::LIST).unwrap();
    let list = tree.get::<car_ui::list::List>(list_id).unwrap();
    let bounds = tree.pixels(list_id);
    assert_eq!(list.rows().len(), f.c.rows().count());
    assert_eq!(
        list.selected().map(|r| r.key.as_str()),
        f.c.row().map(|m| get(m, "id"))
    );
    let cols = car_ui::list::fit(&list.columns, bounds.w, room.scale);
    assert!(cols.iter().sum::<i32>() <= bounds.w);
    assert!(bounds.x + bounds.w <= clip.x || clip.x + clip.w <= bounds.x);
    let top = tree.pixels(nodes.id("turn_on").unwrap()).y;
    assert!(
        clip.h > 0 && clip.y + clip.h <= top && bounds.y + bounds.h <= top && top < room.height,
        "{locale} {} {clip:?} {top}",
        f.c.open
    );
    let dims = tree.page(scroll).unwrap().extents();
    if dims.overflows() {
        let mut full = room;
        full.height += dims.extent - dims.viewport;
        tree.arrange(full, m);
        crate::frame::fit(&mut tree, &nodes, full, m)
    }
    for &id in &nodes.stops {
        assert!(nodes.key(id).is_some(), "{locale} {} {id:?}", f.c.open);
    }
    let mut lines = audit::audit(&f.c.open, &tree, skin, m, room.flow);
    for (_, o) in f.c.choices() {
        if let Some(dialog) = crate::usage::Custom::new(&f.c, o) {
            let Effect::Ask(tag, Ask::Dialog(make)) = dialog.ask(&f.c) else {
                panic!()
            };
            let d = make(setter, m, room, skin).unwrap();
            let mut checks = Checks::new(room.scale, room.flow);
            checks.dialog(&d, setter, m.text);
            lines.extend(checks.lines);
            lines.extend(audit::audit(tag, &d.tree, skin, m, room.flow));
        }
    }
    assert!(
        lines.is_empty(),
        "{locale} {} {:?} {lines:?}",
        room.scale,
        skin.theme().design()
    );
}
fn words(locale: &str) -> Map {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../src/codex_auto_resume_advanced/locales/{locale}.json"
    ));
    map(&std::fs::read_to_string(path).unwrap())
}
fn matrix(all_states: bool) {
    let drawing = Drawing::new().unwrap();
    let contrast = Appearance::Contrast(SystemColours {
        window: Colour::rgb(1, 2, 3),
        window_text: Colour::rgb(251, 252, 253),
        window_frame: Colour::rgb(11, 201, 13),
        control: Colour::rgb(21, 22, 23),
        grey_text: Colour::rgb(63, 242, 63),
        highlight: Colour::rgb(26, 235, 255),
        highlight_text: Colour::rgb(5, 1, 9),
    });
    let mut total = 0;
    for &locale in l10n::LOCALES {
        let w = words(locale);
        let flow = Flow::of(locale);
        let setter = Typesetter::new(
            &drawing,
            locale,
            if flow == Flow::RightToLeft {
                Reading::RightToLeft
            } else {
                Reading::LeftToRight
            },
        );
        let ids: Vec<_> = w
            .keys()
            .filter_map(|k| k.as_str()?.strip_prefix("name."))
            .chain([WEB, ""])
            .collect();
        // Cycle each state's colour and design across the ten DPI/text pairs.
        // The baseline also sees all states together in the same skin.
        let mut visits = vec![[false; 10]; ids.len()];
        for (i, design) in Design::ALL.into_iter().enumerate() {
            for (j, appearance) in [Appearance::Light, Appearance::Dark, contrast]
                .into_iter()
                .enumerate()
            {
                let skin = Skin::new(&drawing, Theme::new(appearance, design, None));
                let look = 3 * i + j;
                for (x, dpi) in [1f32, 1.25, 1.5, 1.75, 2.].into_iter().enumerate() {
                    for (y, text) in [1., 1.5].into_iter().enumerate() {
                        let pair = x * 2 + y;
                        let scale = dpi * text;
                        let room = Room {
                            width: (960. * scale).round_ties_even() as i32,
                            height: (484. * scale).round_ties_even() as i32,
                            scale,
                            flow,
                        };
                        setter.set_scale(scale);
                        if all_states {
                            for (n, id) in ids.iter().enumerate() {
                                if look == (n + pair) % 9 || look == 0 && pair == 0 {
                                    check(state(&w, id), locale, room, &skin, &setter);
                                    visits[n][pair] = true;
                                }
                            }
                        } else {
                            check(
                                state(&w, ids[total % ids.len()]),
                                locale,
                                room,
                                &skin,
                                &setter,
                            );
                            total += 1;
                        }
                    }
                }
            }
        }
        if all_states {
            assert!(visits.iter().flatten().all(|v| *v))
        }
    }
    if !all_states {
        assert_eq!(total, l10n::LOCALES.len() * 90)
    }
}
#[test]
fn each_card_and_unread_in_both_directions() {
    matrix(true)
}
#[test]
fn every_language_design_light_scale_text() {
    matrix(false)
}
