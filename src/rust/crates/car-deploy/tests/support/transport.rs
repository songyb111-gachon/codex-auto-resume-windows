use super::*;
use crate::event::{PluginCommand, VerifiedHome};
use crate::plugin::{
    Cli, MARKET,
    transport::{Call, Reply, Transport},
};
use car_platform::{
    cmdline::quote_all,
    spawn::{CREATE_NO_WINDOW, Spawn},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Fake {
    late: bool,
    code: i32,
    events: Rc<RefCell<Vec<String>>>,
}
impl Transport for Fake {
    type Running = Self;
    fn start(&mut self, request: Spawn) -> Answer<Self> {
        assert_eq!(request.flags() & CREATE_NO_WINDOW, CREATE_NO_WINDOW);
        assert_eq!(request.argv()[0], "fixture");
        let env: Vec<_> = request
            .env()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(std::ffi::OsStr::new("OTEL_SDK_DISABLED")))
            .map(|(_, v)| v.to_str().unwrap())
            .collect();
        assert_eq!(env, ["true"]);
        self.events
            .borrow_mut()
            .push(quote_all(&request.argv()[1..]));
        Ok(Self {
            code: self.code,
            late: self.late,
            events: self.events.clone(),
        })
    }
}
impl Call for Fake {
    fn wait(&mut self, limit: Duration) -> Answer<Option<i32>> {
        self.events.borrow_mut().push(limit.as_millis().to_string());
        Ok((!self.late).then_some(self.code))
    }
    fn end(&mut self) {
        self.events.borrow_mut().push("kill".into())
    }
    fn streams(&mut self) -> Answer<[Vec<u8>; 2]> {
        assert!(!self.late);
        Ok([
            "\u{feff}\u{d55c}\u{ae00}".as_bytes().to_vec(),
            b"progress".to_vec(),
        ])
    }
}

#[test]
fn bounded_calls_match_invoke_codex() {
    use PluginCommand::*;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let locked = mutex.enter(|_| Ok(())).unwrap();
    let proof: VerifiedHome<'_> = locked
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let commands = [
        Support,
        ListPlugins,
        ListAll,
        ListMarkets,
        AddMarket,
        RemoveMarket,
        Add,
        Remove,
    ];
    let cases = commands
        .map(|cmd| {
            let needle = match cmd {
                Support => "$support = Invoke-Codex",
                ListPlugins => "$result = Invoke-Codex $Exe @('plugin', 'list', '--json',",
                ListAll => "2) { $result = Invoke-Codex",
                ListMarkets => "$result = Invoke-Codex $Exe @('plugin', 'marketplace'",
                AddMarket => "$added = Invoke-Codex",
                RemoveMarket => "$gone = Invoke-Codex $codex @('plugin', 'marketplace'",
                Add => "$installed = Invoke-Codex",
                Remove => "$gone = Invoke-Codex $codex @('plugin', 'remove'",
            };
            let line = SCRIPT.lines().find(|line| line.contains(needle)).unwrap();
            let args = line.split_once("@(").unwrap().1.trim_end_matches(" }");
            format!("$answer=Invoke-Codex fixture @({args}\nReport")
        })
        .join("\n");
    let body = r#"
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$env:OTEL_SDK_DISABLED='before'
$Marketplace='codex-auto-resume-windows'
$MarketplaceName=$Marketplace
$PluginName='test name'
$AppDir=Join-Path $PSScriptRoot app
function Start-Process($FilePath,$ArgumentList,[switch]$NoNewWindow,[switch]$PassThru,
                       $RedirectStandardOutput,$RedirectStandardError) {
    if(!$NoNewWindow -or !$PassThru -or $env:OTEL_SDK_DISABLED -ne 'true'){ throw 'start' }
    $script:events=@($ArgumentList)
    [IO.File]::WriteAllText($RedirectStandardOutput,([string][char]0xd55c+[char]0xae00))
    [IO.File]::WriteAllText($RedirectStandardError,'progress')
    $p=[pscustomobject]@{Handle=1;ExitCode=$code}
    $p | Add-Member ScriptMethod WaitForExit {param($ms) $script:events+=$ms;return !$late}
    $p | Add-Member ScriptMethod Kill {$script:events+='kill'}
    return $p
}
function Report {
    if($env:OTEL_SDK_DISABLED -ne 'before'){throw 'restore'}
    ($script:events -join '|')+'|'+$answer.Code+'|'+$answer.Out+'|'+$answer.Err+'|'+$answer.TimedOut
}
foreach($case in 0,2,3){
    $code=$case
    $late=$case -eq 3
    CASES
}
"#;
    let limit = SCRIPT
        .lines()
        .find(|l| l.starts_with("$CodexListSeconds ="))
        .unwrap();
    let lines = tmp.script(&format!(
        "{limit}\n$script:CodexWaitSeconds=$CodexListSeconds\n{}",
        body.replace("CASES", &cases)
    ));
    let mut answers = lines.lines();
    let cli = Cli::fixture();
    for code in [0, 2, 3] {
        for cmd in commands {
            let mut fake = Fake {
                code,
                late: code == 3,
                events: Rc::default(),
            };
            let reply = cli
                .invoke(&mut fake, cmd, Some((&proof, "test name")))
                .unwrap();
            let got = match reply {
                Reply::Late => "|||True".into(),
                Reply::Exit { code, out, err } => format!("{code}|{out}|{err}|False"),
            };
            assert_eq!(
                format!("{}|{got}", fake.events.borrow().join("|")),
                answers.next().unwrap(),
                "{cmd:?}"
            );
        }
    }
    assert!(answers.next().is_none());
    assert_eq!(MARKET, "codex-auto-resume-windows");
}

