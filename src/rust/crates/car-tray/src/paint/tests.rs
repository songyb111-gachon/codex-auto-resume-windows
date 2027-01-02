use super::*;
use std::time::Duration;

fn plan() -> Plan {
    Plan {
        size: [600, 800],
        scale: 1.,
        rtl: false,
        card: [0, 0, 600, 800],
        items: vec![],
        targets: vec![],
    }
}

#[test]
fn retained_picture_survives_repaint_resize_and_loss() {
    let clock = Clock::at_moment(Duration::ZERO);
    for appearance in [Appearance::Dark, Appearance::Light] {
        let c = Canvas::fixed("en", appearance, Design::Soft, 1., "", None).unwrap();
        let mut plan = plan();
        plan.size = [33, 21];
        let mut first = c
            .paint(&plan, &clock, |p| {
                p.painter.clear(Colour::rgb(30, 90, 180));
            })
            .unwrap();
        let original = [180, 90, 30, 255].repeat(33 * 21);
        assert_eq!(first.bytes(), original);
        let target = c.target.take().unwrap();
        assert!(target.matches(&c.drawing, (33, 21), 1.));
        assert!(!target.matches(&Drawing::new().unwrap(), (33, 21), 1.));
        c.target.set(Some(target));
        for (size, scale) in [([33, 21], 1.), ([33, 21], 2.), ([21, 33], 2.)] {
            plan.size = size;
            plan.scale = scale;
            let draw = |p: &Paint<'_, '_>| {
                p.painter
                    .fill(Rect::new(1., 2., 4., 5.), Colour::rgb(20, 40, 60).at(0.5));
            };
            let mut next = c.paint(&plan, &clock, draw).unwrap();
            let fresh = Canvas::fixed("en", appearance, Design::Soft, 1., "", None).unwrap();
            let mut expected = fresh.paint(&plan, &clock, draw).unwrap();
            assert_eq!(next.bytes(), expected.bytes());
            assert_eq!(first.bytes(), original);
        }
        let loss = DrawError {
            step: "EndDraw",
            code: 0x8899000c_u32 as i32,
        };
        assert!(loss.is_loss());
        assert_eq!(
            c.paint(&plan, &clock, |p| {
                p.painter.clear(Colour::rgb(1, 2, 3));
                p.painter.fail(loss);
            })
            .err(),
            Some(loss)
        );
        assert!(c.target.take().is_none());
        assert_eq!(first.bytes(), original);
        assert_eq!(
            c.paint(&plan, &clock, |_| {}).unwrap().bytes(),
            [0; 33 * 21 * 4]
        );
    }
}
