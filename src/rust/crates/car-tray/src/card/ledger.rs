use super::*;
use crate::stage;
use car_ui::{clock::Motion, theme::Appearance};

fn notice() -> Value {
    decode(
        r#"{"title":"Example","view":{"product":"Example","status":"waiting","locale":"en","title":"Waiting","line":"Example","actions":[]}}"#,
    )
}
fn scene(plan: &Plan) -> bool {
    plan.items.iter().any(|v| text(v, "kind") == "scene")
}
#[test]
fn ledger_day_only_in_live_soft_surfaces() {
    stage::DAY.set((2026, 12, 25));
    let mut icon = stage::icon();
    let screen = Screen::read(&icon).unwrap();
    let vm = get(&notice(), "view").clone();
    for (design, hc, expected) in [
        ("soft", false, true),
        ("classic", false, false),
        ("soft", true, false),
    ] {
        stage::CONTRAST.set(hc);
        set(&mut icon.content.settings, "design", design);
        let (canvas, plan, _) = Card::prepare(&vm, screen, &icon, "").unwrap();
        assert_eq!(scene(&plan), expected, "{design} {hc}");
        let fixed = super::plan(&layout(&vm, 1., &canvas).unwrap()).unwrap();
        assert!(!scene(&fixed));
    }
}

#[test]
fn ledger_card_light_and_cut_shadow() {
    let icon = stage::icon();
    let clock = Clock::new(Motion::All);
    let mut card = Card::new(&notice(), Screen::read(&icon).unwrap(), &icon, 0.).unwrap();
    card.redraw(&clock).unwrap();
    let pic = card.picture.as_mut().unwrap();
    let layers = &mut pic.layers;
    let theme = card.canvas.skin.theme();
    assert_eq!(theme.appearance(), Appearance::Dark);
    let mut sample = |age, held| {
        let moving = pic
            .halo
            .draw(&mut layers.body, theme, Duration::from_millis(age), held);
        (moving, layers.body.bytes().to_vec())
    };
    let (moves, a) = sample(0, false);
    let (_, b) = sample(900, false);
    assert!(moves && a != b);
    let (moves, a) = sample(0, true);
    let (_, b) = sample(900, true);
    assert!(!moves && a == b);
    let (w, h) = layers.body.size();
    let pad = layers.pad;
    assert!(pad > 0);
    for alpha in [1., 0.35] {
        let frame = model::Frame {
            alpha,
            ..model::SETTLED
        };
        layers
            .compose(&card.canvas, &clock, &card.plan, frame)
            .unwrap();
        let (mut body, mut cut) = layers.split(1.).unwrap();
        let (stride, _) = cut.size();
        let shadow = cut.bytes();
        assert!(
            shadow
                .as_chunks::<4>()
                .0
                .iter()
                .take((stride * pad) as usize)
                .any(|p| p[3] > 0)
        );
        let joined = layers.joined.bytes();
        let mut count = 0;
        for (i, p) in body.bytes().as_chunks::<4>().0.iter().enumerate() {
            if p[3] != 255 {
                continue;
            }
            let (x, y) = (i as i32 % w, i as i32 / w);
            let index = (((y + pad) * stride + x + pad) * 4) as usize;
            assert_eq!(&shadow[index..index + 4], &[0; 4]);
            assert_eq!(&joined[index..index + 4], p);
            count += 1;
        }
        assert!(count > w * h / 2)
    }
}
#[test]
fn ledger_popup_lone_omits_just_the_shadow() {
    let canvas = Canvas::fixed("en", Appearance::Dark, Design::Soft, 1., "", None).unwrap();
    let clock = Clock::new(Motion::Nothing);
    let plan = Plan {
        scale: 1.,
        size: [220, 160],
        card: [40, 40, 180, 120],
        items: vec![],
        targets: vec![],
        rtl: false,
    };
    let render = |lone| {
        let frame = Frame {
            lone,
            ui: &Interaction::default(),
            motion: &MotionState::default(),
            scene_ms: 0.,
            sweep: None,
            locale: "en",
        };
        canvas
            .paint(&plan, &clock, |p| frame.paint(&canvas, &plan, p))
            .unwrap()
            .bytes()
            .to_vec()
    };
    let live = render(false);
    let still = render(true);
    let bounds = pixels(plan.card);
    let shadows = model::float_shadows(Some("dark"), Some("soft")).unwrap();
    let mut outer = canvas
        .paint(&plan, &clock, |p| {
            crate::layers::shade(&canvas, p, bounds, &shadows)
        })
        .unwrap();
    let mut visible = false;
    for (i, p) in outer.bytes().as_chunks::<4>().0.iter().enumerate() {
        let x = i % 220;
        let y = i / 220;
        let j = 4 * i;
        if !(39..=180).contains(&x) || !(39..=120).contains(&y) {
            assert_eq!(still[j + 3], 0);
            assert_eq!(&live[j..j + 4], p);
            visible |= p[3] > 0;
        } else if (50..170).contains(&x) && (50..110).contains(&y) {
            assert_eq!(&live[j..j + 4], &still[j..j + 4]);
        }
    }
    assert!(visible);
}
