//! The MCP launcher relay starts the core as gui/McpLauncher.cs's `Process.Start` did at v0.6.26: .NET hands the child
//! every inheritable handle of the launcher (`bInheritHandles` TRUE, no list), so the core held what the launcher held -
//! Codex's pipes to the launcher among them. Seat spawnfix2 keeps that (THE PORT RULE; the review of seat spawnfix,
//! MINOR 1): the relay's own start (`launcher::spawn_for`) hands the child an inheritable marker of this process, where
//! Popen's start of the same program does not.
//!
//! The child is this binary again in its `helper` role (an ignored test run by name, the role in a `car-role=` argument);
//! what it says comes after `MARK`.

use std::io::{Read, Write};
use std::time::Duration;

use car_platform::spawn::marker::{Marker, mark_inherited};
use car_platform::spawn::{Spawn, Stream, SystemStarter};

const MARK: &str = "\u{1}car-relay\u{1}";

fn argument(name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    std::env::args().find_map(|each| each.strip_prefix(&prefix).map(str::to_owned))
}

/// The child: whether the value it is given is a handle here (the parent's marker, which it then sets).
#[test]
#[ignore = "the child the proof starts, never a test of its own"]
fn helper() {
    if argument("car-role").as_deref() != Some("marker") {
        return;
    }
    let value: usize = argument("car-marker").unwrap().parse().unwrap();
    let found = mark_inherited(value);
    let mut out = std::io::stdout().lock();
    write!(
        out,
        "{MARK}{}{MARK}",
        if found { "inherited" } else { "not inherited" }
    )
    .unwrap();
    out.flush().unwrap();
}

fn said(spawn: &Spawn) -> String {
    let mut child = SystemStarter.start_listed(spawn).unwrap();
    drop(child.stdin.take());
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let status = child.wait_timeout(Duration::from_secs(60)).unwrap();
    if status.is_none() {
        let _ = child.kill();
    }
    let text = reader.join().unwrap();
    let at = text
        .find(MARK)
        .unwrap_or_else(|| panic!("no mark in {text:?}"));
    let rest = &text[at + MARK.len()..];
    rest[..rest.find(MARK).unwrap_or(rest.len())].to_owned()
}

#[test]
fn the_relay_hands_the_core_every_inheritable_handle_as_process_start_did() {
    let marker = Marker::new().unwrap();
    let argv: Vec<String> = vec![
        std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        "--ignored".into(),
        "--exact".into(),
        "helper".into(),
        "--quiet".into(),
        "car-role=marker".into(),
        format!("car-marker={}", marker.value()),
    ];
    let home = std::env::temp_dir();
    let relay = car_bin::launcher::spawn_for(argv.clone(), &home.to_string_lossy());
    assert!(relay.every_handle_inherited());
    assert_eq!(said(&relay), "inherited");
    assert!(marker.is_set(), "the core set the launcher's marker");

    // The control: the same program through Popen's start (the handle list) holds nothing of the launcher's.
    let marker = Marker::new().unwrap();
    let mut argv = argv;
    *argv.last_mut().unwrap() = format!("car-marker={}", marker.value());
    let popen = Spawn::new(argv).with_streams(Stream::Piped, Stream::Piped, Stream::Piped);
    assert_eq!(said(&popen), "not inherited");
    assert!(!marker.is_set());
}
