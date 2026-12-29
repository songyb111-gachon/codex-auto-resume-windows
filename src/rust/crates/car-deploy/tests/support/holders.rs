use super::*;
#[path = "dashboard.rs"]
mod dashboard;
#[path = "watcher.rs"]
mod watcher;
use crate::windows::{Installation, Wait};
use std::cell::Cell;
use std::time::Duration;

#[derive(Default)]
struct Time(Cell<u64>);
impl Wait for Time {
    fn now(&self) -> Duration {
        Duration::from_millis(self.0.get())
    }
    fn pause(&self, delay: Duration) {
        self.0.set(self.0.get() + delay.as_millis() as u64);
    }
}
struct Changing<'a>(&'a Time, Vec<Program>, u64);
impl Catalog for Changing<'_> {
    fn programs(&self) -> Answer<Vec<Program>> {
        Ok(if self.0.0.get() >= self.2 {
            vec![]
        } else {
            self.1.clone()
        })
    }
}

#[test]
fn removal_wait_matches_the_script() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    // The script and catalog must receive the same spelling, even with an 8.3 TEMP.
    let root = car_platform::paths::try_realpath(tmp.0.to_str().unwrap()).unwrap();
    tmp.put("image-root.txt", root);
    let answer=tmp.script(r#"
$OwnedHome=$InstallHome=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'image-root.txt'))
$AppDir=Join-Path $OwnedHome app
$RunDir=Join-Path $OwnedHome runtime
$ChosenRuntimes=Join-Path $OwnedHome runtimes
$PluginCacheRoot=Join-Path $OwnedHome cache
function Get-Date { ([datetime]'2020-01-01').AddMilliseconds($script:ms) }
function Start-Sleep($Milliseconds) { $script:ms+=$Milliseconds }
function Get-CimInstance($ClassName,$Filter,$Property,$ErrorAction) {
    if ($script:ms -ge $gone) {return}
    foreach ($r in $rows) {
        if (!$Filter -or $Filter.Contains("'"+$r.Name+"'")) { $r }
    }
}
function Entry($id,$parent,$path) {
    [pscustomobject]@{Name=[IO.Path]::GetFileName($path);ProcessId=$id;
      ParentProcessId=$parent;ExecutablePath=(Join-Path $OwnedHome $path)}
}
foreach ($case in 'clear','late','held','hidden','runtime') {
    $script:ms=0
    $gone=if ($case -eq 'late') {1500} else {20000}
    $rows=@((Entry 10 0 'app\bin\CodexAutoResume.exe'),(Entry 11 10 'tool.exe'),
        (Entry 12 11 'child.exe'),(Entry 13 0 'codex-auto-resume-mcp.exe'),(Entry 14 13 'a.exe'))
    if ($case -in 'late','held') {$rows+=Entry 20 0 'Tool.exe'}
    if ($case -eq 'runtime') {$rows+=Entry 20 0 'runtime\python.exe'}
    if ($case -eq 'hidden') {
        foreach ($name in 'CodexAutoResumeSettings.exe','pythonw.exe','codex-auto-resume-mcp.exe') {
            $rows += [pscustomobject]@{Name=$name;ProcessId=20+$rows.Count;ParentProcessId=0;ExecutablePath=$null}
        }
    }
    try { $stopped=(Get-OwnedWatcherProcess -RequireAnswer).Count -eq 0 }
    catch { $stopped='Denied' }
    $lines=Get-UninstallBlocker
    "$stopped|$script:ms|$($lines -join ';')!"
}
"#);
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let mut expected = answer.lines();
    for case in ["clear", "late", "held", "hidden", "runtime"] {
        let time = Time::default();
        let mut list = vec![
            row(&tmp, r"app\bin\CodexAutoResume.exe", 10, 0),
            row(&tmp, "tool.exe", 11, 10),
            row(&tmp, "child.exe", 12, 11),
            row(&tmp, "codex-auto-resume-mcp.exe", 13, 0),
            row(&tmp, "a.exe", 14, 13),
        ];
        match case {
            "late" | "held" => list.push(row(&tmp, "Tool.exe", 20, 0)),
            "runtime" => list.push(row(&tmp, r"runtime\python.exe", 20, 0)),
            "hidden" => {
                for name in [
                    "CodexAutoResumeSettings.exe",
                    "pythonw.exe",
                    "codex-auto-resume-mcp.exe",
                ] {
                    let mut item = row(&tmp, name, 20 + list.len() as u32, 0);
                    item.image = None;
                    list.push(item);
                }
            }
            _ => {}
        }
        let catalog = Changing(&time, list, if case == "late" { 1500 } else { 20000 });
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
        let stopped = match site.confirmed_stopped() {
            Ok(true) => "True",
            Ok(false) => "False",
            Err(Unreadable::Denied) => "Denied",
            other => panic!("{other:?}"),
        };
        let lines = site.blockers(&folder, false, false).unwrap();
        let body = lines
            .iter()
            .skip(1)
            .take(lines.len().saturating_sub(2))
            .map(|l| l.text.trim_start())
            .collect::<Vec<_>>()
            .join(";");
        assert_eq!(
            format!("{stopped}|{}|{body}!", time.0.get()),
            expected.next().unwrap(),
            "{case}"
        );
    }
    assert_eq!(expected.next(), None);
}
