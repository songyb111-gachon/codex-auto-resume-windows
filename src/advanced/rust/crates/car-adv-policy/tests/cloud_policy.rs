use car_adv_machine::vocabulary::Measurement;
use car_adv_policy::{arming, cloud, measured, registry, statement::Catalogs};
use car_policy::plug::Point;

#[test]
fn cloud_waits_outside_the_dashboard_and_tick() {
    for installed in [false, true] {
        let product = registry::product(installed).unwrap();
        assert!(product.get(cloud::ID).is_none());
        assert!(registry::shown(&product).iter().all(|d| d.id != cloud::ID));
        assert!(product.at(Point::Tick).iter().all(|d| d.id != cloud::ID));
    }
    let def = cloud::definition();
    assert_eq!(registry::problems(&def), Vec::<String>::new());
    assert_eq!(def.measurements, [Measurement::Mcloud]);
    assert!(registry::product_waiting().contains(&(def.clone(), vec![Measurement::Mcloud])));
    assert!(!matches!(
        measured::table().get(&Measurement::Mcloud),
        Some((car_adv_machine::vocabulary::Verdict::Pass, _))
    ));
    assert!(!def.resends && !arming::offers_send_again(&def, &[Point::Tick, Point::Sender]));
}

#[test]
fn switch_is_complete_in_every_language() {
    let def = &cloud::definition();
    let catalogs = Catalogs::new(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../src/codex_auto_resume_advanced/locales"
        ),
        Box::new(|| "en".into()),
    );
    assert_eq!(catalogs.missing(def).unwrap(), vec![]);
    for locale in car_words::l10n::LOCALES {
        let words = catalogs.own(locale).unwrap().unwrap();
        assert!(!words["name.cloud_continue"].is_empty());
        for standard in &def.departs_from {
            assert!(
                words["statement.cloud_continue.departs"]
                    .split([',', ' ', '\n'])
                    .any(|s| s == standard)
            );
        }
    }
}

#[test]
fn the_switch_says_what_it_cannot_know_and_what_codex_refuses() {
    let catalogs = Catalogs::new(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../src/codex_auto_resume_advanced/locales"
        ),
        Box::new(|| "en".into()),
    );
    let field = |locale: &str, name: &str| {
        let words = catalogs.own(locale).unwrap().unwrap();
        words[&*format!("statement.{}.{name}", cloud::ID)].to_string()
    };
    for (name, said) in [
        ("does", "doesn't ask you first"),
        ("does", "goes by the time alone"),
        ("does", "already finished gets the message too"),
        ("departs", "six settings"),
        ("departs", "without them"),
        ("risks", "on two PCs, both may send"),
        ("risks", "stopped yourself, may get the message"),
        ("risks", "isn't sent again"),
        ("stop", "can't be taken back"),
    ] {
        assert!(field("en", name).contains(said), "{name}: {said}");
    }
    assert_eq!(cloud::NOT_CARRIED.len(), 6);
    for locale in car_words::l10n::LOCALES {
        // What it does, how it tells, how it looks. What it says of the settings. What may happen, and twice.
        for (name, parts) in [("does", 3), ("departs", 2), ("risks", 2), ("stop", 1)] {
            let text = field(locale, name);
            assert_eq!(text.split("\n\n").count(), parts, "{locale} {name}");
            assert!(text.contains("Codex"), "{locale} {name}");
            // Neither a setting's own spelling nor a version is for a person to read.
            for raw in ["otel", "analytics.", "chatgpt.com", "0.6."] {
                assert!(!text.contains(raw), "{locale} {name} {raw}");
            }
        }
        assert!(field(locale, "departs").contains("ChatGPT"), "{locale}");
    }
}