#[test]
fn hidden_child_has_two_independent_bounded_streams() {
    let tmp = Scratch::new();
    tmp.put(
        "echo.ps1",
        r#"[Console]::Out.Write("abc")
[Console]::Error.Write("xyz")
exit 2"#,
    );
    let exe = car_platform::setup::system_directory()
        .unwrap()
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut env: Vec<_> = std::env::vars_os().collect();
    for key in [
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
        "CODEX_HOME",
    ] {
        env.retain(|(k, _)| !k.eq_ignore_ascii_case(std::ffi::OsStr::new(key)));
        env.push((key.into(), tmp.0.clone().into_os_string()));
    }
    let mut captured = Spawn::new([
        exe.to_str().unwrap(),
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        tmp.path("echo.ps1").to_str().unwrap(),
    ])
    .with_cwd(&tmp.0)
    .with_env(env)
    .capture(|request| car_platform::spawn::SystemStarter.start_listed_guarded(request, true))
    .unwrap();
    let code = captured.wait(Duration::from_secs(60)).unwrap();
    if code.is_none() {
        captured.end()
    }
    assert_eq!(code, Some(2));
    assert!(car_platform::spawn::Captured::streams(&captured, 2).is_err());
    assert_eq!(
        car_platform::spawn::Captured::streams(&captured, 3).unwrap(),
        [b"abc".to_vec(), b"xyz".to_vec()]
    );
}
#[test]
fn successful_listing_keeps_its_result_with_large_diagnostics() {
    let tmp = Scratch::new();
    tmp.put(
        "echo.ps1",
        r#"[Console]::Out.Write('{"installed":[]}')
[Console]::Error.Write(("x" * 16777217))
exit 0"#,
    );
    let exe = car_platform::setup::system_directory()
        .unwrap()
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut env: Vec<_> = std::env::vars_os().collect();
    for key in [
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
        "CODEX_HOME",
    ] {
        env.retain(|(k, _)| !k.eq_ignore_ascii_case(std::ffi::OsStr::new(key)));
        env.push((key.into(), tmp.0.clone().into_os_string()));
    }
    let mut captured = Spawn::new([
        exe.to_str().unwrap(),
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        tmp.path("echo.ps1").to_str().unwrap(),
    ])
    .with_cwd(&tmp.0)
    .with_env(env)
    .capture(|request| car_platform::spawn::SystemStarter.start_listed_guarded(request, true))
    .unwrap();
    let code = captured.wait(Duration::from_secs(60)).unwrap();
    if code.is_none() {
        captured.end()
    }
    assert_eq!(code, Some(0));
    let [out, err] = Call::streams(&mut captured).unwrap();
    assert_eq!(out, br#"{"installed":[]}"#);
    assert!(err.len() <= 16 * 1024 * 1024);
}
