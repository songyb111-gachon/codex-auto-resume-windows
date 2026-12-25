//! --setup-progress opens only the progress page. The bootstrap remains
//! the installer and sends an explicit end record over standard input.
use crate::{Flow, carrier, lines, live, look, window::Window};
use std::{
    io::{self, BufRead},
    path::Path,
};

fn relay(reader: impl BufRead, from: &str, to: &str, mut hear: impl FnMut(&str)) -> i32 {
    let mut first = true;
    let stream = reader.split(b'\n').map(|part| {
        part.map(|bytes| {
            let s = String::from_utf8_lossy(&bytes);
            let s = if std::mem::take(&mut first) {
                s.trim_start_matches('\u{feff}')
            } else {
                &s
            };
            s.trim_end_matches('\r').to_string()
        })
    });
    let ended = lines::relay(stream, &mut hear);
    hear(&lines::handover_line(from, to, ended));
    ended
}
pub fn run(kind: &str) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return 1;
    };
    let Some(dir) = exe.parent() else { return 1 };
    let home = carrier::home();
    let Some(flow) = flow(dir, &home, kind) else {
        return 1;
    };
    let words = look::Look::read(&home).words(false);
    live::present(Window::new(flow, words), None, |f, updates| {
        relay(io::stdin().lock(), &f.facts.from, &f.facts.version, |s| {
            updates.line(s)
        })
    })
    .map_or(1, |end| end.code.unwrap_or(0))
}
fn flow(dir: &Path, home: &Path, kind: &str) -> Option<Flow> {
    let app = dir.join("app");
    Flow::handover(
        look::installed(home, look::edition(&app), look::version(&app)),
        kind,
    )
}

#[test]
fn explicit_end_missing_end_and_malformed_end() {
    for (input, code) in [
        ("line\r\ncodex-auto-resume-setup: ended 19\r\nignored", 19),
        ("line\n", 1),
        ("line\ncodex-auto-resume-setup: ended bad", 1),
    ] {
        let mut heard = Vec::new();
        assert_eq!(
            relay(input.as_bytes(), "", "1", |s| heard.push(s.to_owned())),
            code
        );
        assert_eq!(
            heard,
            vec!["line".to_owned(), format!("update: handover - 1 {code}")]
        );
    }
}
#[test]
fn the_installation_there_is_named_even_where_a_removal_was_interrupted() {
    use crate::{Edition, Mode};
    let dir = crate::folder::Folder::fresh(
        &std::env::temp_dir(),
        &format!(
            "car-v0629-hand-{}",
            car_platform::random::token_hex(8).unwrap()
        ),
    )
    .unwrap();
    let (home, payload) = (dir.path.join("home"), dir.path.join("payload"));
    for (root, version) in [(&home, "0.6.26"), (&payload, "0.6.29")] {
        let plugin = root.join("app/.codex-plugin");
        std::fs::create_dir_all(&plugin).unwrap();
        let text = format!(r#"{{"version":"{version}"}}"#);
        std::fs::write(plugin.join("plugin.json"), text).unwrap();
    }
    std::fs::write(home.join(".codex-auto-resume-removing"), "").unwrap();
    for (kind, another) in [("update", false), ("another", true), ("install", true)] {
        let f = flow(&payload, &home, kind).unwrap();
        assert_eq!((f.mode, f.another, f.relay), (Mode::Update, another, true));
        assert_eq!(
            (f.facts.from.as_str(), f.facts.version.as_str()),
            ("0.6.26", "0.6.29")
        );
        assert_eq!(f.facts.installed, Some(Edition::Standard));
    }
    assert!(flow(&payload, &home, "later").is_none());
    std::fs::remove_dir_all(home.join("app")).unwrap();
    let f = flow(&payload, &home, "install").unwrap();
    assert!(f.facts.from.is_empty() && f.facts.installed.is_none());
}
