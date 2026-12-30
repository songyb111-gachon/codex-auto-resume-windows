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
