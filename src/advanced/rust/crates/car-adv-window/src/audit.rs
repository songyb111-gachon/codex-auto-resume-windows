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
    plug::WindowPlug,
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
            "advanced-resets",
            r#"{"done":true,"count_unproven":true,"reading":{"credits":3},"families":[{"minutes":300,"open_full":true},{"minutes":10080}],"rules":[{"state":"ready","capability":"reset_credit","reason":"ask_first","minutes":300,"rule_id":2},{"state":"held","capability":"reset_message","rule_id":1,"words":"Example","minutes":10080}]}"#,
        ),
        (
            "advanced-keep-going",
            r#"{"done":true,"count_capped":true,"rows":[{"thread_id":"example","state":"on","used":1,"allowed":3}]}"#,
        ),
        (
            "advanced-prompts",
            r#"{"done":true,"after_turn_unproven":true}"#,
        ),
        (
            "advanced-power-tasks",
            r#"{"done":true,"running":[{"thread_id":"example","name":"Example"}]}"#,
        ),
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
fn high_contrast() -> Appearance {
    Appearance::Contrast(SystemColours {
        window: Colour::rgb(1, 2, 3),
        window_text: Colour::rgb(251, 252, 253),
        window_frame: Colour::rgb(11, 201, 13),
        control: Colour::rgb(21, 22, 23),
        grey_text: Colour::rgb(63, 242, 63),
        highlight: Colour::rgb(26, 235, 255),
        highlight_text: Colour::rgb(5, 1, 9),
    })
}
fn matrix(all_states: bool) {
    let drawing = Drawing::new().unwrap();
    let contrast = high_contrast();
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
                            for variant in 0..6 {
                                if look == (variant + pair) % 9 {
                                    chat_layout(&w, locale, room, &skin, &setter, variant);
                                }
                            }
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
                            chat_layout(&w, locale, room, &skin, &setter, pair);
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

#[test]
fn example_pairs_and_work_dialogs() {
    let drawing = Drawing::new().unwrap();
    for (language, &locale) in l10n::LOCALES
        .iter()
        .chain(["en", "ar", "ko"].iter())
        .enumerate()
    {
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
        let words = words(locale);
        let mut c = Catalog {
            words: words.clone(),
            locale: locale.into(),
            ..Default::default()
        };
        c.adopt(map(r#"{"done":true,"capabilities":[{"id":"prompt_queue","state":"armed"},{"id":"steer_send","state":"armed"}]}"#));
        let mut data = Data::default();
        data.now = 1800000000.;
        let reference = language >= l10n::LOCALES.len();
        for pair in 0..if reference { 1 } else { 10 } {
            let mut effects = vec![];
            for id in words
                .keys()
                .filter_map(|k| k.as_str()?.strip_prefix("name."))
            {
                c.open = id.into();
                if let Some(e) = crate::examples::Examples::default().ask(&c, &data) {
                    effects.push(e)
                }
            }
            assert_eq!(effects.len(), 50);
            let prompts = map(r#"{"done":true,"after_turn_unproven":true}"#);
            effects.push(
                crate::find::Sheet::find(
                    &c,
                    &map(r#"{"done":true,"conversations":[{"thread_id":"one","name":"A"}]}"#),
                )
                .ask(&c, "find"),
            );
            effects.push(
                c.follow(
                    &data,
                    &map(r#"{"done":true,"link":"exact","end":"recovered"}"#),
                    "A",
                )
                .ask(&c, "follow"),
            );
            for trigger in ["steer", "after_turn", "day", "week", "at_time"] {
                let ed = crate::editor::Editor::open(
                    &c,
                    &prompts,
                    vec![("one".into(), "A".into())],
                    None,
                    &mut effects,
                )
                .unwrap();
                let mut draft = ed.draft.borrow_mut();
                draft.trigger = trigger.into();
                if trigger == "steer" {
                    draft.error = draft.image_word(&c, "refused.image_too_large");
                }
            }
            effects.push(crate::find::Sheet::find(&c, &Map::new()).ask(&c, "find"));
            effects.push(c.follow(&data, &Map::new(), "A").ask(&c, "follow"));
            // As many pictures as a message takes, so that they stand in more than one line.
            let mut row = map(
                r#"{"prompt_id":1,"state":"waiting","thread_id":"one","words":"Example","trigger":"at_time","images":[{"id":"one"}]}"#,
            );
            if let Some(Value::Array(images)) = row.get_mut("images") {
                *images = vec![images[0].clone(); 10];
            }
            crate::editor::Editor::open(&c, &prompts, vec![], Some(&row), &mut effects).unwrap();
            assert_eq!(effects.len(), 60);
            for (index, effect) in effects.into_iter().enumerate() {
                let Effect::Ask(key, Ask::Dialog(make)) = effect else {
                    panic!()
                };
                // Keep the three original reference cases, then rotate the full
                // catalog through the same design, light, DPI and text pairs.
                let n = if reference {
                    0
                } else {
                    10 * ((language + index + pair) % 9) + pair
                };
                let scale: f32 = [1., 1.25, 1.5, 1.75, 2.][n / 2 % 5] * [1., 1.5][n % 2];
                setter.set_scale(scale);
                let design = Design::ALL[n / 30];
                let appearance = [Appearance::Light, Appearance::Dark, high_contrast()][n / 10 % 3];
                let skin = Skin::new(&drawing, Theme::new(appearance, design, None));
                let room = Room {
                    width: ((if locale == "ar" { 640. } else { 960. }) * scale).round_ties_even()
                        as i32,
                    height: (780. * scale).round_ties_even() as i32,
                    scale,
                    flow,
                };
                let m = measure(&setter, room);
                let mut d = make(&setter, m, room, &skin).unwrap();
                assert!(
                    d.room.height > 0 && d.room.width > 0 && !d.name().is_empty(),
                    "{key}"
                );
                assert!(d.tree.holds(d.body) && d.tree.holds(d.card));
                // Inspect both the actual viewport and the full content, including
                // controls which initially stand below the fold.
                let ground = d.tree.holder(d.card).unwrap();
                let at = d.tree.pixels(ground);
                assert!(at.y + at.h <= d.room.height && at.h > 0);
                if let Some(page) = d.tree.page(ground) {
                    let extents = page.extents();
                    assert_eq!(extents.viewport, at.h);
                    if extents.overflows() {
                        let mut full = d.room;
                        full.height += extents.extent - extents.viewport;
                        let title = d.name().to_string();
                        d.arrange(&setter, m, full, &title).unwrap();
                        assert!(!d.tree.page(ground).unwrap().extents().overflows());
                    }
                }
                let mut checks = Checks::new(room.scale, flow);
                checks.dialog(&d, &setter, m.text);
                checks
                    .lines
                    .extend(audit::audit(key, &d.tree, &skin, m, flow));
                assert!(
                    checks.lines.is_empty(),
                    "{locale} {index} {key} {n} {:?}",
                    checks.lines
                );
                if key == "compose" {
                    assert!(d.accept.is_some());
                    if index == 59 {
                        assert_eq!(d.default, d.accept)
                    } else {
                        assert!(d.default.is_none())
                    }
                }
            }
        }
    }
}

fn chat_layout(
    words: &Map,
    locale: &str,
    room: Room,
    skin: &Skin,
    setter: &Typesetter,
    variant: usize,
) {
    let plug = Advanced::default();
    plug.adopt_catalog(locale, words);
    let mut data = Data::default();
    data.page = "chat".into();
    let mut chat = crate::chat::Chat::default();
    let list = if variant == 0 {
        "{}"
    } else if variant == 1 {
        r#"{"done":true,"capabilities":[{"id":"codex_chat","state":"off"}]}"#
    } else {
        r#"{"done":true,"capabilities":[{"id":"codex_chat","state":"armed"}]}"#
    };
    plug.lists
        .shared
        .borrow_mut()
        .adopt("advanced-list", &map(list), &data);
    if variant > 2 {
        chat.thread = Some("example-thread".into())
    }
    if variant > 3 {
        let mut r = map(
            r#"{"done":true,"words_limit":200,"turns":[{"status":"inProgress","messages":[{"from":"you","words":"Example"},{"from":"codex","words":"Example"}],"counts":{"commands":2,"files":1}}],"messages":[{"state":"waiting"},{"state":"in_flight"},{"reason":"not_taken"}]}"#,
        );
        if variant.is_multiple_of(2) {
            r.insert("limit".into(), map(r#"{"full":true}"#).into());
        }
        chat.view = Some(r)
    }
    let clock = Clock::new(Motion::Nothing);
    let mut tree = Tree::new(Style::default(), None);
    let host = tree.root();
    let mut nodes = Nodes::default();
    let m = measure(setter, room);
    let mut v = View {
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
    chat.build(&mut v);
    chat.update(&mut v);
    tree.arrange(room, m);
    let page = nodes.scroll.unwrap();
    let dims = tree.page(page).unwrap().extents();
    if dims.overflows() {
        tree.arrange(
            Room {
                height: room.height + dims.extent - dims.viewport,
                ..room
            },
            m,
        )
    }
    for &id in &nodes.stops {
        assert!(nodes.key(id).is_some())
    }
    assert_eq!(nodes.id("chat.send").is_some(), variant > 3);
    let lines = audit::audit("chat", &tree, skin, m, room.flow);
    assert!(lines.is_empty(), "{locale} {variant} {lines:?}");
}

#[test]
fn timeline_fallback_and_row_overlays_in_every_catalog() {
    use car_surface::wire::PendingRow;
    use car_window::plug::ListKind;
    let plug = Advanced::default();
    let row = PendingRow::read(
        map(r#"{"interruption_id":"x","code":"withdraw","reason":"channel_not_taken"}"#).into(),
    )
    .unwrap();
    let other = PendingRow::read(map(r#"{"code":"withdraw","reason":"other"}"#).into()).unwrap();
    let mut detail = String::new();
    plug.timeline_line(&row, &mut detail);
    assert_eq!(detail, get(&words("en"), "page.timeline.channel_not_taken"));
    plug.lists.shared.borrow_mut().status = map(
        r#"{"kinds":{"x":"agent_host"},"agent_host_held":["x"],"vscode_required":["x"],"compacting":["x"],"model_not_restored":["x"],"silent":["x"]}"#,
    );
    for &locale in l10n::LOCALES {
        let catalog = words(locale);
        plug.adopt_catalog(locale, &catalog);
        plug.timeline_line(&row, &mut detail);
        plug.timeline_line(&other, &mut detail);
        assert_eq!(detail, get(&catalog, "page.timeline.channel_not_taken"));
        let w = |k: &str| {
            let s = get(&catalog, &format!("page.{k}"));
            assert!(!s.is_empty(), "{locale} {k}");
            s.to_owned()
        };
        for (list, first, last) in [
            (
                ListKind::Pending,
                w("row.agent_host_held"),
                vec![w("row.compact"), w("row.model_not_restored")],
            ),
            (
                ListKind::History,
                "B".into(),
                vec![w("row.model_not_restored"), w("row.silent")],
            ),
        ] {
            let mut cells = vec!["A".into(), "B".into(), "C".into()];
            plug.list_ext(list).unwrap().cells(&row, &mut cells);
            assert_eq!(
                cells,
                [
                    format!("A · {}", w("row.kind.agent_host")),
                    format!("{first} · {}", last.join(" · ")),
                    "C".into()
                ]
            );
        }
        for key in [
            "refused.not_on",
            "chat.you",
            "chat.codex",
            "chat.sending",
            "chat.sent",
            "chat.limit",
            "chat.not_taken",
            "confirm.chat",
            "chat.send",
            "chat.cancel",
        ] {
            w(key);
        }
    }
}
