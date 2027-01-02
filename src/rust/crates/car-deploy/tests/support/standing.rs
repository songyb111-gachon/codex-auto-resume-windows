use super::*;

#[test]
fn the_next_update_stays_in_the_edition_that_committed() {
    let s = recover::interrupt(false, "exit");
    fs::write(
        mapped(&s, "home", records::PENDING),
        "standard running off 1.2.0",
    )
    .unwrap();
    let mut next = Case {
        goes_on: true,
        recover: true,
        running: 1,
        problem: "later",
        ..Default::default()
    };
    let result = next.run_install(&s, &[], false);
    assert!(result.is_ok(), "{result:?} {:?}", next.lines);
    assert!(
        next.calls
            .iter()
            .all(|role| !matches!(role, Role::Setup { from: Some(_), .. }))
    );
    assert_eq!(fs::read(mapped(&s, "home", MANIFEST)).unwrap(), NEW);
}

#[test]
fn a_repair_without_the_sign_in_question_keeps_off_after_acceptance() {
    for phase in [Phase::SetupAccepted, Phase::Committing, Phase::Checking] {
        let s = seed(true);
        answers::cut(
            &s,
            &mut scenario(true),
            &["-SkipStartup"],
            phase,
            Checkpoint::Completed,
        );
        fs::write(
            mapped(&s, "home", records::PENDING),
            "standard running off 1.2.0",
        )
        .unwrap();
        let mut next = Case {
            goes_on: true,
            recover: true,
            answered: false,
            running: 1,
            problem: "later",
            ..Default::default()
        };
        next.run_install(&s, &[], false).unwrap();
        assert!(
            !next.calls.iter().any(|role| matches!(
                role,
                Role::Setup { keep: false, .. }
                    | Role::Setup {
                        skip_startup: false,
                        ..
                    }
            )),
            "{phase:?} {:?}",
            next.calls
        );
        assert_eq!(fs::read(s.path("disabled")).unwrap(), [1]);
    }
}

#[test]
fn only_an_uncommitted_first_setup_can_enable_recovery_again() {
    for committed in [true, false] {
        let s = recover::interrupt(true, "exit");
        if committed {
            fs::write(
                mapped(&s, "home", records::PENDING),
                "standard running on 1.2.0",
            )
            .unwrap();
            s.put("disabled", [1]);
        }
        let mut next = Case {
            goes_on: true,
            recover: true,
            running: 1,
            problem: "later",
            ..Default::default()
        };
        next.run_install(&s, &[], false).unwrap();
        let fresh = next
            .calls
            .iter()
            .any(|role| matches!(role, Role::Setup { keep: false, .. }));
        assert_eq!(fresh, !committed, "{:?}", next.calls);
        if committed {
            assert_eq!(fs::read(s.path("disabled")).unwrap(), [1]);
        }
        assert!(!mapped(&s, "home", PHASE).exists());
    }
}
