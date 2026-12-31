use super::*;
use crate::output::Message as M;
use crate::windows::protocol::{file, name};
use crate::windows::{Desktop, Purpose, Window};
use car_platform::spawn::Spawn;
use std::cell::RefCell;
use std::os::windows::fs::OpenOptionsExt;
use std::time::UNIX_EPOCH;

const EXE: &str = "CodexAutoResumeSettings.exe";
struct Desk<'a> {
    tmp: &'a Scratch,
    time: Time,
    case: &'static str,
    sent: Cell<bool>,
    active: Cell<bool>,
    launches: RefCell<Vec<String>>,
}
struct Raised<'a>(&'a Cell<bool>);
impl Drop for Raised<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
impl Catalog for Desk<'_> {
    fn programs(&self) -> Answer<Vec<Program>> {
        if self.case == "changed" && self.sent.get() {
            return if self.active.get() {
                Err(Unreadable::Changed)
            } else {
                Ok(vec![])
            };
        }
        let ms = self.time.0.get();
        let mut program = row(self.tmp, EXE, 7, 0);
        if self.active.get() && self.case == "unsaved" {
            self.tmp
                .put(&format!("config\\{}", file(true, 7)), "unsaved");
        }
        let late = matches!(self.case, "late" | "clock");
        if self.active.get() && late && ms >= 9750 {
            let note = format!("config\\{}", file(false, 7));
            self.tmp.put(&note, "--page=history --outside");
            if self.case == "clock" {
                let note = fs::File::options().write(true).open(self.tmp.path(&note));
                note.unwrap().set_modified(UNIX_EPOCH).unwrap();
            }
        }
        if (late && ms >= 10000) || (self.sent.get() && matches!(self.case, "old" | "bare")) {
            return Ok(vec![]);
        }
        if self.case == "unknown" {
            program.created = None;
        }
        Ok(vec![program])
    }
}
impl<'a> Desktop for Client<'a> {
    type Signal = Raised<'a>;
    fn signal(&self, event: &str) -> Option<Raised<'a>> {
        assert_eq!(event, name(self.0.tmp.0.to_str().unwrap()));
        self.0.active.set(true);
        Some(Raised(&self.0.active))
    }
    fn close(&self, w: &Window, read: bool) -> Option<Option<usize>> {
        assert_eq!(
            w.who,
            Identity {
                pid: 7,
                created: 70
            }
        );
        assert!(self.0.active.get());
        self.0.sent.set(true);
        Some((read && self.0.case != "bare").then_some(2))
    }
    fn open(&self, start: &Spawn) -> bool {
        assert!(!self.0.active.get());
        assert_eq!(Path::new(&start.argv()[0]), self.0.tmp.path(EXE));
        self.0
            .launches
            .borrow_mut()
            .push(start.argv()[1..].join(" "));
        true
    }
}
struct Client<'a>(&'a Desk<'a>);

