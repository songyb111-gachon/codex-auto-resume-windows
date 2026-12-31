//! Independently compose each transcript from typed messages. The JSON supplies
//! expectations only. No message is looked up by its expected text.
use car_deploy::outcome::{Failure, Outcome, Success, Watcher};
use car_deploy::output::{
    Detail, Digest, Location, Message, Progress, Revision, Step, Stream, Version,
};
use car_deploy::request::{Edition, Refusal, Removal};
use car_machine::json::{Value, from_str};

const TODAY: &str = include_str!("../../../../../tests/data/installer_today.json");

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    let Value::Object(o) = v else {
        panic!("object expected")
    };
    o.iter().find(|(k, _)| k.as_str() == Some(key)).unwrap().1
}

fn check(name: &str, mut lines: Vec<Message<'_>>, end: Outcome<'static>) {
    lines.extend(end.last());
    compare(name, lines, end.code());
}

fn compare(name: &str, lines: Vec<Message<'_>>, exit: i32) {
    let data = from_str(TODAY).unwrap();
    let Value::Object(routes) = field(&data, "routes") else {
        panic!()
    };
    assert_eq!(routes.len(), 13);
    let route = field(field(&data, "routes"), name);
    let Value::Int(code) = field(route, "exit") else {
        panic!()
    };
    assert_eq!(code.as_i64(), Some(i64::from(exit)), "{name}");
    let actual: Vec<_> = lines.into_iter().map(Message::line).collect();
    for (key, stream) in [("stdout", Stream::Out), ("stderr", Stream::Error)] {
        let Value::Array(want) = field(route, key) else {
            panic!()
        };
        let want: String = want
            .iter()
            .map(|v| {
                let Value::Str(text) = v else { panic!() };
                format!("{}\r\n", text.as_str().unwrap())
            })
            .collect();
        let got: String = actual
            .iter()
            .filter(|l| l.stream == stream)
            .map(|l| l.wire())
            .collect();
        assert_eq!(
            got.as_bytes(),
            want.as_bytes(),
            "{name} {key}\n{got}\nexpected\n{want}"
        );
    }
}

fn start() -> Vec<Message<'static>> {
    use Message::*;
    vec![Blank, Title, Blank]
}

fn preflight(edition: Edition) -> Vec<Message<'static>> {
    let mut lines = start();
    lines.extend([Message::Target(edition), Message::Found]);
    lines
}

fn count(lines: &mut Vec<Message<'static>>, step: Step, total: i32) {
    let mut progress = Progress::default();
    lines.extend((1..=total).filter_map(|n| progress.count(true, step, n, total)));
}

#[test]
fn install_and_maintenance() {
    use Edition::*;
    use Message::*;
    for route in ["first", "silent", "repair", "update", "change"] {
        let fresh = matches!(route, "first" | "silent");
        let mut lines = preflight(if route == "change" {
            Advanced
        } else {
            Standard
        });
        if route == "change" {
            lines.extend([Blank, ToAdvanced, Replacing(Standard, Advanced)]);
        }
        lines.extend([if fresh { Installing } else { Updating }, CopyFiles]);
        if route == "update" {
            count(&mut lines, Step::Files, 10);
        }
        lines.extend([InPlace, Register]);
        if fresh {
            lines.push(Registered);
        }
        lines.extend([
            Setup,
            Engine(Detail("watcher: running")),
            Engine(Detail("state: <home>")),
        ]);
        if route == "update" {
            let mut p = Progress::default();
            for n in 1..=3 {
                if n == 3 {
                    lines.push(Registered);
                }
                lines.push(p.count(true, Step::Plugin, n, 3).unwrap());
            }
        } else if !fresh {
            lines.push(Registered);
        }
        lines.extend([Check, Engine(Detail("health check     : ok"))]);
        let result = match route {
            "first" | "silent" => Success::Fresh { confirmed: true },
            "repair" => Success::Existing(Revision::Repair, Watcher::Running),
            _ => Success::Existing(Revision::Update, Watcher::Running),
        };
        check(route, lines, Outcome::Installed(result, None));
    }
}

#[test]
fn both_removals() {
    use Message::*;
    for (route, mode) in [("keep", Removal::Keep), ("purge", Removal::Purge)] {
        let mut lines = start();
        lines.extend([
            Unregister,
            Engine(Detail("removed: login autostart value")),
            Engine(Detail("uninstalled")),
            AskPlugins,
            RemovePlugin,
            RemoveMarket,
            RemoveFiles,
        ]);
        if mode == Removal::Purge {
            count(&mut lines, Step::RemoveFiles, 10);
        }
        lines.push(RemoveEntry);
        check(
            route,
            lines,
            Outcome::Removed(mode, Location("<home>"), false),
        );
    }
}

