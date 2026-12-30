use car_adv_machine::vocabulary::{ArmingState, ArmingWarning, OffReason};
use car_adv_policy::{arming, policy, registry, seam::ArmRow, statement::Catalogs};
use car_machine::json::Value;
use car_policy::plug::Point;

#[test]
fn product_only_and_off_until_armed() {
    let id = "cloud_continue";
    assert!(registry::shipped(false).unwrap().get(id).is_none());
    let registry = registry::product(false).unwrap();
    let def = registry.get(id).expect("Cloud route");
    assert_eq!(registry::problems(def), Vec::<String>::new());
    assert_eq!(def.revision, 1);
    assert!(!def.resends && !arming::offers_send_again(def, &[Point::Tick, Point::Sender]));
    let row = ArmRow {
        state: ArmingState::Armed,
        since: Some(1.0),
        actor: None,
        reason: None,
        statement_revision: Some(1),
        engine_version: None,
        warnings: vec![ArmingWarning::CompatUnknown],
        keep_on: true,
        send_again: false,
    };
    let check = |row: Option<&ArmRow>, policy| {
        arming::standing(
            def,
            row,
            &policy,
            &Value::Null,
            &Default::default(),
            &Default::default(),
        )
    };
    let off = arming::Standing {
        state: ArmingState::Off,
        change: None,
        notice: None,
        held: None,
    };
    assert_eq!(check(None, policy::none()), off);
    assert_eq!(check(Some(&row), policy::strictest()), off);
    assert_eq!(
        check(Some(&row), policy::none()),
        arming::Standing {
            state: ArmingState::Armed,
            ..off
        }
    );
    let old = ArmRow {
        statement_revision: Some(0),
        keep_on: false,
        ..row
    };
    assert_eq!(
        check(Some(&old), policy::none()),
        arming::Standing {
            change: Some(OffReason::StatementChanged),
            ..off
        }
    );
}

#[test]
fn switch_is_complete_in_every_language() {
    let registry = registry::product(true).unwrap();
    let def = registry.get("cloud_continue").unwrap();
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
