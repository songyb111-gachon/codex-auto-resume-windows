use super::*;
use crate::{
    clock::{Clock, Motion},
    dialog::{Answer, Dialog, Prompt},
    layout::Side,
    theme::{Appearance, Design, TextSize, Theme},
};
use car_platform::ui::{
    Drawing, Pixels as P,
    dpi::Dpi,
    text::{Reading, Typesetter},
    window::{Held, Key as Stroke},
};

fn bad(expected: &str, plant: impl FnOnce(&mut Checks)) {
    let mut c = Checks::new(1., Flow::default());
    plant(&mut c);
    assert!(
        c.lines.iter().any(|s| s.contains(expected)),
        "{expected} missing from {:?}",
        c.lines
    );
}
#[test]
fn hero() {
    // WindowAudit.cs 838-860, 1037-1080
    let card = P::new(0, 0, 800, 76);
    let header = || crate::chrome::header(card, Dpi::PLAIN, Flow::default(), [20, 16]);
    type Plant = (&'static str, fn(&mut crate::chrome::Header));
    let faults: &[Plant] = &[
        ("two rows", |h| h.light.y += 2),
        ("column", |h| h.light.x += 3),
        ("glow", |h| h.light.w = 2),
        ("cover the light", |h| h.detail.x = 0),
        ("command missing", |h| h.caption.close = None),
        ("caption size", |h| {
            h.caption.close.as_mut().unwrap().at.h += 1
        }),
        ("caption top", |h| {
            h.caption.close.as_mut().unwrap().at.y += 1
        }),
        ("detail under", |h| h.detail.y -= 8),
        ("order", |h| h.caption.maximise.as_mut().unwrap().at.x += 2),
        ("end inset", |h| h.caption.close.as_mut().unwrap().at.x -= 2),
        ("headline too close", |h| h.headline.w += 1),
    ];
    let mut c = Checks::new(1., Flow::default());
    c.header(card, &header());
    assert!(c.lines.is_empty(), "{:?}", c.lines);
    for (name, change) in faults {
        bad(name, |c| {
            let mut h = header();
            change(&mut h);
            c.header(card, &h);
        });
    }
}
#[test]
fn tab_strip() {
    // WindowAudit.cs 870-966
    let first = P::new(4, 86, 100, 34);
    let v = Version {
        hero: P::new(0, 0, 800, 76),
        row: P::new(0, 86, 800, 34),
        tabs: &[first],
        next: Some(P::new(0, 130, 800, 100)),
        pill: Some(P::new(696, 92, 100, 22)),
        words: 100,
    };
    let mut c = Checks::new(1., Flow::default());
    c.tabs(v);
    assert!(c.lines.is_empty());
    for (name, wrong) in [
        ("spacing", Version { next: None, ..v }),
        ("first tab", Version { tabs: &[], ..v }),
        (
            "order",
            Version {
                tabs: &[first, first],
                ..v
            },
        ),
        ("missing", Version { pill: None, ..v }),
        ("cut", Version { words: 101, ..v }),
        ("outside", Version { row: first, ..v }),
        ("end inset", Version { hero: first, ..v }),
        (
            "covers",
            Version {
                pill: Some(first),
                ..v
            },
        ),
        (
            "centre",
            Version {
                pill: Some(P::new(696, 86, 100, 22)),
                ..v
            },
        ),
    ] {
        bad(name, |c| c.tabs(wrong));
    }
}
#[test]
fn overview() {
    // WindowAudit.cs 536, 552, 566-634, 756. DashboardPages.cs 143.
    let card = |row, h| CardRow {
        row,
        face: P::new(0, 100 * row as i32, 100, h),
        need: 100,
    };
    let face = |h| P::new(0, 0, 200, h);
    let a = card(0, 100);
    bad("no grid", |c| c.overview(face(100), &[], true));
    for (name, h) in [
        ("too short", 99),
        ("floats", 128),
        ("padding", 104),
        ("unused", 96),
    ] {
        bad(name, |c| c.overview(face(100), &[card(0, h)], true));
    }
    bad("opening band", |c| {
        c.overview(face(164), &[card(0, 124)], true)
    });
    bad("unused", |c| c.overview(face(130), &[card(0, 124)], false));
    bad("unequal cards", |c| {
        c.overview(face(101), &[a, card(0, 101)], true)
    });
    bad("unequal rows", |c| {
        c.overview(face(102 + 100), &[a, card(1, 102)], true)
    });
    bad("shortest", |c| c.shortest(100, 100, 99));
    bad("state moved", |c| c.stable(face(100), face(101)));
}
#[test]
fn text_and_controls() {
    // WindowAudit.cs 1319, 1341, 1437, 1468, 1489, 1609, 1872, 2091.
    let card = P::new(0, 0, 240, 100);
    let b = P::new(0, 66, 112, 34);
    let caption = Column { at: b, heading: 98 };
    bad("corner", |c| c.pin(card, b, Side::End, 0, &[]));
    bad("covers words", |c| c.pin(card, b, Side::Start, 8, &[b]));
    bad("gap", |c| {
        c.pin(card, b, Side::Start, 8, &[P::new(118, 48, 12, 12)])
    });
    bad("off card", |c| c.list(b, None, &[caption]));
    bad("sideways", |c| c.list(b, Some(card), &[caption, caption]));
    bad("heading", |c| {
        c.list(
            b,
            Some(card),
            &[Column {
                heading: 99,
                ..caption
            }],
        )
    });
    bad("reading order", |c| {
        c.list(card, Some(card), &[caption, caption])
    });
    bad("height", |c| c.combo(b, 35, 112));
    bad("choice", |c| c.combo(b, 34, 113));
    bad("sideways", |c| c.page(card, (241, 100), true));
    bad("vertical", |c| c.page(card, (240, 101), false));
    bad("empty flow", |c| c.flow(100, 98));
    bad("line clipped", |c| c.single_line(b, (110, 35)));
    bad("not mirrored", |c| c.mirror(240, &[], &[]));
    bad("count", |c| c.mirror(240, &[("one", b)], &[]));
    bad("missing", |c| c.mirror(240, &[("one", b)], &[("two", b)]));
    bad("wrong mirror", |c| {
        c.mirror(240, &[("one", b)], &[("one", b)])
    });
    let mut c = Checks::new(1., Flow::RightToLeft);
    c.mirror(240, &[("one", b)], &[("one", P::new(128, 66, 112, 34))]);
    c.pin(card, b, Side::End, 0, &[]);
    assert!(c.lines.is_empty());
}

fn build<'a>(
    setter: &'a Typesetter,
    skin: &Skin,
    flow: Flow,
    scale: f32,
    lang: &str,
) -> (Dialog, Measuring<'a>) {
    let m = Measuring {
        measure: setter,
        scale,
        text: TextSize::default(),
    };
    let word = |key| car_words::l10n::text(key, lang, &[]).unwrap();
    let prompt = Prompt {
        title: &word("action.close"),
        body: &word("status.loading"),
        close: &word("action.close"),
        answer: Answer::Question {
            accept: &word("action.start"),
            cancel: &word("action.cancel"),
            weight: crate::controls::button::Weight::Primary,
            start_on_cancel: false,
        },
    };
    (
        Dialog::build(prompt, setter, m, flow, skin.theme()).unwrap(),
        m,
    )
}
#[test]
fn catalogs() {
    let begin = std::time::Instant::now();
    let drawing = Drawing::new().unwrap();
    let skin = Skin::new(&drawing, Theme::new(Appearance::Light, Design::Soft, None));
    let clock = Clock::new(Motion::Nothing);
    let mut count = 0;
    for &lang in car_words::l10n::LOCALES {
        let flow = Flow::of(lang);
        let reading = if flow == Flow::RightToLeft {
            Reading::RightToLeft
        } else {
            Reading::LeftToRight
        };
        let setter = Typesetter::new(&drawing, lang, reading);
        for scale in [1., 1.25, 1.5, 2., 2.5] {
            let (mut d, m) = build(&setter, &skin, flow, scale, lang);
            let mut checks = Checks::new(scale, flow);
            checks.lines = audit(lang, &d.tree, &skin, m, flow);
            checks.dialog(&d, &setter, m.text);
            for shift in [false, true] {
                let mut visited = vec![d.focus.unwrap()];
                for _ in 0..d.stops().len() {
                    d.key(
                        &clock,
                        Stroke {
                            code: 9,
                            down: true,
                            again: false,
                            held: Held {
                                shift,
                                ..Held::default()
                            },
                        },
                    );
                    visited.push(d.focus.unwrap());
                }
                checks.walk(&d.tree, &visited, shift);
            }
            assert!(
                checks.lines.is_empty(),
                "{lang} {scale} {:?} {}",
                checks.lines,
                record(lang, &d.tree)
            );
            count += 1;
        }
    }
    assert!(count >= 22 * 5);
    eprintln!(
        "{count} dialog builds, audits and keyboard walks in {:?}",
        begin.elapsed()
    );
}
#[test]
fn title_card_and_walk() {
    let drawing = Drawing::new().unwrap();
    let skin = Skin::new(&drawing, Theme::new(Appearance::Light, Design::Soft, None));
    let setter = Typesetter::new(&drawing, "en", Reading::LeftToRight);
    let (mut d, m) = build(&setter, &skin, Flow::default(), 1., "en");
    bad("tab walk", |c| c.walk(&d.tree, &[d.focus.unwrap()], false));
    d.room.width += 5;
    bad("strip", |c| c.dialog(&d, &setter, m.text));
    d.room.width -= 5;
    std::mem::swap(&mut d.title, &mut d.close);
    for line in ["inset", "crowds", "size", "buried", "unbalanced"] {
        bad(line, |c| c.dialog(&d, &setter, m.text));
    }
    d.title = d.strip;
    bad("missing title", |c| c.dialog(&d, &setter, m.text));
    d.strip = d.card;
    d.card = d.body;
    for line in ["one card", "margins", "outside foot", "above foot"] {
        bad(line, |c| c.dialog(&d, &setter, m.text));
    }
}
