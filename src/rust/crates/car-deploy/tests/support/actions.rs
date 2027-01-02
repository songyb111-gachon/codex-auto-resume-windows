use super::*;
use crate::event::{Event, Output};
use crate::outcome::Outcome;
use crate::plugin::{Plugin, Removed, Support};
use crate::request::Edition;

#[derive(Default)]
struct Lines(Vec<String>);
impl Output for Lines {
    fn emit(&mut self, e: Event) -> Answer<()> {
        if let Event::Line(l) = e {
            self.0.push(l.text)
        }
        Ok(())
    }
}
impl Lines {
    fn fail(&mut self, failure: crate::outcome::Failure<'_>) -> i32 {
        let outcome = Outcome::Failed(failure);
        for line in outcome.last() {
            self.0.push(line.line().text);
        }
        outcome.code()
    }
}
fn excerpt(start: &str, end: &str) -> String {
    let script = SCRIPT.replace("\r\n", "\n");
    let block = &script[script.find(start).unwrap_or_else(|| panic!("{start}"))..];
    block[..block.find(end).unwrap()].replace("exit 1", "throw 'failed'")
}
fn fixture() -> String {
    format!(
        r#"
{FAKE}
{}
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$InstallHome=$PSScriptRoot
$AppDir=Join-Path $InstallHome app
$PluginCacheRoot=$PSScriptRoot
$script:ProgressLines=$true
$edition='advanced'
$previousEdition='standard'
function Get-OwnedMcpProcess {{
    if ($case -eq 'retry') {{ return ,@([pscustomobject]@{{ProcessId=42}}) }}
    return ,@()
}}
function Release-Fake($Id,[switch]$Force,$ErrorAction) {{ if ($Id -ne 42) {{throw 'wrong pid'}} }}
function Pause-Fake($Milliseconds) {{ if ($Milliseconds -ne 800) {{throw 'wrong pause'}} }}
function Get-CodexCli {{ if ($case -notin 'missing','unreadable'){{'fixture'}} }}
"#,
        excerpt("function Step {", "function Fail {")
            + SCRIPT
                .lines()
                .find(|l| l.starts_with("function Fail {"))
                .unwrap()
    )
}

#[test]
fn support_matches_missing_deferred_late_and_unsupported() {
    let tmp = Scratch::new();
    let mut body = fixture();
    let block = excerpt(
        "$codex = Get-CodexCli\nif ($null -eq $codex)",
        "# Nothing under this root",
    );
    let mut expected = Vec::new();
    for mode in [
        "missing",
        "unreadable",
        "deferred",
        "late",
        "unsupported",
        "ready",
    ] {
        let mut io = Scripted::default();
        let row = schedule(
            &mut io,
            match mode {
                "late" => -1,
                "unsupported" => 1,
                _ => 0,
            },
            "",
        );
        body += &format!(
            r#"
$script:EngineUnproven='{mode}' -eq 'deferred'
$case='{mode}'
$script:i=0
$script:calls=@()
$answers=@({row})
$status=0
try{{{block}}}catch{{if($_.Exception.Message -ne 'failed'){{throw}};$status=1}}
"$status|$i|$([bool]$codex)"
"#
        );
        let mut lines = Lines::default();
        let discovery = match mode {
            "missing" => Discovery::Missing,
            "unreadable" => Discovery::Unavailable(Unreadable::Denied),
            "deferred" => Discovery::Deferred,
            _ => Discovery::Ready(Cli::fixture()),
        };
        let (code, present) = match discovery.support(&mut io, &mut lines).unwrap() {
            Support::Refused(f) => (lines.fail(f), !matches!(mode, "missing" | "unreadable")),
            Support::Deferred | Support::Ready(_) => (0, true),
            Support::Skip => (0, false),
        };
        lines.0.push(format!(
            "{code}|{}|{}",
            io.calls.len(),
            if present { "True" } else { "False" }
        ));
        expected.extend(lines.0);
    }
    assert_eq!(expected, tmp.script(&body).lines().collect::<Vec<_>>());
}

