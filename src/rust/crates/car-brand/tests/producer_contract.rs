use car_brand::{brighten, css, days, make_brand, scale, shape, tray_motion};

#[test]
fn ordinary_answers_keep_their_format() {
    assert_eq!(brighten("#010305", 0.5).as_deref(), Ok("#010203"));
    assert_eq!(css::css_ease(), "cubic-bezier(0.33, 1, 0.68, 1)");
    assert_eq!(
        tray_motion::icon_frame(Some("idle"), 0.0, true, 0),
        Ok((0, 23))
    );
}

#[test]
fn ordered_refusals_keep_their_words() {
    assert_eq!(
        [
            brighten("invalid", f64::INFINITY).err(),
            brighten("#000101", f64::INFINITY).err(),
            brighten("#010001", f64::INFINITY).err(),
            css::css_elevation(Some("invalid")).err(),
            scale::padding("invalid").err(),
            shape::design_smoothing(Some("invalid")).err(),
            days::path_points("1 2", 1).err(),
            days::path_points("M 1", 1).err(),
            days::scene_text("invalid").err(),
            make_brand::mark_compose(&[1], 1, 0, [0; 3]).err(),
            tray_motion::icon_level_colour([0; 3], f64::NAN).err(),
            tray_motion::icon_level_colour([0; 3], f64::INFINITY).err(),
            tray_motion::breath_level(0.0, -0.0).err(),
            tray_motion::icon_frame(Some("failed"), 0.0, false, 0).err(),
        ],
        [
            Some("ValueError"),
            Some("ValueError"),
            Some("OverflowError"),
            Some("ValueError"),
            Some("KeyError"),
            Some("ValueError"),
            Some("AttributeError"),
            Some("IndexError"),
            Some("KeyError"),
            Some("IndexError"),
            Some("ValueError"),
            Some("OverflowError"),
            Some("ZeroDivisionError"),
            Some("ZeroDivisionError"),
        ]
    );
}
