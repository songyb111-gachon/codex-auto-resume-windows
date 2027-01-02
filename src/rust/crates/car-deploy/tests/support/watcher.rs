use super::*;
use crate::event::{Engine, EngineRole, EngineSource, Event, Output};
use crate::windows::Installation;

#[derive(Default)]
struct Log(Vec<String>);
impl Output for Log {
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = event {
            self.0.push(line.text);
        }
        Ok(())
    }
}
struct Old<'a> {
    time: &'a Time,
    cost: u64,
    code: i32,
    calls: Vec<EngineRole>,
}
impl Engine for Old<'_> {
    fn run(
        &mut self,
        source: EngineSource<'_>,
        role: EngineRole,
        _: &mut dyn Output,
    ) -> Answer<i32> {
        assert!(matches!(source, EngineSource::Installed(_)));
        assert!(self.calls.len() < 130);
        self.calls.push(role);
        if role == EngineRole::Stop {
            self.time.0.set(self.time.0.get() + self.cost);
        }
        Ok(self.code)
    }
}

#[test]
fn watcher_stop_uses_the_script_clock_and_installed_engine() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let start = SCRIPT
        .find("    $candidates = Get-OwnedWatcherProcess")
        .unwrap();
    let running = &SCRIPT[start..][..SCRIPT[start..].find("    $watcherWasRunning =").unwrap()];
    let script = &SCRIPT[SCRIPT
        .find("    $previousWatcherStillRunning = $false")
        .unwrap()..];
    let stop = script[..script.find("    # The Dashboard, as the watcher").unwrap()]
        .replace("[Diagnostics.Stopwatch]::StartNew()", "$script:timer");
    let reply=tmp.script(&format!(r#"
$OwnedHome=$InstallHome=$PSScriptRoot
$AppDir=Join-Path $OwnedHome app
$RunDir=Join-Path $OwnedHome runtime
$ChosenRuntimes=Join-Path $OwnedHome runtimes
$upgrade=$true
function Step {{ $script:said+='  '+$args[0] }}
function Ok {{ $script:said+='  [ok] '+$args[0] }}
function Warn {{ $script:said+='  [!]  '+$args[0] }}
function Get-CimInstance {{
    if ($timer.ElapsedMilliseconds -ge $gone) {{ return }}
    if ($case -ne 'host') {{
        [pscustomobject]@{{Name='pythonw.exe';ExecutablePath=(Join-Path $RunDir pythonw.exe)}}
    }}
    if ($case -in 'host','both') {{
        [pscustomobject]@{{Name='CodexAutoResume.exe';ExecutablePath=(Join-Path $AppDir 'bin\CodexAutoResume.exe')}}
    }}
}}
function Invoke-InstalledEngine($words) {{
    $script:calls+=1
    if ($words[0] -eq 'stop') {{$timer.ElapsedMilliseconds+=$cost}}
    return $code
}}
function Start-Sleep($Milliseconds) {{$timer.ElapsedMilliseconds+=$Milliseconds}}
foreach($case in 'none','host','both','candidate','legacy','slow'){{
    $script:timer=@{{ElapsedMilliseconds=0}}
    $script:said=''
    $script:calls=0
    $script:WatcherStoppedForUpdate=$false
    $cost=if($case -eq 'slow'){{59000}}else{{0}}
    $gone=if($case -eq 'none'){{0}}elseif($case -eq 'slow'){{70000}}else{{1100}}
    $code=if($case -eq 'candidate'){{2}}else{{0}}
{running}
{stop}
    "$runningNow|$previousWatcherStillRunning|$WatcherStoppedForUpdate|$calls|$($timer.ElapsedMilliseconds)|$said"
}}
"#));
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let mut lines = reply.lines();
    for case in ["none", "host", "both", "candidate", "legacy", "slow"] {
        let time = Time::default();
        let mut rows = vec![];
        if case != "host" {
            rows.push(row(&tmp, r"runtime\pythonw.exe", 2, 1));
        }
        if matches!(case, "host" | "both") {
            rows.push(row(&tmp, r"app\bin\CodexAutoResume.exe", 3, 1));
        }
        let catalog = Changing(
            &time,
            rows,
            match case {
                "none" => 0,
                "slow" => 70000,
                _ => 1100,
            },
        );
        let site = Installation {
            proof: &proof,
            clock: &time,
            catalog: &catalog,
            search: Search {
                installer: 1,
                starter: None,
                cache: None,
            },
        };
        let mut old = Old {
            time: &time,
            cost: if case == "slow" { 59000 } else { 0 },
            code: if case == "candidate" { 2 } else { 0 },
            calls: vec![],
        };
        let mut log = Log::default();
        let watch = site
            .watch(true, None, false, false, &mut old, &mut log)
            .unwrap();
        let running = watch.was_running();
        let state = watch.stop(&mut old, &mut log).unwrap();
        let b = |yes| if yes { "True" } else { "False" };
        let actual = format!(
            "{}|{}|{}|{}|{}|{}",
            b(running),
            b(state.finishing()),
            b(state.restart_owed()),
            old.calls.len(),
            time.0.get(),
            log.0.concat()
        );
        assert_eq!(actual, lines.next().unwrap(), "{case}");
    }
    assert!(lines.next().is_none());
}
/// An engine that is still finishing after the wait is left alone, and the start of its successor stays owed: what the
/// setup program saw is the old one.
#[test]
fn a_watcher_that_is_still_finishing_does_not_confirm_its_successor() {
    use crate::outcome::{SetupResult, Watcher};
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let time = Time::default();
    let rows = vec![row(&tmp, r"app\bin\CodexAutoResume.exe", 3, 1)];
    let catalog = Changing(&time, rows, u64::MAX);
    let site = Installation {
        proof: &proof,
        clock: &time,
        catalog: &catalog,
        search: Search {
            installer: 1,
            starter: None,
            cache: None,
        },
    };
    let mut old = Old {
        time: &time,
        cost: 0,
        code: 0,
        calls: vec![],
    };
    let mut log = Log::default();
    let watch = site
        .watch(true, None, false, false, &mut old, &mut log)
        .unwrap();
    let hand = watch.stop(&mut old, &mut log).unwrap();
    assert_eq!(time.0.get(), 60_000);
    assert!(hand.finishing() && !hand.restart_owed());
    assert_eq!(
        log.0.last(),
        Some(&crate::output::Message::PreviousRunning.line().text)
    );
    for setup in [SetupResult::Running, SetupResult::Unconfirmed] {
        let found = hand.after_doctor(setup, true, &mut old, &mut log);
        assert!(matches!(found, (Watcher::PreviousFinishing, true)));
    }
}

#[test]
fn only_an_owned_launcher_can_be_released() {
    use crate::windows::{Reason, Release};
    use std::cell::RefCell;
    struct Live(RefCell<Vec<u32>>);
    impl Release for Live {
        fn release(&self, who: Identity, image: &str) -> bool {
            assert!(image.ends_with("codex-auto-resume-mcp.exe"));
            if who.created != u64::from(who.pid) * 10 {
                return false;
            }
            self.0.borrow_mut().push(who.pid);
            true
        }
    }
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let other = Scratch::new();
    let reply=tmp.script(r#"
$OwnedHome=$PSScriptRoot
$cache=Join-Path $OwnedHome 'cache'
function Get-CimInstance {
    foreach ($row in @(@(2,$OwnedHome),@(3,$cache),@(4,($OwnedHome+'-other')))){
        [pscustomobject]@{ProcessId=$row[0];ExecutablePath=(Join-Path $row[1] 'codex-auto-resume-mcp.exe')}
    }
    [pscustomobject]@{ProcessId=5;ExecutablePath=$null}
}
(Get-OwnedMcpProcess -Roots @($OwnedHome,$cache)).ProcessId -join ','
"#);
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let path = "codex-auto-resume-mcp.exe";
    let mut missing = row(&tmp, path, 5, 0);
    missing.image = None;
    let mut reused = row(&tmp, path, 6, 0);
    reused.created = Some(1);
    let catalog = List(vec![
        row(&tmp, path, 2, 0),
        row(&other, &format!("cache\\{path}"), 3, 0),
        row(&other, path, 4, 0),
        missing,
        reused,
        row(&tmp, "helper.exe", 7, 2),
    ]);
    for why in [Reason::Uninstall, Reason::CacheBusy, Reason::Stale] {
        let time = Time::default();
        let live = Live(RefCell::default());
        let site = Installation {
            proof: &proof,
            catalog: &catalog,
            clock: &time,
            search: Search {
                installer: 1,
                starter: None,
                cache: Some(&other.path("cache")),
            },
        };
        assert!(
            site.release_launchers(why, &live, &mut Log::default())
                .unwrap()
        );
        let ids = live
            .0
            .take()
            .into_iter()
            .map(|pid| pid.to_string())
            .collect::<Vec<_>>();
        assert_eq!(ids.join(","), reply.trim());
        assert_eq!(time.0.get(), if why == Reason::Stale { 0 } else { 800 });
    }
}

#[test]
fn restart_is_paid_once_by_the_version_that_was_restored() {
    use crate::outcome::SetupResult;
    use crate::windows::Restart;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put(r"app\bin\codex-auto-resume.exe", "not executable");
    let response = tmp.script(
        r#"
$AppDir=Join-Path $PSScriptRoot app
$Core=Join-Path $AppDir 'bin\codex-auto-resume.exe'
$Python=Join-Path $PSScriptRoot 'none'
function Step { $script:said+='  '+$args[0] }
function Ok { $script:said+='  [ok] '+$args[0] }
function Warn { $script:said+='  [!]  '+$args[0] }
function Write-Host { $script:said+=$args[0] }
function Get-AppVersion { $version }
function Invoke-InstalledEngine($words) {$script:run+='['+($words -join ' ')+']';return $rc}
foreach ($version in '0.5.7-beta','0.6.0','','broken') {
    foreach ($rc in 0,2) {
        foreach ($SkipStartup in $false,$true) {
            $script:WatcherStoppedForUpdate=$true
            $script:WatcherLeftStopped=$false
            $script:said=$script:run=''
            Start-StoppedWatcher
            Start-StoppedWatcher
            "$run|$WatcherLeftStopped|$said"
        }
    }
}
"#,
    );
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let mut expected = response.lines();
    for version in ["0.5.7-beta", "0.6.0", "", "broken"] {
        for code in [0, 2] {
            for skip in [false, true] {
                let time = Time::default();
                let rows = vec![row(&tmp, r"app\bin\CodexAutoResume.exe", 2, 1)];
                let catalog = Changing(&time, rows, 1);
                let site = Installation {
                    proof: &proof,
                    catalog: &catalog,
                    clock: &time,
                    search: Search {
                        installer: 1,
                        starter: None,
                        cache: None,
                    },
                };
                let mut old = Old {
                    time: &time,
                    cost: 2,
                    code,
                    calls: vec![],
                };
                let mut out = Log::default();
                let watch = site
                    .watch(true, None, false, false, &mut old, &mut out)
                    .unwrap();
                let mut hand = watch.stop(&mut old, &mut out).unwrap();
                out.0.clear();
                old.calls.clear();
                let status = hand.on_failure(|| version.into(), skip, &mut old, &mut out);
                assert_eq!(
                    hand.on_failure(|| panic!(), skip, &mut old, &mut out),
                    Restart::NotOwed
                );
                let [
                    EngineRole::Setup {
                        keep,
                        skip_startup: skip,
                        stopped: false,
                        from: None,
                    },
                ] = old.calls.as_slice()
                else {
                    panic!("{:?}", old.calls)
                };
                let actual = format!(
                    "[setup{}{}]|{}|{}",
                    if *keep { " --keep-state" } else { "" },
                    if *skip { " --no-startup" } else { "" },
                    if status == Restart::Started {
                        "False"
                    } else {
                        "True"
                    },
                    out.0.concat()
                );
                assert_eq!(actual, expected.next().unwrap(), "{version} {code}");
                assert_eq!(
                    hand.after_doctor(SetupResult::Unconfirmed, true, &mut old, &mut out)
                        .1,
                    code != 0
                );
            }
        }
    }
    assert!(expected.next().is_none());
}

#[test]
fn carried_start_belongs_to_the_retry_until_setup_takes_over() {
    use crate::windows::Restart;
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let time = Time::default();
    let site = Installation {
        proof: &proof,
        catalog: &List(vec![]),
        clock: &time,
        search: Search {
            installer: 1,
            starter: None,
            cache: None,
        },
    };
    let mut old = Old {
        time: &time,
        cost: 2,
        code: 0,
        calls: vec![],
    };
    let mut out = Log::default();
    for (pending, owed, pick, want) in [
        (None, false, false, false),
        (Some(true), false, false, true),
        (Some(false), true, true, false),
        (None, true, false, true),
        (None, false, true, true),
    ] {
        let watch = site
            .watch(true, pending, owed, pick, &mut old, &mut out)
            .unwrap();
        assert_eq!(watch.was_running(), want);
        let mut hand = watch.stop(&mut old, &mut out).unwrap();
        assert!(!hand.restart_owed());
        assert_eq!(hand.need_start(true), want);
        assert!(hand.need_start(false));
        hand.copy_restored();
        assert_eq!(hand.restart_owed(), want);
        hand.relinquish();
        assert_eq!(
            hand.on_failure(|| panic!(), false, &mut old, &mut out),
            Restart::NotOwed
        );
    }
    assert!(old.calls.is_empty());
}