#[test]
fn dashboard_script_answers_and_reopens() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put(EXE, "never run");
    let script=tmp.script(r#"
$InstallHome=$OwnedHome=$PSScriptRoot
$note=Join-Path $OwnedHome 'config\reopen-after-update-7.txt'
$dirty=Join-Path $OwnedHome 'config\update-unsaved-7.txt'
function Remove-OwnedItem($path) { [IO.File]::Delete($path) }
function Get-Date { ([datetime]'2020-01-01').AddMilliseconds($script:ms) }
function Start-Sleep($Milliseconds){ $script:ms+=$Milliseconds }
function Get-OwnedDashboardProcess {
    if ($case -eq 'unsaved') { [IO.File]::WriteAllText($dirty,'unsaved') }
    if ($case -eq 'late' -and $script:ms -ge 9750) {
        [IO.File]::WriteAllText($note,'--page=history --outside')
        [IO.File]::SetLastWriteTimeUtc($note,[DateTime]::UtcNow.AddMinutes(1))
        if ($script:ms -ge 10000) {return ,@()}
    }
    if ($case -eq 'old' -and $script:sent) {return ,@()}
    return ,@([pscustomobject]@{ProcessId=7})
}
function Get-DashboardPage {'history'}
function Close-DashboardWindow { $script:sent=1;return $true }
function New-Object { throw 'signal unavailable' }
function Start-Process($FilePath,$ArgumentList,$WorkingDirectory){$script:opened+=$ArgumentList}
function Ok {}
function Warn {throw 'unexpected warning'}
Get-UpdateEventName $OwnedHome
foreach ($case in 'old','late','unsaved','stuck') {
    $script:DashboardsReopened=$false
    $script:ms=$script:sent=0
    $script:opened=''
    $result=Close-OwnedDashboard
    Open-ClosedDashboard
    Open-ClosedDashboard
    "$ms|$sent|$($result.Unsaved)|$($result.Stuck)|$opened!"
}
foreach ($word in '--page=settings --focus=save','--bounds=-5,-22,100,100 --reopened=2',
    '--page=history  --outside','--page=bad','--uninstall','--reopened=0','--settings --maximized') {
    $script:DashboardsReopened=$false
    $script:DashboardsAskedAt=[datetime]'2020-01-01'
    $script:DashboardsFallback=@()
    $script:opened=''
    [IO.File]::WriteAllText($note,$word)
    Open-ClosedDashboard
    "$word|$opened!"
}
"#);
    let mut expected = script.lines();
    assert_eq!(expected.next().unwrap(), name(tmp.0.to_str().unwrap()));
    let folder = tmp.folder();
    let mutex = tmp.lock();
    let guard = mutex.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    for case in ["old", "late", "unsaved", "stuck", "unknown"] {
        let desk = Desk {
            tmp: &tmp,
            time: Time::default(),
            case,
            sent: Cell::default(),
            active: Cell::default(),
            launches: RefCell::default(),
        };
        let client = Client(&desk);
        let site = Installation {
            proof: &proof,
            clock: &desk.time,
            catalog: &desk,
            search: Search {
                installer: 1,
                starter: None,
                cache: None,
            },
        };
        tmp.put(r"config\update-unsaved-7.txt", "stale");
        tmp.put(r"config\reopen-after-update-7.txt", "--settings");
        let mut closed = site
            .close_dashboards(&folder, &client, Purpose::Update, &mut Sink)
            .unwrap();
        assert!(!desk.active.get());
        assert!(!tmp.path(r"config\update-unsaved-7.txt").exists());
        closed.reopen(&client, true);
        assert!(closed.reopen(&client, false).is_empty());
        if case == "unknown" {
            assert!(!desk.sent.get());
            assert_eq!(closed.stuck, 1);
            continue;
        }
        let actual = format!(
            "{}|{}|{}|{}|{}!",
            desk.time.0.get(),
            u8::from(desk.sent.get()),
            closed.unsaved,
            closed.stuck,
            desk.launches.take().join(";")
        );
        assert_eq!(actual, expected.next().unwrap(), "{case}");
        if case == "unsaved" {
            for item in expected.clone().skip(1) {
                let (word, want) = item.split_once('|').unwrap();
                let args =
                    crate::windows::grammar::fresh("reopen-after-update-7.txt", word.as_bytes());
                assert_eq!(format!("{}!", args.unwrap_or_default().join(" ")), want);
            }
        }
    }
}

#[test]
fn closing_events_reset_even_on_an_early_return() {
    use car_platform::sync::{UpdateNotice, UpdateSignal};
    let name = format!(
        r"Local\car-deploy-signal-{}",
        car_platform::ipc_pipe::uuid4()
    );
    let receiver = UpdateNotice::listen(&name).unwrap();
    assert!(!receiver.raised());
    {
        let _signal = UpdateSignal::raise(&name).unwrap();
        assert!(receiver.raised());
    }
    assert!(!receiver.raised());
}

