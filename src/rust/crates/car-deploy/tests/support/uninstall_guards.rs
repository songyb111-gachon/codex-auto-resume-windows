use super::*;

#[test]
fn a_zero_without_the_uninstall_answer_never_releases_the_runtime() {
    let mut f = fixture();
    f.mode = "empty-uninstall";
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[MARK, STATE, WINDOW, SCRIPT_PATH, CORE_PATH]);
    assert!(f.commands.is_empty());
}

#[test]
fn recheck_before_using_the_core_or_removing_a_registration() {
    for (phase, item) in [("Stop", CORE_PATH), ("RemoveEntry", SCRIPT_PATH)] {
        let mut f = fixture();
        let path = f.s.path(item);
        let saved = f.s.path("saved");
        let _observer = crate::points::observe(move |action, checkpoint| {
            if action == phase && checkpoint == "Intent" {
                fs::rename(&path, &saved).unwrap();
                fs::write(&path, b"replacement").unwrap();
            }
            Ok(())
        });
        assert_eq!(f.execute(&["-Uninstall"]), 1);
        f.stays(&[MARK, STATE, WINDOW, SCRIPT_PATH]);
        assert!(
            addremove::read(&f.reg, "standard").unwrap().is_some(),
            "{phase}"
        );
        if phase == "Stop" {
            assert_eq!(f.attempts, [Role::Verify]);
        }
        assert_eq!(fs::read(f.s.path(item)).unwrap(), b"replacement");
    }
}

#[test]
fn confirmation_is_rechecked_after_waiting_for_windows() {
    let mut f = fixture();
    let home = Folder::open(&f.s.path("home")).unwrap();
    let app = home.child_folder(Path::new("app")).unwrap();
    f.confirmation = Some(format!(
        "{}|{}|{}|standard|1.2.0|1|1",
        addremove::installation_id(home.path()).unwrap(),
        home.directory_id().unwrap().1,
        app.directory_id().unwrap().1
    ));
    drop(app);
    drop(home);
    let path = f.s.path(&format!(r"home\{MANIFEST}"));
    let _observer = crate::points::observe(move |action, checkpoint| {
        if action == "CheckHolders" && checkpoint == "Completed" {
            fs::write(&path, OLD).unwrap();
        }
        Ok(())
    });
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.stays(&[MARK, WINDOW, STATE, CORE_PATH]);
    assert_eq!(f.attempts, [Role::Verify]);
    assert!(f.said("installation changed"));
}

#[test]
fn a_completed_program_step_cannot_outlive_a_new_app() {
    let mut f = fixture();
    let path = f.s.path("home\\app");
    let _observer = crate::points::observe(move |action, checkpoint| {
        if action == "RemovePrograms" && checkpoint == "Completed" {
            fs::create_dir(&path).unwrap();
            fs::write(path.join("mine"), b"another").unwrap();
        }
        Ok(())
    });
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[r"home\app\mine", WINDOW, SCRIPT_PATH, MARK, NOTE]);
    assert!(addremove::read(&f.reg, "standard").unwrap().is_some());
}

#[test]
fn stale_or_wrongly_typed_data_paths_are_named_before_a_purge() {
    let mut f = fixture();
    let dir = f.s.path("home\\logs");
    fs::rename(&dir, f.s.path("saved")).unwrap();
    fs::write(&dir, b"mine").unwrap();
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    assert!(
        f.said(&dir.display().to_string()),
        "{:?}",
        f.transcript.lines
    );
    assert_eq!(fs::read(&dir).unwrap(), b"mine");
    f.stays(&[CORE_PATH, MARK, STATE]);
}

#[test]
fn a_failed_purge_also_names_foreign_files_it_keeps() {
    let mut f = fixture();
    let path = f.s.path(r"home\config\personal");
    fs::write(&path, b"mine").unwrap();
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(f.s.path(STATE))
        .unwrap();
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    assert!(f.said(&path.display().to_string()));
    assert!(f.said(&f.s.path(STATE).display().to_string()));
    assert!(!f.said("Removed, including"));
}

#[test]
fn a_blocker_does_not_leave_a_deploy_record_or_touch_staging_files() {
    let mut f = fixture();
    let stage = format!("{NOTE}.writing");
    f.s.put(&stage, b"old");
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(f.s.path(WINDOW))
        .unwrap();
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[&stage, CORE_PATH, MARK, WINDOW, STATE]);
    f.gone(&[NOTE, RECORD]);
    assert_eq!(f.attempts, [Role::Verify]);
}