#[test]
fn refusals() {
    use Edition::*;
    check(
        "refused",
        preflight(Advanced),
        Outcome::Refused(Refusal::Change(Advanced)),
    );
    check(
        "second",
        preflight(Standard),
        Outcome::Failed(Failure::Second(Location(r"<scratch>\profile\other"))),
    );
    check(
        "unreadable",
        preflight(Standard),
        Outcome::Failed(Failure::Unclaimed(Location("<home>"), &[])),
    );
    for (route, word) in [("quiet", "Quiet"), ("force", "Force")] {
        check(route, vec![], Outcome::Refused(Refusal::Parameter(word)));
    }
}

#[test]
fn forced_archive_handoff() {
    use Message::*;
    let expected = vec![
        Blank,
        Bootstrap,
        Blank,
        ToAdvanced,
        Target(Edition::Advanced),
        Archive(Location(r"<bootstrap>\advanced.zip")),
        Hash(Digest("<digest>")),
        NoDigest,
        ChecksOnly,
        Verified(Version("9.9.9")),
        Begin,
        Blank,
    ];
    compare("bootstrap -Force", expected, 0);
}

/// Every sentence that install.ps1 says today is in the catalogue as it says it. A sentence the script
/// does not say is listed here with the program that does, so a changed line cannot leave an old one behind.
#[test]
fn the_catalogue_says_what_the_script_says_today() {
    fn plain(source: &str) -> String {
        // Literals joined over several lines are one sentence. The quotes around a joined value stay.
        let text = source.replace("\r\n", "\n").replace("''", "'");
        let mut pieces = text.split("' +");
        let mut joined = pieces.next().unwrap().to_owned();
        for piece in pieces {
            match piece.trim_start().strip_prefix('\'') {
                Some(rest) => joined.push_str(rest),
                None => {
                    joined.push_str("' +");
                    joined.push_str(piece);
                }
            }
        }
        joined
    }
    let script = plain(include_str!(
        "../../../../../tests/data/last_script_installer.ps1"
    ));
    let bootstrap = plain(include_str!("../../../../../scripts/bootstrap.ps1"));
    // Windows PowerShell's own refusals of a parameter.
    let binder = "BindingId ExtraId AmbiguousId DuplicateId MissingId Binding Extra Ambiguous Duplicate MissingValue";
    // The core's answer, the setup program's window and its log.
    let others = "Second WindowClosed StillRunning Ended WindowFailed InstallerFailed WindowEnd";
    // Outcomes the script has no word for.
    let ours = "InstallArchiveAgain AccountsChanged MovedHome ContinueInstall";
    // The script puts these together from names it holds. The recorded routes above and the plugin's own
    // comparison run them.
    let composed = "ToAdvanced ToStandard ManualPlugin";
    let elsewhere: Vec<&str> = [binder, others, ours, composed]
        .iter()
        .flat_map(|names| names.split(' '))
        .collect();
    let catalogue = include_str!("../src/output.rs")
        .split("\ncatalog! {\n")
        .nth(1)
        .unwrap()
        .split("\n}\n")
        .next()
        .unwrap();
    let mut seen = 0;
    let mut stale = Vec::new();
    for line in catalogue.lines() {
        let Some((head, text)) = line.split_once(" => \"") else {
            continue;
        };
        let name = head.trim().split('(').next().unwrap();
        let text = text
            .strip_suffix("\",")
            .unwrap()
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
        seen += 1;
        if elsewhere.contains(&name) {
            continue;
        }
        // The script adds the mark and the indent of a step, a warning and a failure itself.
        let text = ["  [x]  ", "  [!]  ", "  [ok] ", "       ", "    ", "  "]
            .iter()
            .find_map(|mark| text.strip_prefix(mark))
            .unwrap_or(&text);
        let whole = text.split('{').enumerate().all(|(n, part)| {
            let part = if n == 0 {
                part
            } else {
                part.split_once('}').unwrap().1
            };
            script.contains(part) || bootstrap.contains(part)
        });
        if !whole {
            stale.push(name);
        }
    }
    assert!(seen > 250, "{seen}");
    assert_eq!(stale, Vec::<&str>::new());
}