#[test]
fn closed_window_survives_failed_scan() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put(EXE, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let desk = Desk {
        tmp: &tmp,
        time: Time::default(),
        case: "changed",
        sent: Cell::default(),
        active: Cell::default(),
        launches: RefCell::default(),
    };
    let client = Client(&desk);
    let site = Installation {
        proof: &proof,
        catalog: &desk,
        clock: &desk.time,
        search: Search {
            installer: 1,
            starter: None,
            cache: None,
        },
    };
    let mut closed = site
        .close_dashboards(&folder, &client, Purpose::Update, &mut Sink)
        .unwrap();
    closed.reopen(&client, false);
    assert_eq!(
        desk.launches.take(),
        [format!("--page={}", crate::windows::protocol::PAGES[2])]
    );
}

/// An answer counts by not having been there before the question, whatever the clock says; one that was there and could
/// not be cleared counts for nothing.
#[test]
fn an_answer_is_told_from_an_older_note_without_the_clock() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put(EXE, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let mut opened = Vec::new();
    for case in ["late", "clock", "old"] {
        let desk = Desk {
            tmp: &tmp,
            time: Time::default(),
            case,
            sent: Cell::default(),
            active: Cell::default(),
            launches: RefCell::default(),
        };
        let client = Client(&desk);
        let site = Installation {
            proof: &proof,
            catalog: &desk,
            clock: &desk.time,
            search: Search {
                installer: 1,
                starter: None,
                cache: None,
            },
        };
        let _held = (case == "old").then(|| {
            let note = format!("config\\{}", file(false, 7));
            tmp.put(&note, "--settings");
            fs::OpenOptions::new()
                .read(true)
                .share_mode(3)
                .open(tmp.path(&note))
                .unwrap()
        });
        let mut closed = site
            .close_dashboards(&folder, &client, Purpose::Update, &mut Sink)
            .unwrap();
        closed.reopen(&client, true);
        opened.push(desk.launches.take());
    }
    assert_eq!(opened[0].len(), 1);
    assert_eq!(opened[0], opened[1]);
    assert_eq!(opened[2], [""; 0]);
}

/// What is said of each window is what happened to it, and no note of an answer is left for a later update.
#[test]
fn each_window_is_told_as_it_went_and_no_note_is_left() {
    let tmp = Scratch::new();
    tmp.put(CONFIG, "");
    tmp.put(EXE, "");
    let folder = tmp.folder();
    let lock = tmp.lock();
    let guard = lock.enter(|_| Ok(())).unwrap();
    let proof = guard
        .verify(&folder, Authority::Core(tmp.0.to_str().unwrap()))
        .unwrap();
    let page = format!("--page={}", crate::windows::protocol::PAGES[2]);
    let after = "--page=history --outside --after-update";
    // A window without a page that can be read opens on the overview, which is what no word means.
    for (case, said, opened) in [
        ("late", &[M::Closed][..], &[after][..]),
        ("old", &[M::LegacyClosed, M::Closed], &[&page]),
        ("bare", &[M::LegacyClosed, M::Closed], &[""]),
        ("unsaved", &[M::Unsaved], &[]),
        ("stuck", &[M::CloseFailed], &[]),
        ("unknown", &[M::CloseFailed], &[]),
    ] {
        let desk = Desk {
            tmp: &tmp,
            time: Time::default(),
            case,
            sent: Cell::default(),
            active: Cell::default(),
            launches: RefCell::default(),
        };
        let client = Client(&desk);
        let site = Installation {
            proof: &proof,
            catalog: &desk,
            clock: &desk.time,
            search: Search {
                installer: 1,
                starter: None,
                cache: None,
            },
        };
        let mut closed = site
            .close_dashboards(&folder, &client, Purpose::Update, &mut Sink)
            .unwrap();
        let told: Vec<_> = closed.messages.iter().map(|l| l.text.clone()).collect();
        let want: Vec<_> = said.iter().map(|m| m.line().text).collect();
        assert_eq!(told, want, "{case}");
        for text in &want {
            let words = text.trim_start().split_once("] ").unwrap().1.trim_start();
            assert!(SCRIPT.contains(words), "{words}");
        }
        closed.reopen(&client, true);
        closed.reopen(&client, true);
        assert_eq!(desk.launches.take(), opened, "{case}");
        for unsaved in [false, true] {
            assert!(!tmp.path(&format!("config\\{}", file(unsaved, 7))).exists());
        }
    }
}

