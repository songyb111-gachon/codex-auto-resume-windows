use super::*;

#[test]
fn an_archive_publishes_the_edition_that_set_up_the_home() {
    let _one = held();
    let place = guards("installed-edition");
    let home = laid_out(&place, "changed");
    fs::write(home.join(".owned-by-codex-auto-resume"), "ours").unwrap();
    let host = Knobs::new();
    let here = archive(&host, &home);
    pending(&home, "advanced running on 1.1.0");
    let answer = asked(
        &here,
        &[
            "setup",
            "--keep-state",
            "--edition-from",
            "advanced",
            "--no-startup",
        ],
    );
    assert!(matches!(answer.0, 0 | 2), "{answer:?}");
    let record = fs::read_to_string(home.join(RECORD)).unwrap();
    assert!(record.starts_with("standard running off "), "{record}");
}

#[test]
fn a_pause_and_disabled_sign_in_survive_setup_after_publication() {
    let _one = held();
    let place = guards("installed-pause");
    let home = laid_out(&place, "paused");
    fs::write(home.join(".owned-by-codex-auto-resume"), "ours").unwrap();
    let host = Knobs::new();
    let here = archive(&host, &home);
    pending(&home, "first stopped-new on ");
    assert!(matches!(asked(&here, &["setup"]).0, 0 | 2));
    assert_eq!(asked(&here, &["disable"]).0, 0);
    car_platform::startup::uninstall(&registry()).unwrap();
    assert!(matches!(asked(&here, &["setup", "--keep-state"]).0, 0 | 2));
    assert!(
        asked(&here, &["--home", &home.to_string_lossy(), "install"])
            .1
            .contains("auto-resume is disabled")
    );
    assert!(
        car_platform::startup::current_value(&registry())
            .unwrap()
            .is_none()
    );
}