#[test]
fn only_a_new_explicit_purge_can_upgrade_a_keep_retry() {
    let mut f = fixture();
    f.mode = "invalid";
    assert_eq!(f.execute(&["-Uninstall"]), 1);
    f.stays(&[NOTE, RECORD, STATE, MARK, CORE_PATH]);
    f.mode = "";
    assert_eq!(
        f.execute(&["-Uninstall", "-Purge"]),
        0,
        "{:?}",
        f.transcript.lines
    );
    assert_eq!(f.attempts.last(), Some(&Role::Uninstall(Removal::Purge)));
    f.gone(&["home"]);
}

#[test]
fn no_silent_transfer_of_purge_consent_or_plugin_choice() {
    let mut f = fixture();
    f.mode = "invalid";
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.mode = "";
    for switches in [
        &["-Uninstall"][..],
        &["-Uninstall", "-Purge", "-PluginName", "other"],
    ] {
        assert_eq!(f.execute(switches), 1);
        f.stays(&[NOTE, MARK, CORE_PATH, STATE]);
    }
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 0);
}

#[test]
fn a_disabled_choice_and_a_matching_dashboard_confirmation_survive() {
    let mut f = fixture();
    let root = Folder::open(&f.s.path("home")).unwrap();
    f.confirmation = Some(format!(
        "{}|{}|{}|standard|1.2.0|1|0",
        addremove::installation_id(root.path()).unwrap(),
        root.directory_id().unwrap().1,
        root.child_folder(Path::new("app"))
            .unwrap()
            .directory_id()
            .unwrap()
            .1
    ));
    drop(root);
    let sign = r"home\config\sign-in-left.txt";
    f.s.put(sign, b"off\r\n");
    assert_eq!(f.execute(&["-Uninstall"]), 0, "{:?}", f.transcript.lines);
    assert_eq!(fs::read(f.s.path(sign)).unwrap(), b"off\r\n");
}

#[test]
fn changing_a_marked_directory_before_purge_begins_cannot_transfer_approval() {
    let mut f = fixture();
    let old = f.s.path("home\\config");
    let saved = f.s.path("saved");
    let _observer = crate::points::observe(move |stage, checkpoint| {
        if stage == "PurgeRemainder" && checkpoint == "Intent" {
            fs::rename(&old, &saved).unwrap();
            fs::create_dir(&old).unwrap();
            fs::write(old.join(OWNER), b"").unwrap();
            fs::write(old.join("state.sqlite"), b"other").unwrap();
        }
        Ok(())
    });
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.stays(&[STATE, MARK, CORE_PATH]);
}

#[test]
fn a_kept_data_folder_is_not_a_program_tree() {
    let mut f = fixture();
    f.s.put(r"home\uninstall\personal.txt", "mine");
    f.s.put(r"home\other.old-20260101121314\file", "mine");
    f.s.put(r"home\app.old-2026010112131\file", "mine");
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 0);
    f.stays(&[
        r"home\uninstall\personal.txt",
        r"home\other.old-20260101121314\file",
        r"home\app.old-2026010112131\file",
    ]);
    assert!(f.said("personal.txt"));
}

#[test]
fn a_new_marker_cannot_authorize_a_purge_after_confirmation() {
    let mut f = fixture();
    let mark = f.s.path(r"home\config\.owned-by-codex-auto-resume");
    fs::remove_file(&mark).unwrap();
    let _observer = crate::points::observe(move |stage, checkpoint| {
        if stage == "PurgeRemainder" && checkpoint == "Intent" {
            fs::write(&mark, b"new").unwrap();
        }
        Ok(())
    });
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.stays(&[STATE, MARK, CORE_PATH, SCRIPT_PATH]);
}

#[test]
fn a_purge_stopped_by_the_core_names_the_remaining_data() {
    let mut f = fixture();
    f.mode = "held-by-core";
    f.s.put(r"home\config\personal.txt", "mine");
    assert_eq!(f.execute(&["-Uninstall", "-Purge"]), 1);
    f.stays(&[STATE, MARK, CORE_PATH, SCRIPT_PATH]);
    assert!(f.said(&f.s.path(STATE).display().to_string()));
    assert!(f.said("personal.txt"));
    assert!(!f.said("Removed, including"));
}
