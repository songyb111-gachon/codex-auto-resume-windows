//! What tests/test_upgrade_handover.py's DashboardAfterUpdateTests held of closing the Dashboard, over
//! src/setup/rust/install.ps1, which does it before it takes an installation away: this installation's windows are asked
//! to close themselves, none is ended, and what each said is told apart. An update closes them and opens them again in the
//! setup program: car-deploy's tests of the Dashboard.
//!
//! The functions are lifted from the script by their names and run by Windows PowerShell with stand-in windows and a
//! scratch home: no Dashboard of this PC is looked for, asked or started.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;
const INSTALL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../src/setup/rust/install.ps1"
));
/// The installer's four reporting helpers, so a lifted block talks as it does in a run.
const VOICE: &str = r#"[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
function Step { param([string]$m) Write-Host ('  ' + $m) }
function Ok   { param([string]$m) Write-Host ('  [ok] ' + $m) }
function Warn { param([string]$m) Write-Host ('  [!]  ' + $m) }
function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }
"#;
/// From the line that begins `from` up to the next place `to` stands.
fn block(from: &str, to: &str) -> &'static str {
    let start = INSTALL.find(from).unwrap_or_else(|| panic!("no {from}"));
    let end = INSTALL[start..]
        .find(to)
        .unwrap_or_else(|| panic!("no {to} after {from}"));
    &INSTALL[start..start + end]
}
fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        // Two tests that begin in the same 100 ns read the same time.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let own = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!(
            "car-dashboard-update-{name}-{}-{own}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(folder.join("home").join("config")).unwrap();
        Scratch(folder)
    }
    fn home(&self) -> PathBuf {
        self.0.join("home")
    }
    /// The home's config folder's file names.
    fn config(&self) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(self.home().join("config"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name))
            .unwrap_or_default()
            .trim_start_matches('\u{feff}')
            .to_owned()
    }
    /// Runs `script` as a file and answers what it printed; it must end with 0.
    fn run(&self, script: &str, arguments: &[&str]) -> String {
        let probe = self.0.join("probe.ps1");
        std::fs::write(&probe, format!("\u{feff}{script}\n")).unwrap();
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let shell = Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let done = Command::new(shell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&probe)
            .args(arguments)
            .stdin(Stdio::null())
            .creation_flags(NO_WINDOW)
            .output()
            .expect("Windows PowerShell ran");
        let said = String::from_utf8_lossy(&done.stdout).into_owned();
        assert!(
            done.status.success(),
            "{said}{}",
            String::from_utf8_lossy(&done.stderr)
        );
        said
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let until = Instant::now() + Duration::from_secs(10);
        while std::fs::remove_dir_all(&self.0).is_err() && self.0.exists() && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// One run of Close-OwnedDashboard over stand-in windows (process id, selected tab, kind): a `new` window answers the
/// event by writing its reopen record and closing, an `unsaved` one writes that it keeps unsaved changes and stays, an
/// `old` one answers nothing and closes when asked to as a window is, a `stuck` one stays, a `hidden` one has no window.
struct Closed {
    result: String,
    sent: Vec<u32>,
    left: Vec<String>,
}
fn close(windows: &[(u32, &str, &str)]) -> Closed {
    let scratch = Scratch::new("close");
    let home = scratch.home();
    let asked = scratch.0.join("closed.txt");
    let fakes: Vec<_> = windows
        .iter()
        .map(|(id, page, kind)| {
            format!(
                "@{{ ProcessId = {id}; Page = {}; Kind = {}; Alive = $true }}",
                quoted(page),
                quoted(kind)
            )
        })
        .collect();
    let mut script = String::from(VOICE);
    script += block("function Resolve-Canonical {", "function Get-Edition {");
    script += block(
        "function Get-UpdateEventName {",
        "function Get-OwnedWatcherProcess {",
    );
    script += block("function Remove-OwnedItem {", "function Invoke-Setup {");
    let close = block("function Get-DashboardPage {", "function Invoke-Codex {");
    script += &close.replace(
        "[Windows.Automation.AutomationElement]::FromHandle($handle)",
        "$(Get-TabList $handle)",
    );
    script += include_str!("dashboard_after_update/tabs.ps1");
    script += &format!(
        r#"
$ErrorActionPreference = 'Stop'
$OwnedHome = {home}
$InstallHome = $OwnedHome
$script:DashboardsAskedAt = $null
$script:DashboardsFallback = @()
$exe = Join-Path $OwnedHome 'CodexAutoResumeSettings.exe'
$global:Fakes = @({fakes})
function Test-Signalled {{
    try {{ $e = [System.Threading.EventWaitHandle]::OpenExisting((Get-UpdateEventName $InstallHome)) }} catch {{ return $false }}
    try {{ return $e.WaitOne(0) }} finally {{ $e.Dispose() }}
}}
function Get-OwnedDashboardProcess {{
    foreach ($f in $global:Fakes) {{
        if (-not $f.Alive -or $null -eq $script:DashboardsAskedAt) {{ continue }}
        $config = Join-Path $InstallHome 'config'
        if (-not (Test-Signalled)) {{ continue }}
        if ($f.Kind -eq 'new') {{ Set-Content -LiteralPath (Join-Path $config ('reopen-after-update-' + $f.ProcessId + '.txt')) -Value '--page=history'; $f.Alive = $false }}
        if ($f.Kind -eq 'unsaved') {{ Set-Content -LiteralPath (Join-Path $config ('update-unsaved-' + $f.ProcessId + '.txt')) -Value 'unsaved' }}
    }}
    return ,@($global:Fakes | Where-Object {{ $_.Alive }} | ForEach-Object {{ [pscustomobject]@{{ ProcessId = $_.ProcessId; ExecutablePath = $exe }} }})
}}
function Close-DashboardWindow {{
    param([int]$ProcessId)
    Add-Content -LiteralPath {asked} -Value $ProcessId
    $f = @($global:Fakes | Where-Object {{ $_.ProcessId -eq $ProcessId }})[0]
    if ($f.Kind -eq 'hidden') {{ return $false }}
    if ($f.Kind -ne 'stuck') {{ $f.Alive = $false }}
    return $true
}}
$r = Close-OwnedDashboard -AnswerSeconds 1 -CloseSeconds 1
if ($script:queried) {{ throw 'unexpected process query' }}
'unsaved=' + $r.Unsaved + ' stuck=' + $r.Stuck + ' fallback=[' + (@($r.Fallback) -join ',') + '] ' + @($r.Fallback).Count + ' kept=[' + (@($script:DashboardsFallback) -join ',') + '] asked=' + ($null -ne $script:DashboardsAskedAt) + ' signalled=' + (Test-Signalled)
"#,
        home = quoted(&home.to_string_lossy()),
        asked = quoted(&asked.to_string_lossy()),
        fakes = fakes.join(", ")
    );
    let said = scratch.run(&script, &[]);
    Closed {
        result: said.lines().last().unwrap_or_default().trim().to_owned(),
        sent: scratch
            .read("closed.txt")
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect(),
        left: scratch
            .config()
            .into_iter()
            .filter(|n| n.starts_with("update-unsaved-"))
            .collect(),
    }
}

#[test]
fn a_dashboard_of_an_earlier_version_is_closed_as_a_window_is() {
    let closed = close(&[
        (101, "pending", "old"),
        (102, "", "old"),
        (103, "history", "new"),
    ]);
    assert_eq!(
        closed.sent,
        [101, 102],
        "only the windows that said nothing are sent WM_CLOSE"
    );
    // The page each stood on, the event let go again, and nothing left in config.
    assert_eq!(
        closed.result,
        "unsaved=0 stuck=0 fallback=[pending,] 2 kept=[pending,] asked=True signalled=False"
    );
    assert!(closed.left.is_empty());
}

#[test]
fn unsaved_changes_are_said_only_of_a_window_that_said_so() {
    let mut closed = close(&[
        (201, "x", "unsaved"),
        (202, "x", "stuck"),
        (203, "x", "hidden"),
    ]);
    closed.sent.sort();
    assert_eq!(closed.sent, [202, 203]);
    assert_eq!(
        closed.result,
        "unsaved=1 stuck=2 fallback=[] 0 kept=[] asked=True signalled=False"
    );
    assert!(closed.left.is_empty(), "the answers are removed once read");
    let none = close(&[]);
    assert_eq!(
        none.result, "unsaved=0 stuck=0 fallback=[] 0 kept=[] asked=False signalled=False",
        "nothing open, nothing asked"
    );
    assert!(none.sent.is_empty());
}

#[test]
fn the_dashboard_is_asked_before_anything_is_removed_and_never_ended() {
    // Asked through its own close - the event, held by the runs above, and WM_CLOSE for a window that does not answer -
    // and never ended from outside; ten seconds for an answer and twenty for the close, no minute's wait.
    let asked = block("function Get-UninstallBlocker {", "function Invoke-Codex {");
    assert!(asked.contains("$closed = Close-OwnedDashboard"));
    let close = block("function Close-OwnedDashboard {", "function Invoke-Codex {");
    assert!(close.contains("param([int]$AnswerSeconds = 10, [int]$CloseSeconds = 20)"));
    assert!(!asked.contains("AddSeconds(60)") && !close.contains("AddSeconds(60)"));
    let fallback = block(
        "function Close-DashboardWindow {",
        "function Close-OwnedDashboard {",
    );
    assert!(fallback.contains("$process.CloseMainWindow()"));
    for kill in ["Stop-Process", "Kill(", "taskkill", ".Kill"] {
        for part in [asked, close, fallback] {
            assert!(!part.contains(kill), "{kill}");
        }
    }
}

#[test]
fn only_selected_dashboard_tabs_supply_pages() {
    let closed = close(&[
        (301, "overview", "old"),
        (302, "pending", "old"),
        (303, "history", "old"),
        (304, "statistics", "old"),
        (305, "diagnostics", "old"),
        (306, "settings", "old"),
        (307, "Pending", "old"),
        (308, "pending;calc", "old"),
        (309, "", "old"),
    ]);
    let pages = "overview,pending,history,statistics,diagnostics,settings,,,";
    assert_eq!(
        closed.result,
        format!("unsaved=0 stuck=0 fallback=[{pages}] 9 kept=[{pages}] asked=True signalled=False")
    );
}