#[test]
fn foreign_or_uncertain_sources_follow_the_script_commands_and_words() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put("app/child/file", "inert");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let held = mutex.enter(|_| Ok(())).unwrap();
    let proof = held
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let plugin = Plugin {
        home: &proof,
        name: "demo",
    };
    let mut body = fixture();
    let mut expected = Vec::new();
    let remove = excerpt(
        "    $codex = Get-CodexCli\n    if ($codex)",
        "    Step 'Removing program files'",
    );
    let register = excerpt("    $registerPlugin = {", "    if (-not $canRestore)")
        .replace("Stop-Process", "Release-Fake")
        .replace("Start-Sleep", "Pause-Fake");
    assert!(!remove.contains("Remove-Item"));
    assert!(!register.contains("Start-Process"));
    for case in [
        "late",
        "broken",
        "collision",
        "nested",
        "foreign",
        "absent",
        "ours",
        "busy",
        "marketbusy",
        "marketlate",
        "add",
        "repoint",
        "sub",
        "conflict",
        "locked",
        "retry",
        "change",
        "addlate",
        "listlate",
        "installlate",
    ] {
        let installing = matches!(
            case,
            "add"
                | "repoint"
                | "sub"
                | "conflict"
                | "locked"
                | "retry"
                | "change"
                | "addlate"
                | "listlate"
                | "installlate"
        );
        let mut io = Scripted::default();
        let mut rows = Vec::new();
        let app = tmp.path("app").to_str().unwrap().replace('\\', "/");
        let root = match case {
            "foreign" | "conflict" => format!("{app}2"),
            "sub" => format!("{app}/child"),
            _ => app,
        };
        let source = format!(
            r#"{{"installed":[{{"name":"demo","marketplaceName":"{MARKET}","source":{{"path":"{root}/child"}}}}]}}"#
        );
        let market = format!(r#"{{"marketplaces":[{{"name":"{MARKET}","root":"{root}"}}]}}"#);
        let mut row = |code, text: &str| rows.push(schedule(&mut io, code, text));
        if installing {
            if case == "repoint" {
                row(1, "Already added from a different source");
                row(1, "");
            }
            row(if case == "addlate" { -1 } else { 0 }, "");
            if case != "addlate" {
                row(if case == "listlate" { -1 } else { 0 }, &market);
            }
            match case {
                "installlate" => row(-1, ""),
                "add" | "repoint" => row(0, ""),
                "locked" => row(1, "OS ERROR 5"),
                "retry" => {
                    row(1, "back up plugin cache");
                    row(0, "");
                }
                "change" => row(1, "bad"),
                _ => {}
            }
        } else {
            match case {
                "late" => row(-1, ""),
                "broken" => row(0, "{}"),
                "collision" => row(0, r#"{"installed":[],"v":0,"V":1}"#),
                "nested" => row(
                    0,
                    r#"{"installed":[{"name":"other","extra":{"a":1,"A":2}}]}"#,
                ),
                "absent" => row(0, r#"{"installed":[]}"#),
                _ => {
                    row(0, &source);
                    if case != "foreign" {
                        row(i32::from(case == "busy"), "");
                    }
                }
            }
            if !matches!(case, "late" | "broken" | "busy" | "collision" | "nested") {
                row(
                    if case == "marketlate" { -1 } else { 0 },
                    if case == "absent" {
                        r#"{"marketplaces":[]}"#
                    } else {
                        &market
                    },
                );
                if !matches!(case, "marketlate" | "foreign" | "absent") {
                    row(i32::from(case == "marketbusy"), "");
                }
            }
        }
        let block = if installing {
            format!("{register}\n& $registerPlugin")
        } else {
            remove.clone()
        };
        body += &format!(
            r#"
$case='{case}'
$editionChange=$case -eq 'change'
$script:ProgressSaid=@{{}}
$script:i=0
$script:calls=@()
$script:Failed=$false
$answers=@({})
$codex='fixture'
$status=0
try{{
{block}
}}catch{{if($_.Exception.Message -ne 'failed'){{throw}};$status=1}}
"$status|$($script:calls -join ';')"
"#,
            rows.join(",")
        );
        let mut lines = Lines::default();
        let cli = Cli::fixture();
        let status = if installing {
            let mut release = false;
            plugin
                .register(
                    Some(&cli),
                    &mut io,
                    &mut lines,
                    (case == "change").then_some(Edition::Standard),
                    true,
                    |out| {
                        assert!(!release);
                        release = true;
                        if case == "retry" {
                            out.emit(Event::Line(crate::output::Message::ReleasePlugin.line()))?;
                        }
                        Ok(case == "retry")
                    },
                )
                .unwrap();
            assert_eq!(release, matches!(case, "locked" | "retry"));
            0
        } else {
            match plugin.remove(&cli, &mut io, &mut lines).unwrap() {
                Removed::KeepRuntime(f) => lines.fail(f),
                Removed::Finished | Removed::LeftRegistered => 0,
            }
        };
        assert!(io.answers.is_empty(), "{case}");
        lines.0.push(format!("{status}|{}", io.calls.join(";")));
        expected.extend(lines.0);
    }
    let result = tmp.script(&body);
    for (n, (a, b)) in expected.iter().zip(result.lines()).enumerate() {
        assert_eq!(a, b, "line {n}");
    }
    assert_eq!(expected.len(), result.lines().count());
}

#[test]
fn only_a_deferred_engine_needs_the_installed_verifier() {
    let tmp = Scratch::new();
    tmp.put(r"pkg\app\resources\codex.exe", "inert");
    let mut body = fixture();
    body.push_str(
        r#"
$Core='installed'
function Get-CodexCli($RuntimeCore){
    if($RuntimeCore -ne $Core){throw 'wrong verifier'}
    $script:asked++
    if ($case -eq 'store'){'fixture'}
}
"#,
    );
    let block = excerpt(
        "    Step 'Registering the Codex plugin'",
        "    # A plug-in cache",
    );
    let mut expected = Vec::new();
    for mode in ["store", "refused", "broken", "ready", "skip"] {
        let source = Source {
            tmp: &tmp,
            mode,
            verified: Cell::default(),
            packages: Cell::default(),
        };
        let check = match mode {
            "ready" => Support::Ready(Cli::fixture()),
            "skip" => Support::Skip,
            _ => Support::Deferred,
        };
        body += &format!(
            r#"
$case='{mode}'
$script:EngineUnproven=$case -notin 'ready','skip'
$script:asked=0
$codex=if ($case -ne 'skip'){{'fixture'}}
{block}
"$asked|$([bool]$codex)"
"#
        );
        let mut lines = Lines::default();
        let ready = check.after_copy(&source, &mut lines).unwrap().is_some();
        if let Some(core) = source.verified.get() {
            assert_eq!(core, Core::Installed);
        }
        lines.0.push(format!(
            "{}|{}",
            source.packages.get(),
            if ready { "True" } else { "False" }
        ));
        expected.extend(lines.0);
    }
    assert_eq!(expected, tmp.script(&body).lines().collect::<Vec<_>>());
}
