use car_platform::{network, paths};

#[test]
#[ignore = "bug hunt: PLAT-8"]
fn a_settings_replacement_can_commit_in_a_long_home() {
    use std::fs;

    let dir = std::env::temp_dir().join(format!("car-v0629-hunt-plat-save-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let folder = dir
        .join("a".repeat(120))
        .join("b".repeat(120))
        .join("config");
    fs::create_dir_all(&folder).unwrap();
    let old = folder.join("settings.json");
    let new = folder.join("settings-abcdefgh.json.tmp");
    fs::write(&old, "{}").unwrap();
    let changes = br#"{"observe_only":true}"#;
    fs::write(&new, changes).unwrap();
    let result = car_platform::files::replace(&new, &old);
    let saved = fs::read(&old).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(result.is_ok(), "replace returned {result:?}");
    assert_eq!(saved, changes);
}

#[test]
#[ignore = "bug hunt: PLAT-7"]
fn a_long_name_still_identifies_the_same_file() {
    use car_platform::files::file_identity;
    use std::fs;

    let dir = std::env::temp_dir().join(format!("car-v0629-hunt-plat-id-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let short = dir.join("example.log");
    let deep = dir.join("가".repeat(120)).join("b".repeat(120));
    fs::create_dir_all(&deep).unwrap();
    let long = deep.join("example.log");
    fs::write(&short, b"data").unwrap();
    let before = file_identity(&short).unwrap();
    fs::rename(&short, &long).unwrap();
    let readable = fs::read(&long).unwrap();
    let after = file_identity(&long);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(readable, b"data");
    assert_eq!(after, Some(before));
}

#[test]
#[ignore = "bug hunt: PLAT-4"]
fn reinstall_restores_the_protocol_marker_when_the_command_survives() {
    use car_platform::registry::{FakeRegistry, KEY_READ, Open, Root, TYPE_SZ, Value};
    use car_platform::startup::{PROTOCOL_COMMAND_KEY, PROTOCOL_KEY, install_protocol};

    let registry = FakeRegistry::new();
    let command = r#"example.exe "%1""#;
    registry.seed(
        Root::CurrentUser,
        PROTOCOL_COMMAND_KEY,
        &[("", Value::Str(command.into()), TYPE_SZ)],
    );
    install_protocol(&registry, command).unwrap();
    let key = Open::read(&registry, Root::CurrentUser, PROTOCOL_KEY, KEY_READ).unwrap();
    assert_eq!(
        key.query("URL Protocol"),
        Ok((Value::Str(String::new()), TYPE_SZ))
    );
}

#[test]
#[ignore = "bug hunt: PLAT-1"]
fn each_address_lookup_releases_its_winsock_reference() {
    use windows::Win32::Networking::WinSock::{SOCKET_ERROR, WSACleanup};

    // Dedicated integration-test process. The other tests in this binary use no sockets.
    // SAFETY: the initial call checks the process has no outstanding Winsock startup.
    assert_eq!(unsafe { WSACleanup() }, SOCKET_ERROR);
    for _ in 0..3 {
        assert_eq!(
            network::ipv4_addresses("127.0.0.1"),
            Some(vec![[127, 0, 0, 1]])
        );
    }
    // SAFETY: no socket is open and each lookup has returned. Count only our three possible debts.
    let outstanding = (0..3).take_while(|_| unsafe { WSACleanup() } == 0).count();
    assert_eq!(outstanding, 0);
}

#[test]
#[ignore = "bug hunt: PLAT-2"]
fn an_extended_unc_parent_stops_at_the_share() {
    // Lexical only. Never ask Windows for a network file.
    assert_eq!(
        paths::normpath(r"\\?\UNC\server\share\..\other"),
        r"\\?\UNC\server\share\other"
    );
}
