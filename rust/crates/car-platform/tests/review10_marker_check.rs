//! Seat review10: whether the marker command tests/realworld_guard.rs (seat coreport2) uses to prove "the program ran
//! under the guard" can leave its marker at all. Here NO launch guard is set: a command that cannot leave its file even
//! unguarded makes `assert!(!marker.exists())` true whatever the guard does. The second half is the same start with the
//! command split into plain words (no quote for list2cmdline to escape), as the control.

use car_platform::spawn::{Spawn, SystemStarter};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[test]
fn the_guard_test_s_marker_command_leaves_its_file_when_nothing_refuses_it() {
    let folder =
        std::env::temp_dir().join(format!("car-v0627-review10-marker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // SAFETY: this file's one test.
    unsafe {
        std::env::remove_var(car_platform::realworld::NO_REAL_LAUNCH);
        std::env::set_var("CAR_NO_REAL_ENGINE", "1");
    }
    let comspec =
        std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());

    // realworld_guard.rs's own construction, byte for byte.
    let quoted = folder.join("quoted.txt");
    let argv = vec![
        comspec.clone(),
        "/c".to_owned(),
        format!("type nul > \"{}\"", quoted.display()),
    ];
    let line = car_platform::cmdline::list2cmdline(&argv);
    let pid = SystemStarter
        .start_inheriting_nothing(&Spawn::new(argv).with_flags(CREATE_NO_WINDOW), false)
        .expect("started");

    // The same command as plain words.
    let plain = folder.join("plain.txt");
    let words = vec![
        comspec,
        "/c".to_owned(),
        "type".to_owned(),
        "nul".to_owned(),
        ">".to_owned(),
        plain.display().to_string(),
    ];
    let _ = SystemStarter
        .start_inheriting_nothing(&Spawn::new(words).with_flags(CREATE_NO_WINDOW), false)
        .expect("started");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let (left_quoted, left_plain) = (quoted.exists(), plain.exists());
    let _ = std::fs::remove_dir_all(&folder);
    eprintln!("pid {pid}; command line {line}");
    eprintln!("quoted marker left: {left_quoted}; plain marker left: {left_plain}");
    assert!(
        left_quoted,
        "realworld_guard.rs's marker command leaves no file even with no guard set: its 'the program ran under the \
         guard' assertion cannot fail (plain words left one: {left_plain}); command line {line}"
    );
}