/// A window is asked, or closed as a person closes it. Neither here nor in the call into Windows is it ever ended.
#[test]
fn no_dashboard_is_ended_by_force() {
    let ours = include_str!("../../src/windows/dashboard.rs");
    let theirs = include_str!("../../../car-platform/src/deployment/dashboard.rs");
    for text in [ours, theirs] {
        for word in ["terminate_", "TerminateProcess(", "taskkill", "kill("] {
            assert!(!text.contains(word), "{word}");
        }
    }
}

struct Sink;
impl crate::event::Output for Sink {
    fn emit(&mut self, _: crate::event::Event) -> Answer<()> {
        Ok(())
    }
}

/// The names one of the Rust window's lists holds (car-window/src/reopen.rs).
fn names(list: &str) -> Vec<&'static str> {
    let words = include_str!("../../../car-window/src/reopen.rs");
    let from = words.find(&format!("pub const {list}:")).unwrap();
    let body = &words[from..from + words[from..].find("];").unwrap()];
    body.split('"').skip(1).step_by(2).collect()
}

#[test]
fn a_record_opens_only_with_the_words_the_windows_own_parse_takes() {
    let (pages, sections) = (names("PAGES"), names("SECTIONS"));
    assert!(pages.contains(&"history") && sections.contains(&"appearance"));
    let mut accepted: Vec<String> = vec![];
    for page in &pages {
        accepted.push(format!("--page={page}"));
        accepted.push(format!("--focus=page.{page}"));
    }
    for section in &sections {
        accepted.push(format!("--section={section}"));
        accepted.push(format!("--focus=section.{section}"));
    }
    accepted.extend(
        [
            "--theme=system",
            "--theme=light",
            "--theme=dark",
            "--design=classic",
            "--design=plain",
            "--design=soft",
            "--settings",
            "--maximized",
            "--reopened=1",
            "--reopened=9",
            "--bounds=-120,0,1024,768",
            "--bounds=100,-32768,800,600",
            "--frame=7,0,7,7",
            "--focus=save",
            "--focus=start",
            "--focus=setting.notify_on_failure",
            "--page=history --section=general --bounds=10,20,800,600 --maximized --frame=8,0,8,8 --theme=dark --design=classic --reopened=2 --focus=page.history",
        ]
        .map(str::to_owned),
    );
    let refused = [
        "--uninstall",
        r"--uninstall C:\Users\ExampleUser",
        "--page=nowhere",
        "--page=History",
        "--settings=1",
        "--theme=blue",
        "--design=Soft",
        "--reopened=0",
        "--reopened=10",
        "--bounds=1,2,3",
        "--bounds=1,2,-3,4",
        "--frame=100,0,0,0",
        "--focus=setting.Name",
        "--focus=nowhere",
        "--reopened=\u{661}",
        "--page=history  --maximized",
        "--page=history --hook",
        "--page=history\n--uninstall",
        "-page=history",
        "--page=history;calc",
    ];
    let fresh =
        |line: &str| crate::windows::grammar::fresh("reopen-after-update-100.txt", line.as_bytes());
    for line in accepted {
        let words = fresh(&line).unwrap_or_else(|| panic!("{line}"));
        assert_eq!(words.join(" "), format!("{line} --after-update"));
    }
    for line in refused {
        assert!(fresh(line).is_none(), "{line}");
    }
}
