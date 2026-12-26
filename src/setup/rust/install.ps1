<#
    Installer for codex-auto-resume-windows, from v0.6.27: the Rust payload (PLAN 6.1).

    It deploys a self-contained payload: the Rust core (app\bin\codex-auto-resume.exe) and the
    C# window. Nothing here runs Python. runtime\python.exe and pythonw.exe are car-legacy, the
    stand-ins every earlier version's updater and registration starts (D9), and
    app\scripts\plugin_setup.py a content-free stub; both stay in the installation, since an
    earlier version's updater reads the installed version only where runtime\python.exe is.
    There is no network requirement and no administrator requirement, and it registers nothing
    outside the current user.

    It is v0.6.26's installer with the core's program where that one ran plugin_setup.py, and
    it moves a Python installation over (PLAN 6.2-6.5): the Python watcher is stopped by its own
    engine and the Rust one takes the same mutex; state and settings stay as they are (D13); the
    core's setup registers the start at sign-in and the link handler on the Rust programs; the
    Python runtime that was here goes only once the new setup has run, and where that setup does
    not complete, the Python version is put back as it was and its watcher started again.

    Re-running it is the upgrade and the repair path. Runtime state - settings, pending
    recoveries, retry budgets and logs - lives beside the installation and is never
    touched here; only the program files are replaced.

    An archive of the other edition from the one installed replaces it only when that was
    asked for: -AllowEditionChange, which Install.cmd passes after a y/N answer and the
    bootstrap only after -Edition and -Force. Without it this says what the change would
    keep and change, and stops with 14 before anything is moved.
#>
[CmdletBinding()]
param(
    [switch]$SkipStartup,        # install, but do not run at Windows sign-in
    [switch]$Uninstall,          # remove the program, keeping settings and pending state
    [switch]$Purge,              # with -Uninstall: also delete settings, state and logs
    [switch]$AllowEditionChange, # replace the installed edition with this archive's other one
    [switch]$DeleteSavedAccounts, # with -AllowEditionChange to the standard edition: also delete the saved Codex accounts
    [switch]$Silent,             # for Install.cmd and Uninstall.cmd, which ask nothing and wait for no key with it
    [switch]$DesktopShortcut,    # make this installation's shortcut on the Desktop; with neither, it is left as it is
    [switch]$NoDesktopShortcut,  # remove it, if it is this installation's
    [string]$PluginName      = 'codex-auto-resume',
    [string]$MarketplaceName = 'codex-auto-resume-windows'
)

# Every published bootstrap from v0.5.2 to v0.6.10 passes its -NoStartup in an array splatted
# into this script: `$arguments += '-SkipStartup'; & $installer @arguments`. An array binds by
# position, so the word lands in the first positional parameter, $PluginName, and -SkipStartup
# stays off. Those bootstraps are still installed, and `-Update -NoStartup` makes one of them
# download this release and run this script that way: without this, the update registered the
# sign-in start the person had asked it not to, and gave Codex a plugin named -SkipStartup.
# The word is read back as the switch it meant. Not refused: a refusal here would fail every
# such update outright, for a word whose meaning is not in doubt.
if ($PluginName -ieq '-SkipStartup') {
    $SkipStartup = [switch]$true
    $PluginName = 'codex-auto-resume'
}

$ErrorActionPreference = 'Stop'
$script:Failed = $false
# Text in and out as UTF-8. The setup step's lines are UTF-8 (the core writes UTF-8, as plugin_setup.py reconfigured its
# streams to), and PowerShell 5.1 decodes a program's output by [Console]::OutputEncoding - the console's code
# page, 949 on a Korean Windows - so its Korean lines arrived as broken characters (issue #33). The Dashboard
# reads this script's output as UTF-8 too. A process with no console to set is no failure.
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }

function Step { param([string]$m) Write-Host ('  ' + $m) }
function Ok   { param([string]$m) Write-Host ('  [ok] ' + $m) }
function Warn { param([string]$m) Write-Host ('  [!]  ' + $m) -ForegroundColor Yellow }
function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) -ForegroundColor Red; $script:Failed = $true }

# ----------------------------------------------------------------------- inside another app (v0.6.17)
# A process descended from an MSIX app - the Codex app (OpenAI.Codex), Claude desktop - writes HKCU and %APPDATA%
# into that app's private view, which Windows itself never reads (measured 2026-10-19). Run by an agent inside one
# of them, this installer would put the entry in Settings > Apps, the Run value, the notifications' identity, the
# link handler and the Start menu shortcut where Windows never looks. Nothing in this process tells - not its
# package, token or job - but a live ancestor with package identity does, walked parent by parent with a
# creation-time guard against a reused process id; gui/HostApp.cs makes the same decision for the Dashboard and the
# setup programs. Inside, this script runs again outside through WMI's Win32_Process.Create - the WMI service
# creates the process, with this run's environment and parameters and CODEX_AUTO_RESUME_OUTSIDE=1, which stops a
# second relaunch - passes on what that run prints as it prints it, and ends with its exit code. Where it cannot
# get out, it carries on and says once what will stay inside the app.

# >>> the outside gate: the same text in scripts/bootstrap.ps1, which runs the installation's setup itself in its
# repair branch. Both scripts ship in every archive but neither can find the other from every place it runs (the kept
# uninstaller, Codex's plugin copy), so each carries it, and tests/test_host_app.py holds the two copies equal.
# Opens a process for limited query: its creation time (FILETIME; 0 where it cannot be opened) and its package
# family name (null without package identity).
$script:HostAppSource = @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace CodexAutoResumeInstall
{
    public static class HostApp
    {
        [DllImport("kernel32.dll", ExactSpelling = true)]
        static extern IntPtr OpenProcess(uint access, bool inherit, int process);
        [DllImport("kernel32.dll", ExactSpelling = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        static extern bool GetProcessTimes(IntPtr process, out long created, out long exited, out long kernel, out long user);
        [DllImport("kernel32.dll", ExactSpelling = true, CharSet = CharSet.Unicode)]
        static extern int GetPackageFamilyName(IntPtr process, ref uint length, StringBuilder name);
        [DllImport("kernel32.dll", ExactSpelling = true, CharSet = CharSet.Unicode)]
        static extern int GetCurrentPackageFamilyName(ref uint length, StringBuilder name);
        [DllImport("kernel32.dll", ExactSpelling = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        static extern bool CloseHandle(IntPtr handle);

        public static long Open(int id, bool self, out string package)
        {
            package = null;
            IntPtr handle = OpenProcess(0x1000, false, id);
            if (handle == IntPtr.Zero) return 0;
            try
            {
                long created, exited, kernel, user;
                if (!GetProcessTimes(handle, out created, out exited, out kernel, out user)) return 0;
                var name = new StringBuilder(256);
                uint length = (uint)name.Capacity;
                int answer = self ? GetCurrentPackageFamilyName(ref length, name) : GetPackageFamilyName(handle, ref length, name);
                if (answer == 0 && name.Length > 0) package = name.ToString();
                return created;
            }
            finally
            {
                CloseHandle(handle);
            }
        }
    }
}
'@

function Find-PackagedAncestor {
    <#
        The package family name of this process, or of its nearest live ancestor that has one, or $null: the
        decision over a process table, `$Table[pid] = @{ Parent; Created; Package }`. The walk stops - outside -
        where a parent is not in the table or could not be opened (Created 0), where a parent was created after its
        child (its id was reused), on a cycle, and after 32 steps. Pure, so a test can feed it a table of its own.
    #>
    param([hashtable]$Table, [int]$Self)
    $row = $Table[$Self]
    if ($null -eq $row) { return $null }
    if ($row.Package) { return [string]$row.Package }
    $seen = @{ $Self = $true }
    for ($step = 0; $step -lt 32; $step++) {
        $id = [int]$row.Parent
        $parent = $Table[$id]
        if ($null -eq $parent -or -not $parent.Created) { return $null }
        if ($seen.ContainsKey($id)) { return $null }
        $seen[$id] = $true
        if ([long]$parent.Created -gt [long]$row.Created) { return $null }
        if ($parent.Package) { return [string]$parent.Package }
        $row = $parent
    }
    return $null
}

function Get-ProcessTable {
    # This process and its ancestors as far as the walk can go, for Find-PackagedAncestor.
    param([int]$Self)
    Add-Type -TypeDefinition $script:HostAppSource -ErrorAction Stop
    $parents = @{}
    foreach ($process in @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction Stop)) {
        $parents[[int]$process.ProcessId] = [int]$process.ParentProcessId
    }
    $table = @{}
    $id = $Self
    for ($step = 0; $step -le 33 -and $parents.ContainsKey($id) -and -not $table.ContainsKey($id); $step++) {
        $package = $null
        $created = [CodexAutoResumeInstall.HostApp]::Open($id, ($id -eq $Self), [ref]$package)
        $table[$id] = @{ Parent = $parents[$id]; Created = $created; Package = $package }
        if (-not $created) { break }
        $id = $parents[$id]
    }
    return $table
}

function Get-OutsideSource {
    <#
        What the run outside executes: the same text on every run, whatever it is asked to do - no value is ever part
        of it (STANDARDS D8). What it is to do comes in its environment as the CODEX_AUTO_RESUME_RELAY_* variables
        Get-OutsideVariables writes, each value UTF-8 in base64, and it takes them out of its environment before
        anything else runs. It then runs the script or program by its full path with the switches and the named
        values, then the arguments as they are, with the chosen variables set, everything it prints appended line by
        line to the log as it prints it, and its exit code written to the code file last.
    #>
    return @(
        '$ErrorActionPreference = ''Continue'''
        '$relayText = New-Object System.Text.UTF8Encoding $false'
        '$relay = @{}'
        'foreach ($relayName in @([Environment]::GetEnvironmentVariables().Keys | ForEach-Object { [string]$_ })) {'
        '    if (-not $relayName.StartsWith(''CODEX_AUTO_RESUME_RELAY_'', [StringComparison]::OrdinalIgnoreCase)) { continue }'
        '    try { $relay[$relayName.Substring(24)] = $relayText.GetString([Convert]::FromBase64String([string][Environment]::GetEnvironmentVariable($relayName))) } catch { }'
        '    [Environment]::SetEnvironmentVariable($relayName, $null)'
        '}'
        '$relayLog = [string]$relay[''LOG'']'
        '$relayCode = 1'
        'try {'
        '    $relayNamed = @{}'
        '    for ($relayIndex = 0; $relayIndex -lt [int]$relay[''SWITCHES'']; $relayIndex++) { $relayNamed[[string]$relay[''SWITCH_'' + $relayIndex]] = $true }'
        '    for ($relayIndex = 0; $relayIndex -lt [int]$relay[''VALUES'']; $relayIndex++) { $relayNamed[[string]$relay[''VALUE_NAME_'' + $relayIndex]] = [string]$relay[''VALUE_'' + $relayIndex] }'
        '    $relayRest = @(for ($relayIndex = 0; $relayIndex -lt [int]$relay[''ARGUMENTS'']; $relayIndex++) { [string]$relay[''ARGUMENT_'' + $relayIndex] })'
        '    for ($relayIndex = 0; $relayIndex -lt [int]$relay[''VARIABLES'']; $relayIndex++) { [Environment]::SetEnvironmentVariable([string]$relay[''VARIABLE_NAME_'' + $relayIndex], [string]$relay[''VARIABLE_'' + $relayIndex]) }'
        '    & ([string]$relay[''SCRIPT'']) @relayNamed @relayRest *>&1 | ForEach-Object { [IO.File]::AppendAllText($relayLog, [string]$_ + "`r`n", $relayText) }'
        '    $relayCode = $LASTEXITCODE'
        '    if ($null -eq $relayCode) { $relayCode = 0 }'
        '} catch { [IO.File]::AppendAllText($relayLog, [string]$_ + "`r`n", $relayText) }'
        '[IO.File]::WriteAllText([string]$relay[''CODE''], [string]$relayCode)'
        'exit $relayCode'
    ) -join "`r`n"
}

function Get-OutsideVariables {
    <#
        What the run outside is to do, as "NAME=value" lines for its environment block - the CODEX_AUTO_RESUME_RELAY_*
        variables Get-OutsideSource reads, each value UTF-8 in base64, so no character of one is read as anything but
        itself: $Script - a script or a program - by its full path with $Switches and $Values, then $Arguments as they
        are, with $Environment's variables set (this process's own reach it anyway), what it prints appended to $Log
        and its exit code written to $CodeFile.
    #>
    param([string]$Script, [string[]]$Switches, [hashtable]$Values, [string[]]$Arguments, [string]$Log, [string]$CodeFile,
          [hashtable]$Environment)
    $given = [ordered]@{ SCRIPT = $Script; LOG = $Log; CODE = $CodeFile }
    $count = 0
    foreach ($name in $Switches) { $given['SWITCH_' + $count] = $name; $count++ }
    $given['SWITCHES'] = $count
    $count = 0
    if ($Values) {
        foreach ($name in @($Values.Keys | Sort-Object)) {
            $given['VALUE_NAME_' + $count] = $name
            $given['VALUE_' + $count] = $Values[$name]
            $count++
        }
    }
    $given['VALUES'] = $count
    $count = 0
    foreach ($argument in $Arguments) { $given['ARGUMENT_' + $count] = $argument; $count++ }
    $given['ARGUMENTS'] = $count
    $count = 0
    if ($Environment) {
        foreach ($name in @($Environment.Keys | Sort-Object)) {
            $given['VARIABLE_NAME_' + $count] = $name
            $given['VARIABLE_' + $count] = $Environment[$name]
            $count++
        }
    }
    $given['VARIABLES'] = $count
    $utf8 = New-Object System.Text.UTF8Encoding $false
    return [string[]]@(foreach ($key in $given.Keys) {
        'CODEX_AUTO_RESUME_RELAY_' + $key + '=' + [Convert]::ToBase64String($utf8.GetBytes([string]$given[$key]))
    })
}

function Send-OutsideLines {
    # The whole lines the run outside has added to $Log since byte $From, printed here; where it has got to. -All
    # prints a last line that has no line end too.
    param([string]$Log, [long]$From, [switch]$All)
    if (-not (Test-Path -LiteralPath $Log)) { return $From }
    $stream = $null
    $bytes = $null
    $read = 0
    try {
        $stream = New-Object System.IO.FileStream($Log, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read,
                                                  ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
        if ($stream.Length -le $From) { return $From }
        $null = $stream.Seek($From, [System.IO.SeekOrigin]::Begin)
        $bytes = New-Object byte[] ([int]($stream.Length - $From))
        $read = $stream.Read($bytes, 0, $bytes.Length)
    } catch {
        return $From
    } finally {
        if ($stream) { $stream.Dispose() }
    }
    $end = $read
    if (-not $All) { $end = [Array]::LastIndexOf($bytes, [byte]10, [Math]::Max(0, $read - 1)) + 1 }
    if ($end -le 0) { return $From }
    $lines = @([System.Text.Encoding]::UTF8.GetString($bytes, 0, $end) -split "`r`n|`n")
    if ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -eq '') { $lines = @($lines | Select-Object -First ($lines.Count - 1)) }
    foreach ($line in $lines) { Write-Host $line }
    return $From + $end
}

function Invoke-Outside {
    <#
        Runs $Source in Windows PowerShell outside every app's private view: created by WMI's Win32_Process.Create,
        with this run's environment, $Variables (Get-OutsideVariables) and CODEX_AUTO_RESUME_OUTSIDE=1, its console
        hidden (SW_HIDE: WMI refuses CREATE_NO_WINDOW), in this run's folder. Passes on what it writes to $Log as it
        writes it, and returns its exit code once it has ended - or $null where it could not be started.
        $Source goes to it as a file, outside.ps1 beside $Log in this run's own folder (removed with that folder),
        written afresh from the constant each run and started with -File: never as base64 on the command line, the
        hidden encoded shape antivirus heuristics block (issue #65). -ExecutionPolicy Bypass lets the unsigned file
        run where it was already on this command line; the values stay in the environment block alone.
    #>
    param([string]$Source, [string[]]$Variables, [string]$Log, [string]$CodeFile)
    $powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $sourceFile = Join-Path (Split-Path -Parent $Log) 'outside.ps1'
    [System.IO.File]::WriteAllText($sourceFile, $Source, (New-Object System.Text.UTF8Encoding $true))
    $line = '"' + $powershell + '" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + $sourceFile + '"'
    # This run's own CODEX_AUTO_RESUME_RELAY_* variables, if it has any, are not the run outside's: $Variables are.
    $environment = @(foreach ($variable in [Environment]::GetEnvironmentVariables().GetEnumerator()) {
        $name = [string]$variable.Key
        if ($name -ne 'CODEX_AUTO_RESUME_OUTSIDE' -and
            -not $name.StartsWith('CODEX_AUTO_RESUME_RELAY_', [StringComparison]::OrdinalIgnoreCase)) {
            $name + '=' + [string]$variable.Value
        }
    }) + 'CODEX_AUTO_RESUME_OUTSIDE=1' + @(foreach ($entry in $Variables) { [string]$entry })
    $startup = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{
        ShowWindow = [uint16]0; EnvironmentVariables = [string[]]$environment }
    $created = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -ErrorAction Stop -Arguments @{
        CommandLine = $line; CurrentDirectory = [Environment]::CurrentDirectory; ProcessStartupInformation = $startup }
    if ($created.ReturnValue -ne 0 -or -not $created.ProcessId) { return $null }
    $id = [int]$created.ProcessId
    $process = $null
    try { $process = [System.Diagnostics.Process]::GetProcessById($id); $null = $process.Handle } catch { $process = $null }
    $position = [long]0
    while ($true) {
        if ($process) { $ended = $process.HasExited }
        else { $ended = (Test-Path -LiteralPath $CodeFile) -or -not (Get-Process -Id $id -ErrorAction SilentlyContinue) }
        $position = Send-OutsideLines -Log $Log -From $position
        if ($ended) { break }
        Start-Sleep -Milliseconds 200
    }
    $null = Send-OutsideLines -Log $Log -From $position -All
    $said = $null
    try { $said = [System.IO.File]::ReadAllText($CodeFile).Trim() } catch { $said = $null }
    $code = 0
    if ([int]::TryParse([string]$said, [ref]$code)) { return $code }
    return 1
}

function Resolve-OutsideRun {
    <#
        Whether this run goes on here: $null, or the exit code of the run outside that did its work instead. A run
        CODEX_AUTO_RESUME_OUTSIDE=1 marks is one: it never relaunches, and the mark goes no further than it.
    #>
    param([string]$Script, [string[]]$Switches, [hashtable]$Values, [string[]]$Arguments, [hashtable]$Environment)
    if ($env:CODEX_AUTO_RESUME_OUTSIDE -eq '1') {
        $env:CODEX_AUTO_RESUME_OUTSIDE = $null
        return $null
    }
    $app = $null
    try { $app = Find-PackagedAncestor -Table (Get-ProcessTable -Self $PID) -Self $PID } catch { $app = $null }
    if (-not $app) { return $null }
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) ('CodexAutoResume-Outside-' + [guid]::NewGuid().ToString('N').Substring(0, 16))
    $code = $null
    try {
        $null = New-Item -ItemType Directory -Path $folder -ErrorAction Stop
        $log = Join-Path $folder 'output.txt'
        $codeFile = Join-Path $folder 'code.txt'
        $variables = Get-OutsideVariables -Script $Script -Switches $Switches -Values $Values -Arguments $Arguments `
                                          -Log $log -CodeFile $codeFile -Environment $Environment
        $code = Invoke-Outside -Source (Get-OutsideSource) -Variables $variables -Log $log -CodeFile $codeFile
    } catch {
        $code = $null
    } finally {
        Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $code) { return $code }
    $name = $app
    if ($app.LastIndexOf('_') -gt 0) { $name = $app.Substring(0, $app.LastIndexOf('_')) }
    Warn ('This may be running inside ' + $name + '. A program started from the Codex app, Claude or another app ' +
          'installed as a package can be, and Windows then keeps what it registers inside that app: the entry in ' +
          'Settings > Apps, the start at sign-in, the notifications'' name, the link handler and the Start menu ' +
          'entry. If Settings > Apps lacks the entry or it does not start at sign-in, open the Dashboard from the ' +
          'Start menu and choose Repair installation.')
    return $null
}
# <<< the outside gate

if ($DesktopShortcut -and $NoDesktopShortcut) {
    Fail '-DesktopShortcut and -NoDesktopShortcut ask for opposite things; nothing was changed.'
    exit 1
}

$outsideSwitches = @(foreach ($name in 'SkipStartup', 'Uninstall', 'Purge', 'AllowEditionChange', 'Silent',
                                       'DesktopShortcut', 'NoDesktopShortcut', 'DeleteSavedAccounts') {
    if (Get-Variable -Name $name -ValueOnly) { $name }
})
$outsideCode = Resolve-OutsideRun -Script $PSCommandPath -Switches $outsideSwitches `
                                  -Values @{ PluginName = $PluginName; MarketplaceName = $MarketplaceName }
if ($null -ne $outsideCode) { exit $outsideCode }

# The setup window's progress lines (Progress), read once - after the outside gate, so a run outside gets the variable
# with the rest of this run's environment - and then taken out of it: what this run starts that lives on (the watcher,
# the Dashboard it opens again) never inherits it. The setup step and the health check get it back for their own call
# (Invoke-Setup).
$script:ProgressLines = $env:CODEX_AUTO_RESUME_PROGRESS_LINES -ceq '1'
$script:ProgressSaid = @{}
# Why the program asked last did not start, or $null (Write-EngineRefusal), and the reasons already said.
$script:StartRefused = $null
$script:RefusalsSaid = @{}
$env:CODEX_AUTO_RESUME_PROGRESS_LINES = $null
# Whether a person has just answered "Run at Windows sign-in" in the setup window (build/setup/Setup.cs), which alone says
# so: this run's -SkipStartup, or its absence, is then that answer. In every other run nobody was asked, and what is
# known of an earlier choice counts (Get-SignInLeft). Read once, as the counts are.
$script:SignInAnswered = $env:CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED -ceq '1'
$env:CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED = $null
# What the setup program answered before it started this script (car-bin's module answers): the root the new core said is ours,
# and that core's own path. Read here once and taken out of the environment at once, for the same reason as the counts;
# believed only where Get-SetupClaim agrees, below the lock.
$script:SetupClaimedHome = $env:CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME
$script:SetupClaimedCore = $env:CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE
$script:SetupClaimedToken = $env:CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN
$env:CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME = $null
$env:CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE = $null
$env:CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN = $null
$script:SetupClaim = $null
$script:EngineUnproven = $false

# One installation at a time. There are three routes in - a double-clicked Install.cmd,
# an upgrade, and the Codex plugin's bootstrap - and two of them running together would
# copy over each other's half-written payload and race on the same plugin cache.
#
# The mutex is not released explicitly. This script has many exit points, and Windows
# releases a mutex when the owning process ends, which for an installer is moments after
# the last of them. A previous run that was killed leaves it abandoned rather than held:
# WaitOne then throws instead of returning, and an abandoned lock means the holder is
# gone, so it is taken rather than treated as contention.
$script:InstallLock = New-Object System.Threading.Mutex($false, 'Local\CodexAutoResume.Install')
$held = $false
try { $held = $script:InstallLock.WaitOne(0) }
catch [System.Threading.AbandonedMutexException] { $held = $true }
if (-not $held) {
    Fail 'Another Codex Auto Resume installation is already running.'
    Write-Host '       Wait for it to finish, then run this again.'
    exit 1
}

# The same override the Python side honours. It exists for a machine whose profile is
# not where the state should live, and the two have to agree about it: the installer
# deploying to one home while setup configures another is exactly the split this
# release removes.
$InstallHome = $env:CODEX_AUTO_RESUME_PLUGIN_HOME
if ([string]::IsNullOrWhiteSpace($InstallHome)) {
    $InstallHome = Join-Path $env:USERPROFILE '.codex-auto-resume'
}
$AppDir      = Join-Path $InstallHome 'app'
$RunDir      = Join-Path $InstallHome 'runtime'
$ChosenRuntimes = Join-Path $InstallHome 'runtimes'
# The longest the uninstall waits for Codex to list its plugins (v0.6.27-beta.4, the maintainer's decision 6 of 2026-12-10):
# the beta's live acceptance measured 135.7 s and about 150 s for one `codex plugin list --json`, and v0.6.26 waited
# without a limit (Invoke-Codex's $script:CodexWaitSeconds, Get-InstalledPluginSource).
$CodexListSeconds = 300
$script:CodexWaitSeconds = 0
# Where Codex keeps its copy of this plugin. The MCP launcher runs from there rather than
# from the installation, so recognising our own process needs both roots.
$codexHomeDir = $env:CODEX_HOME
if ([string]::IsNullOrWhiteSpace($codexHomeDir)) { $codexHomeDir = Join-Path $env:USERPROFILE '.codex' }
$PluginCacheRoot = Join-Path (Join-Path (Join-Path $codexHomeDir 'plugins') 'cache') $MarketplaceName
$Payload     = Join-Path (Split-Path -Parent $PSScriptRoot) 'payload'
# The Rust core (PLAN 1.7): every command this script asks of the installation, and of this archive's copy of it.
$Core        = Join-Path $AppDir 'bin\codex-auto-resume.exe'
$PayloadCore = Join-Path $Payload 'app\bin\codex-auto-resume.exe'
# car-legacy's console stand-in in a Rust installation; a Python version's own interpreter in the one being replaced.
$Python      = Join-Path $RunDir 'python.exe'
# What a run that does not finish leaves behind, so the next one can tell a program
# directory that was moved aside from one that was only ever a leftover. It lives at the
# installation root and nowhere else: `config\` and `logs\` hold the user's settings and
# recovery history, and an installer has no business writing its own bookkeeping there.
# The name says whose it is, so whoever finds it knows what they are looking at.
$Journal     = Join-Path $InstallHome '.codex-auto-resume-install-journal.json'

function Quote-Argument {
    <#
        Quote one argument the way CommandLineToArgvW will read it back.

        Start-Process joins -ArgumentList with single spaces and quotes nothing, so an
        installation home containing a space - `C:\Users\Example User\...`, or a profile
        under a folder like `OneDrive - Company` - arrives at codex as two arguments, so
        the marketplace path is wrong and the plugin is never registered. The registry
        side has had this exactly right since v0.5.0 (startup.quote_argument, with the
        same backslash rule); this side had not, and warned rather than failing, so the
        run still ended with "Installed and running."

        The backslash rule is the documented one: a run of backslashes matters only
        immediately before a quote, where it has to be doubled.
    #>
    param([string]$Value)
    $quoted = New-Object System.Text.StringBuilder
    [void]$quoted.Append('"')
    $slashes = 0
    foreach ($ch in $Value.ToCharArray()) {
        if ($ch -eq '\') { $slashes++; continue }
        if ($ch -eq '"') {
            [void]$quoted.Append('\' * ($slashes * 2 + 1)).Append('"')
        } else {
            [void]$quoted.Append('\' * $slashes).Append($ch)
        }
        $slashes = 0
    }
    [void]$quoted.Append('\' * ($slashes * 2)).Append('"')
    return $quoted.ToString()
}

function Resolve-Canonical {
    <#
        One spelling for one location, with every reparse point followed.

        Ownership is decided by comparing paths, so the comparison has to survive the
        several names Windows will hand out for the same directory: an 8.3 short name, a
        different case, a junction, a `\\?\` extended-length prefix (which `codex plugin
        list --json` returns and `marketplace list --json` does not). `GetFullPath` alone
        normalises separators and nothing else, so a junction pointing out of the
        installation would still read as inside it.

        Returns $null when the path cannot be resolved. Callers treat that as "not ours".
    #>
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
    $text = $Path
    if ($text.StartsWith('\\?\UNC\')) { $text = '\\' + $text.Substring(8) }
    elseif ($text.StartsWith('\\?\')) { $text = $text.Substring(4) }
    try { $text = [IO.Path]::GetFullPath($text) } catch { return $null }

    # Resolve component by component, from the root down. Resolving only the leaf is not
    # enough: `<home>\escape\keep.txt` has no reparse point at `keep.txt`, so a leaf-only
    # resolver reports it as living under `<home>` while it actually lives wherever
    # `escape` points. A directory in the middle of the path is exactly where a junction
    # is useful to whoever placed it.
    $root = [IO.Path]::GetPathRoot($text)
    $rest = $text.Substring($root.Length)
    $current = $root.TrimEnd('\')
    if ($current -eq '') { $current = $root }
    foreach ($part in $rest.Split([char]'\', [StringSplitOptions]::RemoveEmptyEntries)) {
        $current = Join-Path $current $part
        try {
            $item = Get-Item -LiteralPath $current -Force -ErrorAction Stop
            # Windows PowerShell can return no object for a missing literal
            # component below a directory containing square brackets.
            if ($null -eq $item) { continue }
        } catch {
            continue        # not on disk yet; the remaining components are literal
        }
        $guard = 0
        while ($item.LinkType -and $item.Target -and $guard -lt 16) {
            $target = @($item.Target)[0]
            try { $item = Get-Item -LiteralPath $target -Force -ErrorAction Stop } catch { break }
            $guard++
        }
        $current = $item.FullName
    }
    return $current.TrimEnd('\')
}

function Test-PathInside {
    <#
        True when Child is Parent, or lives under it, after both are canonicalised.

        Used for every destructive decision in this file: which directories may be
        deleted, which running processes may be stopped, which marketplace may be
        removed. One implementation, so there is one thing to be right about.
    #>
    param([string]$Child, [string]$Parent)
    $c = Resolve-Canonical $Child
    $p = Resolve-Canonical $Parent
    if (-not $c -or -not $p) { return $false }
    if ($c -eq $p) { return $true }
    return $c.StartsWith($p + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)
}

function Get-SetupClaim {
    <#
        The installation root the setup program had the new core claim before it started this script, or $null, and then
        this script asks the core itself, as it does on every other way in (an older bootstrap, Install.cmd by itself).

        Nothing is believed for being in a variable. It must be the setup program's own run: the token it wrote beside the
        marker (.setup-claim) must be the one it handed on - and that file is read once and taken away here whatever it
        says, so a pair a person's shell or a bootstrap inherited is never an answer, and that run asks the core, Codex and
        the engine before a file moves, as every run without the setup program does. The core that answered must be this
        archive's own, the root the one this run installs into, and the root's marker - which claim-home writes, and which
        is what makes a root ours - must be there now, under this run's own lock: a plain file in a plain folder, no link
        at either. Only then is there nothing left to ask: the core would answer "owned" for that marker
        (config.Paths.owns), and setup-answers asked whether Codex takes plugins before it claimed.
    #>
    param([string]$ClaimedHome, [string]$ClaimedCore, [string]$ClaimedToken, [string]$OwnHome, [string]$OwnCore)
    $written = $null
    $tokenFile = Join-Path $OwnHome '.setup-claim'
    $token = Get-Item -LiteralPath $tokenFile -Force -ErrorAction SilentlyContinue
    if ($token -and -not $token.PSIsContainer -and -not ($token.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        try { $written = [IO.File]::ReadAllText($tokenFile) } catch { $written = $null }
        Remove-Item -LiteralPath $tokenFile -Force -ErrorAction SilentlyContinue
    }
    if ($ClaimedToken -cnotmatch '^[0-9a-f]{32}\z' -or $written -cne $ClaimedToken) { return $null }
    if ([string]::IsNullOrWhiteSpace($ClaimedHome) -or [string]::IsNullOrWhiteSpace($ClaimedCore)) { return $null }
    $answered = Resolve-Canonical $ClaimedCore
    if (-not $answered -or $answered -ne (Resolve-Canonical $OwnCore)) { return $null }
    $root = Resolve-Canonical $ClaimedHome
    if (-not $root -or $root -ne (Resolve-Canonical $OwnHome)) { return $null }
    foreach ($path in @($OwnHome, (Join-Path $root '.owned-by-codex-auto-resume'))) {
        $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        if (-not $item -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $null }
    }
    if ($item.PSIsContainer) { return $null }
    return $root
}

function Test-InstalledHere {
    <#
        Whether an installation of ours has been in this root, by what it leaves there itself. The root's own marker is no
        such thing: claim-home writes it before this script moves anything, so a folder claimed a moment ago has it too.
    #>
    param([string]$Root)
    foreach ($name in @('config\.owned-by-codex-auto-resume', 'config\settings.json', 'config\state.sqlite', 'runtime.json',
                        '.codex-auto-resume-installing', '.codex-auto-resume-install-journal.json', $RemovalNote,
                        'CodexAutoResumeSettings.exe', 'app\bin\codex-auto-resume.exe',
                        'app\src\codex_auto_resume\__init__.py', 'app\scripts\plugin_setup.py')) {
        if (Test-Path -LiteralPath (Join-Path $Root $name) -PathType Leaf) { return $true }
    }
    return $false
}

function Get-NotOurs {
    # The folders with somebody's files in them that this script would move aside or delete by name (app, runtime, runtimes
    # and every *.old-*), compared as Windows does. Asked only of a root no installation of ours has been in.
    param([string]$Root)
    $ourScript = {
        # Same two headers as the core's claim-home. A root marker alone proves nothing about this file.
        param($Item)
        if ($Item.PSIsContainer -or ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
        # The temporary copy may have been interrupted before the header was written.
        if ($Item.Name -eq 'install.ps1.writing') { return $true }
        try {
            $stream = [IO.File]::OpenRead($Item.FullName)
            try {
                $bytes = New-Object byte[] 256
                $n = $stream.Read($bytes, 0, $bytes.Length)
                $lines = [Text.Encoding]::UTF8.GetString($bytes, 0, $n).TrimStart([char]0xfeff) -split '\r?\n'
                return ($lines.Count -ge 2 -and $lines[0] -ceq '<#' -and $lines[1] -cin @(
                    '    Installer for codex-auto-resume-windows.',
                    '    Installer for codex-auto-resume-windows, from v0.6.27: the Rust payload (PLAN 6.1).'))
            } finally { $stream.Dispose() }
        } catch { return $false }
    }

    foreach ($item in @(Get-ChildItem -LiteralPath $Root -Force -ErrorAction Stop)) {
        $name = $item.Name.TrimEnd('.', ' ')
        if ($name -eq 'uninstall') {
            if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $item.Name; continue }
            try {
                foreach ($file in @(Get-ChildItem -LiteralPath $item.FullName -Force -ErrorAction Stop)) {
                    if ($file.Name -notin @('install.ps1', 'install.ps1.writing') -or -not (& $ourScript $file)) {
                        $item.Name + '\' + $file.Name
                    }
                }
            } catch { $item.Name }
            continue
        }
        if (@('app', 'runtime', 'runtimes') -notcontains $name -and $name -notlike '*.old-*') { continue }
        if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $item.Name; continue }
        # One that cannot be read whole is not an empty one.
        $inside = $null
        try { $inside = @(Get-ChildItem -LiteralPath $item.FullName -Recurse -Force -ErrorAction Stop | Where-Object { -not $_.PSIsContainer }) }
        catch { $item.Name; continue }
        if ($inside.Count -gt 0) { $item.Name }
    }
}

function Write-NotOurs {
    # The refusal of a folder that is somebody's: which folder, and what in it an installation would have taken.
    param([string[]]$Names)
    Fail 'This directory holds files no installation of ours has claimed; nothing was installed.'
    Write-Host ('       ' + $InstallHome)
    foreach ($name in $Names) { Write-Host ('         ' + $name) }
    Write-Host '       Installing here would move those aside and then delete them. Point'
    Write-Host '       CODEX_AUTO_RESUME_PLUGIN_HOME at an empty location, or remove them'
    Write-Host '       yourself first if they really are a broken installation of ours.'
}

function Write-RootNotResolved {
    <#
        The refusal when the installation root cannot be proved to hold app\ and runtime\: `$Done` is "removed" or
        "installed". A program folder that is a link or a junction - runtime\ moved to another drive and linked - resolves
        outside the root and is refused for that, safely, and this says so (v0.6.23 audit, N10) instead of leaving the
        person to guess. Nothing is followed or changed.
    #>
    param([string]$Done)
    Fail ('The installation root could not be resolved; nothing was ' + $Done + '.')
    foreach ($dir in @($AppDir, $RunDir)) {
        $item = Get-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue
        if ($item -and $item.LinkType) {
            Write-Host ('       ' + $dir + ' is a link to another place, and this installer never follows a link.')
            Write-Host ('       Move that folder back under ' + $InstallHome + ', then run this again.')
        }
    }
}

function Get-StartRefusal {
    <#
        Why $Program did not start, as one sentence for a person, from what `&` threw ($Caught, the error record) - or $null
        where it threw for anything else, which is the caller's to throw on. PowerShell throws before the program runs: a
        file that is gone is a CommandNotFoundException, one Windows would not start an ApplicationFailedException with
        Windows' own error inside (issue #80: an antivirus took the program away between this script's look at it and its
        start). No stderr line and no exit code of the program's: $LASTEXITCODE is whatever the call before left, so
        every caller sets it to a failure first.

        "A security program" is certain only where Windows says so (225 ERROR_VIRUS_INFECTED, 226 ERROR_VIRUS_DELETED);
        everything else says "may have". The setup window reads the start of the sentence and the file's name after
        "stopped or removed " (gui/InstallerFlow.cs, BlockedLine and BlockedFile).
    #>
    param($Caught, [string]$Program)
    $gone = $false
    $refused = $false
    $code = 0
    for ($at = $Caught.Exception; $null -ne $at; $at = $at.InnerException) {
        if ($at -is [System.Management.Automation.CommandNotFoundException]) { $gone = $true }
        if ($at -is [System.Management.Automation.ApplicationFailedException]) { $refused = $true }
        if ($at -is [System.ComponentModel.Win32Exception]) { $code = $at.NativeErrorCode }
    }
    if (-not $gone -and -not $refused) { return $null }
    $name = Split-Path -Leaf $Program
    if ($code -eq 225 -or $code -eq 226) {
        return ('A security program on this PC stopped or removed ' + $name + ' (Windows error ' + $code + ').')
    }
    # 1260 a software restriction or AppLocker rule, 4551 Smart App Control or another code integrity policy.
    if ($code -eq 1260 -or $code -eq 4551) {
        return ('A security program on this PC, or a policy set on it, stopped or removed ' + $name + ' (Windows error ' + $code + ').')
    }
    $may = 'A security program on this PC may have stopped or removed ' + $name
    if ($gone -or $code -eq 2 -or $code -eq 3) { return ($may + ': the file was there and is gone.') }
    if ($code -eq 5) { return ($may + ': Windows did not allow it to start (access denied).') }
    if ($code -ne 0) { return ($may + ': Windows could not start it (error ' + $code + ').') }
    return ($may + ': Windows could not start it.')
}

function Get-NoAnswer {
    # A program that started and ended with $Code before it said a word of its answer, which it always says first: stopped on
    # its way, or failed by itself. Which is not known, so this says "may have", as the sentence the window reads does.
    param([string]$Program, [int]$Code)
    return ('A security program on this PC may have stopped or removed ' + (Split-Path -Leaf $Program) +
            ': it ended without an answer (exit code ' + $Code + ').')
}

function Write-StartRefusal {
    <#
        One of our programs did not run: $Why (Get-StartRefusal), then $Then - what that means at this place in the run,
        whether anything was changed, which only the caller knows - then where to read more. Nothing here asks for an
        exclusion or for protection to be turned off (STANDARDS I13).
    #>
    param([string]$Why, [string[]]$Then)
    Fail $Why
    foreach ($line in @($Then)) { if ($line) { Write-Host ('       ' + $line) } }
    Write-Host '       Nothing we build is signed, which some security programs take as a reason to stop it. Read more under'
    Write-Host '       "Code signing" in docs/VERIFY.md: https://github.com/songyb111-gachon/codex-auto-resume-windows/blob/main/docs/VERIFY.md#code-signing'
}

function Write-MissingWatcherFile {
    # Get-MissingWatcherFile's $Missing in the words of a blocked program, the likeliest reason: the file by its name, which the
    # setup window's Finish page reads, $From - what was true of it before - and $Then, what that means at this place.
    param([string]$Missing, [string]$From, [string[]]$Then)
    Write-StartRefusal -Why ('A security program on this PC may have stopped or removed ' + (Split-Path -Leaf $Missing) + ': ' +
                             $From + ', and it is missing or not a whole file.') -Then $Then
}

function Write-EngineRefusal {
    <#
        Invoke-Setup's and Invoke-InstalledEngine's share of the same: the program they ask for did not start. The reason is
        kept in $script:StartRefused, for the caller to say what it means there, and said once for each program: a run
        asks the same one several times on its way out.
    #>
    param([string]$Why)
    if (-not (Test-Path variable:script:RefusalsSaid)) { $script:RefusalsSaid = @{} }
    $script:StartRefused = $Why
    if ($script:RefusalsSaid.ContainsKey($Why)) { return }
    $script:RefusalsSaid[$Why] = $true
    Write-StartRefusal -Why $Why
}

function Get-Edition {
    <#
        Which edition the tree whose `src` this is: the advanced one when the advanced
        package is in it, the standard one otherwise. Nothing is stamped anywhere to say
        which. It is the fact the product itself reads (src/codex_auto_resume/edition.py,
        name()), and scripts/bootstrap.ps1 reads it the same way, so the three agree -
        even about an installation whose advanced package would not load.
    #>
    param([string]$Src)
    # The package's directory in exactly this case. Python's import finds a package by its
    # directory's own name, case and all, so a tree that spells it otherwise is the standard
    # edition to the product; Test-Path, which ignores case, called it advanced. Its __init__.py
    # may be in any case, as it may for Python, which asks the file system for that file.
    $package = @(Get-ChildItem -LiteralPath $Src -Directory -Force -ErrorAction SilentlyContinue |
                 Where-Object { $_.Name -ceq 'codex_auto_resume_advanced' })
    if ($package.Count -and (Test-Path -LiteralPath (Join-Path $package[0].FullName '__init__.py') -PathType Leaf)) {
        return 'advanced'
    }
    return 'standard'
}

function Get-AppVersion {
    <#
        The version the program files under Root (an app\ tree) declare: the plugin manifest's own "version", or
        $null where there is no manifest, it cannot be read or it names no version. The one fact that tells a repair
        from an update - this archive's version over the same version already installed - and read the way the
        product reads it (config.version), from the tree itself rather than from a name.
    #>
    param([string]$Root)
    $manifest = Join-Path (Join-Path $Root '.codex-plugin') 'plugin.json'
    try {
        $item = Get-Item -LiteralPath $manifest -Force -ErrorAction Stop
        if ($item.PSIsContainer) { return $null }
        $declared = ([IO.File]::ReadAllText($item.FullName) | ConvertFrom-Json).version
        if ($declared -is [string] -and $declared.Trim()) { return $declared.Trim() }
    } catch { }
    return $null
}

function Get-EditionStatement {
    # What moving from one edition to the other keeps and what it changes, in one line said
    # before anything is done. The bootstrap says the same line (scripts/bootstrap.ps1) before
    # it downloads anything; a test holds the two copies to each other.
    param([string]$From, [string]$To)
    $words = @{ standard = 'Standard edition'; advanced = 'Advanced edition' }
    $line = $words[$From] + ' -> ' + $words[$To] + '; settings and pending recoveries are kept; '
    if ($To -eq 'advanced') { return $line + 'every advanced feature starts off' }
    return $line + 'the advanced features go, and their code with them'
}

function Write-PluginNotUpdated {
    <#
        What a failed `codex plugin add` leaves, said as it is. The watcher, its settings and the
        plugin's tools do not depend on it: the tools' launcher runs this installation's own program
        (gui/McpLauncher.cs runs <home>\app\src), so they are already whatever this archive is. What
        Codex keeps in its own copy of the plugin is the skill's text and that launcher, and it replaces
        the copy only once nothing holds it open. After an edition change that copy is still the old
        edition's - said here, and in the Dashboard's Diagnostics until it is replaced.
    #>
    param([string]$From, [string]$To)
    $words = @{ standard = 'Standard edition'; advanced = 'Advanced edition' }
    if ($From -and $To -and $From -ne $To) {
        Warn ('Could not update the Codex plugin, so Codex still has the ' + $words[$From] + '''s copy of it.')
        Write-Host ('       Its tools already run the ' + $words[$To] + ' installed here; only the skill''s text')
        Write-Host '       is still the old one. Close the ChatGPT/Codex app and run this installer again to'
        Write-Host '       update it. The watcher and its settings work meanwhile.'
        return
    }
    Warn 'Could not update the Codex plugin; the watcher and its settings still work.'
    Write-Host '       Close the ChatGPT/Codex app and run this installer again to finish it.'
}

function Get-OwnedMcpProcess {
    <#
        Running MCP launchers that belong to an installation we are managing.

        A process name is not ownership. This used to match `Name='codex-auto-resume-mcp.exe'`
        and force-stop every hit, so a build, a test fixture or a second installation
        running an executable with the same filename was killed by an unrelated install.

        The launcher normally runs from the Codex plugin cache rather than from the
        installation, so both roots count - and the cache path has to name *this* plugin,
        not merely be somewhere under the cache.

        A process whose ExecutablePath cannot be read is skipped: not being able to tell
        is not permission to kill.
    #>
    param([string[]]$Roots)
    $found = @()
    $all = @(Get-CimInstance Win32_Process -Filter "Name='codex-auto-resume-mcp.exe'" -ErrorAction SilentlyContinue)
    foreach ($process in $all) {
        $exe = $process.ExecutablePath
        if ([string]::IsNullOrWhiteSpace($exe)) { continue }
        foreach ($root in $Roots) {
            if ($root -and (Test-PathInside $exe $root)) { $found += $process; break }
        }
    }
    return ,$found
}

function Get-OwnedDashboardProcess {
    <#
        This installation's Dashboard windows that are open, found as the MCP launchers are: by their
        executable's path inside the installation, never by name alone. The one that started this update
        (CODEX_AUTO_RESUME_UPDATING_DASHBOARD, its process id) is not among them: it waits for this, and
        opens the new version itself once it is done.
    #>
    $found = @()
    $starter = 0
    [void][int]::TryParse([string]$env:CODEX_AUTO_RESUME_UPDATING_DASHBOARD, [ref]$starter)
    $all = @(Get-CimInstance Win32_Process -Filter "Name='CodexAutoResumeSettings.exe'" -ErrorAction SilentlyContinue)
    foreach ($process in $all) {
        $exe = $process.ExecutablePath
        if ([string]::IsNullOrWhiteSpace($exe) -or $process.ProcessId -eq $starter) { continue }
        if (Test-PathInside $exe $OwnedHome) { $found += $process }
    }
    return ,$found
}

function Get-UpdateEventName {
    <#
        The event an update sets to ask this installation's Dashboard windows to close themselves - the
        window's own close, never anything ended from outside (gui/WindowReopen.cs, WatchForUpdate). Named
        after the installation's folder, so another installation's windows never hear it: the first sixteen
        hex digits of the SHA-256 of its full path in lower case, as UTF-8.
    #>
    param([string]$Root)
    $full = [IO.Path]::GetFullPath($Root).TrimEnd('\').ToLowerInvariant()
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $hash = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($full)) } finally { $sha.Dispose() }
    return 'Local\CodexAutoResume.CloseForUpdate.' + (-join ($hash[0..7] | ForEach-Object { $_.ToString('x2') }))
}

function Get-OwnedWatcherProcess {
    <#
        The watcher belonging to this installation, if one is running.

        Found by what it is, not by what it is called: the bundled interpreter of *this*
        installation, running this installation's watcher launcher. Any other Python on
        the machine - another project, a second installation - is not ours to wait for.
        From v0.6.27 also the Rust watcher's host, app\bin\CodexAutoResume.exe of *this*
        installation, by its image's path (PLAN 6.2): an update from a Python version waits
        for the Python one, an update of a Rust one for the host.

        An upgrade has to know, because renaming the program directories under a running
        watcher succeeds and leaves the old code executing from the renamed copy. v0.5.7
        is a security fix; an upgrade that left the vulnerable watcher running until the
        next sign-in would not have fixed anything yet.
    #>
    $found = @()
    $all = @(Get-CimInstance Win32_Process -Filter "Name='pythonw.exe' OR Name='python.exe' OR Name='CodexAutoResume.exe'" -ErrorAction SilentlyContinue)
    foreach ($process in $all) {
        $exe = $process.ExecutablePath
        $line = $process.CommandLine
        if ([string]::IsNullOrWhiteSpace($exe)) { continue }
        if ([string]$process.Name -ieq 'CodexAutoResume.exe') {
            if (Test-PathInside $exe (Join-Path $AppDir 'bin')) { $found += $process }
            continue
        }
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        # v0.6.23: or a Python the person chose in the advanced edition (src/codex_auto_resume/chosen_runtime.py).
        if (-not (Test-PathInside $exe $RunDir) -and -not (Test-PathInside $exe $ChosenRuntimes)) { continue }
        if ($line -notmatch 'watcher-launcher\.py') { continue }
        $found += $process
    }
    # The leading comma keeps an empty or one-element result an array. Callers read
    # (Get-OwnedWatcherProcess).Count; wrapping the call in @() instead would make a
    # one-element array of the array, whose Count is always 1 - which is exactly how
    # the first version of the upgrade handover waited sixty seconds for a watcher
    # that had exited in under one.
    return ,$found
}

function Get-DashboardPage {
    <#
        The page an older Dashboard window was opened on, read from its command line: the one thing a window that does
        not answer an update's request says about where it is. Only the words its own reopen takes for a page
        (`--page=<name>`, and `--settings`, the older spelling); '' where it says none, and it opens on the Overview.
    #>
    param([string]$CommandLine)
    $page = ''
    foreach ($word in @([regex]::Matches([string]$CommandLine, '"([^"]*)"|(\S+)') |
                        ForEach-Object { if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value } })) {
        if ($word -cmatch '^--page=(overview|pending|history|statistics|diagnostics|settings)$') { $page = $Matches[1] }
        elseif ($word -ceq '--settings') { $page = 'settings' }
    }
    return $page
}

function Test-DashboardAnswered {
    <#
        Whether a Dashboard window answered an update's request: it wrote where it was and is closing itself
        (reopen-after-update-<its process id>.txt), or it wrote that it keeps unsaved Settings changes and stays open
        (update-unsaved-<its process id>.txt, gui/WindowReopen.cs). A window from before v0.6.16 never writes either.
    #>
    param([int]$ProcessId)
    $config = Join-Path $InstallHome 'config'
    foreach ($name in @('reopen-after-update-', 'update-unsaved-')) {
        if (Test-Path -LiteralPath (Join-Path $config ($name + $ProcessId + '.txt')) -PathType Leaf) { return $true }
    }
    return $false
}

function Test-DashboardUnsaved {
    param([int]$ProcessId)
    return (Test-Path -LiteralPath (Join-Path (Join-Path $InstallHome 'config') ('update-unsaved-' + $ProcessId + '.txt')) -PathType Leaf)
}

function Close-DashboardWindow {
    <#
        The fallback for a window that did not answer: its own close, as a person closes it - WM_CLOSE to its main
        window (Process.CloseMainWindow), which every Dashboard before v0.6.16 answers by closing. Never ended from
        outside. False where it has no window to be asked.
    #>
    param([int]$ProcessId)
    try {
        $process = [System.Diagnostics.Process]::GetProcessById($ProcessId)
        try { return [bool]$process.CloseMainWindow() } finally { $process.Dispose() }
    } catch { return $false }
}

function Close-OwnedDashboard {
    <#
        Asks this installation's open Dashboard windows to close, and says how it went: before an update or a repair
        replaces the files they run, and before an uninstall removes them.

        Each window is asked through its own close (gui/WindowReopen.cs): the event named after the installation
        (Get-UpdateEventName). A window of this version answers at once - it writes where it was and closes, or writes
        that it keeps unsaved Settings changes and stays open. A window of an earlier version does not listen for the
        event and answers nothing: most updates come from v0.6.15, and such a window kept the update waiting a minute
        and was then said to have unsaved changes it never had (v0.6.16 acceptance). So a window that has not answered
        in $AnswerSeconds is closed as a person closes it (Close-DashboardWindow), and opens again on the new version
        (Open-ClosedDashboard) on the page its command line names, else the Overview.

        Nothing is ended by force. Returns Unsaved - the windows that answered that they keep unsaved changes - and
        Stuck - the windows still open that did not say so, which could not be asked or did not close - and
        Fallback, the page of each window closed by the fallback ('' for the Overview), which is also kept for
        Open-ClosedDashboard. Sets $script:DashboardsAskedAt, so the windows open again on every way out.
    #>
    param([int]$AnswerSeconds = 10, [int]$CloseSeconds = 20)
    $result = @{ Unsaved = 0; Stuck = 0; Fallback = @() }
    if ((Get-OwnedDashboardProcess).Count -eq 0) { return $result }
    $config = Join-Path $InstallHome 'config'
    # An answer an earlier run left is no answer to this one.
    foreach ($stale in @(Get-ChildItem -LiteralPath $config -File -Filter 'update-unsaved-*.txt' -ErrorAction SilentlyContinue)) {
        $null = Remove-OwnedItem $stale.FullName
    }
    $script:DashboardsAskedAt = [DateTime]::UtcNow
    $closeEvents = @()
    foreach ($root in @($InstallHome, $OwnedHome) | Select-Object -Unique) {
        try {
            $closeEvent = New-Object System.Threading.EventWaitHandle($false,
                [System.Threading.EventResetMode]::ManualReset, (Get-UpdateEventName $root))
            [void]$closeEvent.Set()
            $closeEvents += $closeEvent
        } catch { }
    }
    $fallback = @()
    # Each list is taken whole before it is read: Get-OwnedDashboardProcess hands back one array (its leading comma),
    # which a pipeline or @() would take as a single item.
    try {
        # The answers: every window closed, or said why it stays.
        $deadline = (Get-Date).AddSeconds($AnswerSeconds)
        while ((Get-Date) -lt $deadline) {
            $windows = Get-OwnedDashboardProcess
            $silent = @($windows | Where-Object { -not (Test-DashboardAnswered $_.ProcessId) })
            if ($silent.Count -eq 0) { break }
            Start-Sleep -Milliseconds 250
        }
        # The fallback, for each window that said nothing.
        $windows = Get-OwnedDashboardProcess
        foreach ($process in $windows) {
            if (Test-DashboardAnswered $process.ProcessId) { continue }
            if (Close-DashboardWindow $process.ProcessId) {
                $fallback += @{ Id = [int]$process.ProcessId; Page = (Get-DashboardPage $process.CommandLine) }
            }
        }
        # Every window but one that keeps unsaved changes closes now, and its bridge with it.
        $deadline = (Get-Date).AddSeconds($CloseSeconds)
        while ((Get-Date) -lt $deadline) {
            $windows = Get-OwnedDashboardProcess
            $open = @($windows | Where-Object { -not (Test-DashboardUnsaved $_.ProcessId) })
            if ($open.Count -eq 0) { break }
            Start-Sleep -Milliseconds 250
        }
    } finally {
        foreach ($closeEvent in $closeEvents) { [void]$closeEvent.Reset(); $closeEvent.Dispose() }
    }
    $still = Get-OwnedDashboardProcess
    $stillIds = @($still | ForEach-Object { [int]$_.ProcessId })
    $result.Unsaved = @($still | Where-Object { Test-DashboardUnsaved $_.ProcessId }).Count
    $result.Stuck = $still.Count - $result.Unsaved
    $result.Fallback = @($fallback | Where-Object { $stillIds -notcontains $_.Id } | ForEach-Object { [string]$_.Page })
    $script:DashboardsFallback = $result.Fallback
    foreach ($answer in @(Get-ChildItem -LiteralPath $config -File -Filter 'update-unsaved-*.txt' -ErrorAction SilentlyContinue)) {
        $null = Remove-OwnedItem $answer.FullName
    }
    return $result
}

function Get-InstallationHolder {
    <#
        What of this installation still runs that an uninstall does not stop itself, and so would hold its files: each
        process whose program is inside the installation - a Dashboard that stayed open, the runtime python.exe one
        started, a command run by hand - but the watcher, which the uninstall's own first step stops, and this
        installation's tool launchers, which it ends before the files go, with whatever each of them started. Waits up
        to $Seconds for what is closing to have closed. Changes nothing.
    #>
    param([int]$Seconds = 10)
    $roots = @($OwnedHome, $InstallHome) | Where-Object { $_ } | Select-Object -Unique
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ($true) {
        $all = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)
        # Each list taken whole first: the two hand back one array (their leading comma).
        $watchers = Get-OwnedWatcherProcess
        $launchers = Get-OwnedMcpProcess -Roots @($OwnedHome, $PluginCacheRoot)
        $spared = @($watchers | ForEach-Object { [int]$_.ProcessId }) + @($launchers | ForEach-Object { [int]$_.ProcessId })
        # And what each of those started, however deep.
        $grew = $true
        while ($grew) {
            $grew = $false
            foreach ($process in $all) {
                $id = [int]$process.ProcessId
                if ($spared -notcontains $id -and $spared -contains [int]$process.ParentProcessId) { $spared += $id; $grew = $true }
            }
        }
        $held = @()
        foreach ($process in $all) {
            $exe = [string]$process.ExecutablePath
            if (-not $exe -or [int]$process.ProcessId -eq $PID -or $spared -contains [int]$process.ProcessId) { continue }
            $near = $false
            foreach ($root in $roots) { if ($exe.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) { $near = $true } }
            if ($near -and (Test-PathInside $exe $OwnedHome)) { $held += $process }
        }
        if ($held.Count -eq 0 -or (Get-Date) -ge $deadline) { return ,$held }
        Start-Sleep -Milliseconds 500
    }
}

function Test-FileFree {
    # Whether nothing holds a file open: it opens for writing with no sharing, and is closed at once, unchanged. A
    # running program's own file never opens so. A file that may not be written to at all is not held by anything.
    param([string]$Path)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
        $stream.Dispose()
        return $true
    } catch [System.UnauthorizedAccessException] {
        return $true
    } catch {
        return $false
    }
}

function Get-UninstallBlocker {
    <#
        What would stop an uninstall part way, found before anything is removed. The v0.6.16 acceptance's uninstall
        ran with the Dashboard open: the watcher, the sign-in start, the Start menu entry and the plugin went, and
        then the program files could not - the Dashboard and the runtime python.exe it started held them - and it
        stopped with half a product left. So the Dashboard is asked to close first, as an update asks it
        (Close-OwnedDashboard), and then what still runs here (Get-InstallationHolder) and each program file at the
        root that something holds are named. An empty list: nothing holds the files. Changes nothing but the windows
        asked to close, and the records they wrote.

        A window asked so writes where it was for the installer to open it again (reopen-after-update-<its process
        id>.txt) - as it does for an update, for it cannot tell the two apart. An uninstall opens nothing again, so
        each record is removed here, once the windows have answered: the v0.6.17 acceptance's keep-data uninstall left
        one in config\, which the uninstall keeps, and the reinstall after it, which is no update, never swept it.
    #>
    $blockers = @()
    if ((Get-OwnedDashboardProcess).Count -gt 0) {
        Step 'Closing the Dashboard so its files can be removed'
        $closed = Close-OwnedDashboard
        foreach ($record in @(Get-ChildItem -LiteralPath (Join-Path $InstallHome 'config') -File `
                                            -Filter 'reopen-after-update*.txt' -ErrorAction SilentlyContinue)) {
            $null = Remove-OwnedItem $record.FullName
        }
        if ($closed.Unsaved -gt 0) { $blockers += 'A Dashboard window has unsaved Settings changes: save or undo them, then close it.' }
        if ($closed.Stuck -gt 0) { $blockers += 'A Dashboard window could not be closed: close it.' }
        if ($blockers.Count -eq 0) { Ok 'The Dashboard closed' }
    }
    if ($blockers.Count -eq 0) {
        $holders = Get-InstallationHolder
        foreach ($process in $holders) {
            $blockers += ([string]$process.Name + ' (process ' + $process.ProcessId + ') is running ' + $process.ExecutablePath)
        }
    }
    foreach ($file in @('CodexAutoResumeSettings.exe', 'codex-auto-resume.ico')) {
        $path = Join-Path $OwnedHome $file
        if ((Test-Path -LiteralPath $path -PathType Leaf) -and -not (Test-FileFree $path)) { $blockers += ($path + ' is in use.') }
    }
    return ,$blockers
}

function Invoke-Codex {
    # Native stderr must not become a terminating error: PowerShell 5.1 wraps it in an
    # ErrorRecord, and `codex` writes ordinary progress there. Capture to files instead
    # of using 2>&1, and judge the result by the exit code alone.
    #
    # Telemetry off, as every codex process this product starts (standard C10): the variable and the `-c` overrides the
    # watcher's own calls carry (src/codex_auto_resume/codex/transport.py, Backend._environment and Backend._argv),
    # before this call's own arguments; the variable for this call alone. `codex -c ... plugin ...` measured on
    # codex-cli 0.163.0-alpha.11 against a scratch CODEX_HOME (tests/test_installer_codex_telemetry.py).
    #
    # $script:CodexWaitSeconds (decision 6), where a caller sets it for its call: the longest this waits; past it the
    # codex.exe this call started - that one process, by its own handle, never a pattern - is ended and the answer is
    # TimedOut, with no code. Unset, as before. (A variable, not a parameter: the installer doubles stand in for this
    # function with their own two parameters.)
    param([string]$Exe, [string[]]$Arguments)
    $TimeoutSeconds = [int]$script:CodexWaitSeconds
    $telemetryOff = @('-c', 'analytics.enabled=false', '-c', 'otel.exporter="none"', '-c', 'otel.trace_exporter="none"',
                      '-c', 'otel.metrics_exporter="none"', '-c', 'otel.log_user_prompt=false',
                      '-c', 'chatgpt_base_url="https://chatgpt.com/backend-api/"')
    $out = [System.IO.Path]::GetTempFileName()
    $err = [System.IO.Path]::GetTempFileName()
    $line = ((@($telemetryOff) + @($Arguments) | ForEach-Object { Quote-Argument $_ }) -join ' ')
    $otelBefore = $env:OTEL_SDK_DISABLED
    try {
        $env:OTEL_SDK_DISABLED = 'true'
        if ($TimeoutSeconds -gt 0) {
            $p = Start-Process -FilePath $Exe -ArgumentList $line -NoNewWindow -PassThru `
                 -RedirectStandardOutput $out -RedirectStandardError $err
            # The handle taken now, so the exit code can still be read once it has ended.
            $null = $p.Handle
            if (-not $p.WaitForExit($TimeoutSeconds * 1000)) {
                try { $p.Kill() } catch { }
                $null = $p.WaitForExit(10000)
                return @{ Code = $null; TimedOut = $true; Out = $null; Err = $null }
            }
            $p.WaitForExit()
        } else {
            $p = Start-Process -FilePath $Exe -ArgumentList $line -NoNewWindow -Wait -PassThru `
                 -RedirectStandardOutput $out -RedirectStandardError $err
        }
        # A native program writes UTF-8 to the file its output is redirected to, and Windows PowerShell 5.1 reads a file
        # without a byte-order mark in the ANSI code page (949 on a Korean PC): a path with Korean letters in codex's
        # JSON came back wrong, the parse failed, and an uninstall left the plugin registered saying there was nothing
        # to remove (v0.6.23 audit, N1). The files are named literally, as a folder with a bracket in its name needs (N7).
        return @{ Code = $p.ExitCode
                  TimedOut = $false
                  Out  = (Get-Content -LiteralPath $out -Raw -Encoding UTF8 -ErrorAction SilentlyContinue)
                  Err  = (Get-Content -LiteralPath $err -Raw -Encoding UTF8 -ErrorAction SilentlyContinue) }
    } finally {
        $env:OTEL_SDK_DISABLED = $otelBefore
        Remove-Item -Force -ErrorAction SilentlyContinue -LiteralPath $out, $err
    }
}

function Get-CodexCli {
    param([string]$RuntimeCore)
    # The desktop app may keep its engine in a content-addressed directory or in its own Store package (#58).
    # Keep the existing bin preference. Every path is literal (v0.6.23 audit, N7).
    $root = Join-Path $env:LOCALAPPDATA 'OpenAI\Codex\bin'
    if (Test-Path -LiteralPath $root -PathType Container) {
        $found = @(Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
            ForEach-Object { Join-Path $_.FullName 'codex.exe' } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
            Sort-Object { (Get-Item -LiteralPath $_).LastWriteTime } -Descending)
        if ($found.Count -gt 0) { return $found[0] }
    }

    # Ask Windows for the registered package of this user, not PATH, a disk search or a guessed version.
    # Its bundled engine can be present even when bin has never been provisioned.
    try {
        $packages = @(Get-AppxPackage -Name 'OpenAI.Codex' -ErrorAction Stop |
            Where-Object { $_.PackageFamilyName -ceq 'OpenAI.Codex_2p2nqsd0c76g0' -and
                $_.Status -eq 'Ok' -and $_.SignatureKind -eq 'Store' -and -not $_.IsDevelopmentMode -and
                -not [string]::IsNullOrWhiteSpace($_.InstallLocation) })
        if ($packages.Count -ne 1) { return $null }
        $engine = Join-Path $packages[0].InstallLocation 'app\resources\codex.exe'
        if (-not (Test-Path -LiteralPath $engine -PathType Leaf)) { return $null }
        # The ordinary caller still supplies no argument: the archive's own core when installing, the one the
        # uninstall verified the installation with otherwise.
        if (-not $PSBoundParameters.ContainsKey('RuntimeCore')) {
            # The setup program has asked the archive's core already, so this script starts none before the files are in
            # place. It found this engine OpenAI's too, or it would have handed nothing on - but that is not taken from
            # a variable: the engine is named here and NOT started, and asked of the installed core after the copy.
            if ((Test-Path variable:script:SetupClaim) -and $script:SetupClaim) {
                $script:EngineUnproven = $true
                return $engine
            }
            if (-not $Uninstall) { $RuntimeCore = $PayloadCore } else { $RuntimeCore = $verifier }
        }
        if (-not $RuntimeCore -or -not (Test-Path -LiteralPath $RuntimeCore -PathType Leaf)) { return $null }

        # The watcher's offline WinVerifyTrust check (C2): the core's `engine-trusted` answers 0 only where
        # codex/pairing.official_engine trusts the engine by its signature - (True, 'openai_signature'), the exact
        # OpenAI signer, or (True, 'package_signer'), the exact signer of the Store-installed Codex app package's
        # main (NU8, the same function the watcher asks). Do not launch a candidate unless that check succeeds.
        # The caller still probes plugin support.
        $ErrorActionPreference = 'Continue'
        $global:LASTEXITCODE = 1
        try { $null = & $RuntimeCore 'engine-trusted' $engine 2>$null }
        catch {
            # The caller says Codex was not found; this says why it could not be looked at (issue #80).
            $why = Get-StartRefusal -Caught $_ -Program $RuntimeCore
            if ($why) { Write-EngineRefusal -Why $why }
            return $null
        }
        if ($LASTEXITCODE -eq 0) { return $engine }
    } catch {
        # No trustworthy answer: leave the existing install/uninstall refusal in place.
    }
    return $null
}

function Get-MarketplaceRoot {
    <#
        Where a configured marketplace currently points, or $null if unknown.

        `codex plugin marketplace list --json` is a supported interface and returns
        `{"marketplaces":[{"name","root"}]}` - verified against codex-cli 0.153.4. No
        text scraping, and if the shape is not what we expect we return $null and the
        caller leaves the marketplace alone.
    #>
    param([string]$Exe, [string]$Name)
    $result = Invoke-Codex $Exe @('plugin', 'marketplace', 'list', '--json')
    if ($result.Code -ne 0 -or [string]::IsNullOrWhiteSpace($result.Out)) { return $null }
    try {
        $parsed = $result.Out | ConvertFrom-Json
        if ($parsed.marketplaces -isnot [array]) { return $null }
        foreach ($entry in $parsed.marketplaces) {
            if ($entry.name -isnot [string] -or -not $entry.name) { return $null }
            if ($entry.name -eq $Name) {
                if ($entry.root -isnot [string] -or [string]::IsNullOrWhiteSpace($entry.root)) { return $null }
                return $entry.root
            }
        }
    } catch { return $null }
    return ''              # a valid list without this marketplace
}

function Get-InstalledPluginSource {
    <#
        Where the installed plugin was installed from, or $null if it cannot be told.

        `codex plugin list --json` returns installed entries carrying `source.path`. Waited for at most
        $CodexListSeconds (decision 6): past it $script:CodexTimedOut is set, and the answer is $null.
        Note that the sibling `marketplaceSource.source` arrives with a `\\?\` prefix;
        Resolve-Canonical strips it, but `source.path` is the field this reads.
    #>
    param([string]$Exe, [string]$Plugin, [string]$Marketplace)
    $script:CodexTimedOut = $false
    $script:CodexWaitSeconds = $CodexListSeconds
    try { $result = Invoke-Codex $Exe @('plugin', 'list', '--json') } finally { $script:CodexWaitSeconds = 0 }
    # Read by the key: under the bootstrap's Set-StrictMode 2.0 a missing property throws, and an answer made
    # without the key (an earlier Invoke-Codex's shape, the installer doubles') is one that did not time out.
    if ($result['TimedOut']) { $script:CodexTimedOut = $true; return $null }
    if ($result.Code -ne 0 -or [string]::IsNullOrWhiteSpace($result.Out)) { return $null }
    try { $parsed = $result.Out | ConvertFrom-Json } catch { return $null }
    if (-not $parsed.PSObject.Properties.Match('installed').Count) { return $null }
    foreach ($entry in $parsed.installed) {
        if ($entry.name -eq $Plugin -and $entry.marketplaceName -eq $Marketplace) {
            if ($entry.PSObject.Properties.Match('source').Count -and $entry.source) {
                return $entry.source.path
            }
            return $null
        }
    }
    return ''               # configured marketplace, but this plugin is not installed
}

function Remove-OwnedItem {
    <#
        Delete one path, but only after re-proving it lies inside the verified root.

        $OwnedHome is set once, from the engine's own provenance check, and is the
        canonical path - so this is not a second ownership rule, it is the confinement
        half of the same one. Re-checking each target rather than trusting the loop that
        produced it is what stops a junction inside the installation from redirecting a
        recursive delete somewhere else between the check and the deletion.

        Returns $true when the path is gone afterwards.
    #>
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($OwnedHome)) {
        Warn ('Refusing to delete ' + $Path + ': the installation root was never verified.')
        return $false
    }
    if (-not (Test-PathInside $Path $OwnedHome)) {
        Warn ('Refusing to delete ' + $Path + ': it is outside the verified installation.')
        return $false
    }
    Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue
    return (-not (Test-Path -LiteralPath $Path))
}

function Remove-SavedAccounts {
    <#
        v0.6.22: -DeleteSavedAccounts. The advanced edition keeps sealed copies of Codex's sign-in file in the accounts
        folder, and a change to the standard edition would leave them with no card to delete them on. The person asked
        for them to go together with that change, so they go exactly as the uninstall's purge takes them: through
        Remove-OwnedItem, and never a folder that is a link or a junction. A held file is reported as kept.
        Asked of an install that is not a change to the standard edition, it deletes nothing and says so.
        Returns $true when the folder is gone or was never there.
    #>
    param([bool]$Asked, [bool]$EditionChange, [string]$Edition)
    if (-not $Asked) { return $true }
    if (-not $EditionChange -or $Edition -ne 'standard') {
        Warn '-DeleteSavedAccounts only goes with a change to the standard edition, so the saved Codex accounts were kept.'
        return $true
    }
    $dir = Join-Path $OwnedHome 'accounts'
    $item = Get-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue
    if (-not $item -or $item.LinkType) { return $true }
    if (Remove-OwnedItem $dir) {
        Ok 'Deleted the Codex accounts saved for switching'
        return $true
    }
    Warn ('Some of the saved Codex accounts could not be deleted: ' + $dir)
    Write-Host '       Close what is using them, then delete that folder yourself.'
    return $false
}

# How much of a step is done, for the setup window's bar: `progress: <step> <done>/<total>`, an English line of its own
# that the window reads and keeps out of the log it shows (gui/InstallerFlow.cs, InstallerProgress). Only when the
# window asked for it with CODEX_AUTO_RESUME_PROGRESS_LINES=1 ($script:ProgressLines, read once after the outside
# gate): Install.cmd's console, the CI logs and every other caller see exactly what they always did. Real counts only,
# never a guess, and at most one line per whole percent of the step, so the pipe is not flooded.
function Progress {
    param([string]$Step, [int]$Done, [int]$Total)
    if (-not $script:ProgressLines -or $Total -le 0) { return }
    # Read through Get-Variable: the bootstrap runs this script under Set-StrictMode 2.0, where reading a variable
    # never set throws (v0.6.18's installer audit: every Dashboard update failed and rolled back).
    $said_table = Get-Variable -Name ProgressSaid -Scope Script -ValueOnly -ErrorAction SilentlyContinue
    if ($null -eq $said_table) { $script:ProgressSaid = @{} }
    $count = [Math]::Max(0, [Math]::Min($Done, $Total))
    $percent = [int][Math]::Floor(100 * $count / $Total)
    # Nothing for a share below one percent: the bar stands at the step's milestone already.
    $said = 0
    if ($script:ProgressSaid.ContainsKey($Step)) { $said = $script:ProgressSaid[$Step] }
    if ($percent -le $said) { return }
    $script:ProgressSaid[$Step] = $percent
    Write-Host ('  progress: ' + $Step + ' ' + $count + '/' + $Total)
}

function Get-PayloadTree {
    <#
        Every folder and file under Source, each with where it goes under Destination ({ From; To; Folder }):
        what the copy of the program files copies, one file at a time so the setup window's bar can follow it
        (Progress). Hidden and system ones too, as `Copy-Item -Recurse -Force` took them.
    #>
    param([string]$Source, [string]$Destination)
    $base = (Get-Item -LiteralPath $Source -Force -ErrorAction Stop).FullName.TrimEnd('\')
    foreach ($item in @(Get-ChildItem -LiteralPath $base -Recurse -Force -ErrorAction Stop)) {
        @{ From = $item.FullName
           To = (Join-Path $Destination $item.FullName.Substring($base.Length + 1))
           Folder = [bool]$item.PSIsContainer }
    }
}

function Get-MissingWatcherFile {
    # The console can answer doctor and setup even when the sign-in target cannot start.
    param([string]$App)
    foreach ($name in @('bin\CodexAutoResume.exe', 'bin\car_core.dll')) {
        $file = Get-Item -LiteralPath (Join-Path $App $name) -Force -ErrorAction SilentlyContinue
        if ($null -eq $file -or $file.PSIsContainer -or
            ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $file.Length -eq 0) {
            return $name
        }
    }
}

function Invoke-Setup {
    # The installed core with $Arguments: app\bin\codex-auto-resume.exe, where v0.6.26 ran runtime\python.exe
    # app\scripts\plugin_setup.py. The commands, their switches, their lines and their exit codes are that script's.
    # The command's stdout must not leak into the return value: a bare call would make
    # the function return every printed line AND the exit code as an array, and any
    # comparison against 0 would then be true no matter how well setup went.
    # -Program: another copy of the core to ask - the archive's, where the installed one is gone (Invoke-InstalledEngine).
    param([string[]]$Arguments, [string]$Program)
    $Core = if ($Program) { $Program } else { $Core }
    # The setup step and the health check count their own steps for the setup window's bar (Progress): the variable
    # is set for those two calls alone, as the other hints to setup are.
    $counted = $script:ProgressLines -and @($Arguments).Count -gt 0 -and
               (@($Arguments)[0] -ceq 'setup' -or @($Arguments)[0] -ceq 'doctor')
    if ($counted) { $env:CODEX_AUTO_RESUME_PROGRESS_LINES = '1' }
    # Setup's exit code decides, never its stderr. Run outside another app, this script's streams are merged
    # (Get-OutsideSource: `*>&1`), and Windows PowerShell then makes each stderr line of a native program a
    # NativeCommandError, which this script's 'Stop' made terminating: setup's `error: ...` line stopped setup half way
    # and failed the install (v0.6.18 installer audit, R1). For this call alone; the bootstrap's Invoke-InstalledSetup
    # does the same.
    $ErrorActionPreference = 'Continue'
    # Failed until the core says otherwise: a program that cannot be started leaves $LASTEXITCODE as the last native
    # call set it, and this returned that - a setup step that never ran read as success (v0.6.23 audit, N5).
    $global:LASTEXITCODE = 1
    # v0.6.26: and its lines kept, for the last word to repeat one (the health check's problem line). The log this
    # relays into is English, whatever the stored or Windows language is (v0.6.26): setup's summary block too.
    $script:SetupLines = New-Object System.Collections.Generic.List[string]
    $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = '1'
    $script:StartRefused = $null
    try { & $Core @Arguments | ForEach-Object { $script:SetupLines.Add([string]$_); Write-Host ('    ' + $_) } }
    catch {
        # Not started (issue #80): said in words, and 1 - a failure like any other to the caller, which says what it means there.
        $why = Get-StartRefusal -Caught $_ -Program $Core
        if (-not $why) { throw }
        Write-EngineRefusal -Why $why
        return 1
    }
    finally {
        $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = $null
        if ($counted) { $env:CODEX_AUTO_RESUME_PROGRESS_LINES = $null }
    }
    return $LASTEXITCODE
}

function Invoke-InstalledEngine {
    <#
        The engine of the version whose files are in place now, with $Arguments: its core where it is a Rust one
        (Invoke-Setup), else its own runtime\python.exe with app\scripts\plugin_setup.py - a Python version's engine,
        from v0.5.2 to v0.6.26, which takes `stop`, `setup --keep-state [--no-startup]` and `watcher-running` as this
        does. What an update asks of the version it replaces, and of the one it put back. Its exit code; 1 where there
        is neither.
    #>
    param([string[]]$Arguments)
    $script:StartRefused = $null
    if (Test-Path -LiteralPath $Core -PathType Leaf) { return (Invoke-Setup $Arguments) }
    # A Rust installation whose core is gone (an antivirus quarantine of the unsigned binary, PLAN risk 8; a removal cut
    # short) while its host may run (review 9, S4): runtime\python.exe is car-legacy there, which takes no `stop` line
    # (no earlier version asked it so; its table is not widened), so the archive's own core is asked instead - the
    # same version line, the same named objects (PLAN 6.2), acting on the home this run installs into, as it answers
    # claim-home for it. A Rust installation is one with app\bin and without the Python package.
    if ((Test-Path -LiteralPath (Join-Path $AppDir 'bin') -PathType Container) -and
        -not (Test-Path -LiteralPath (Join-Path $AppDir 'src\codex_auto_resume\__init__.py') -PathType Leaf) -and
        (Test-Path -LiteralPath $PayloadCore -PathType Leaf)) {
        return (Invoke-Setup $Arguments -Program $PayloadCore)
    }
    $setup = Join-Path $AppDir 'scripts\plugin_setup.py'
    if (-not (Test-Path -LiteralPath $Python -PathType Leaf) -or -not (Test-Path -LiteralPath $setup -PathType Leaf)) { return 1 }
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = 1
    # -X disable-remote-debug, as v0.6.26 ran its bundled interpreter (PEP 768); an older Python ignores the word.
    $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = '1'
    # Its lines kept too, as Invoke-Setup keeps the core's: an uninstall reads its `removed:` line (Save-SignInLeft).
    $script:SetupLines = New-Object System.Collections.Generic.List[string]
    $script:StartRefused = $null
    try { & $Python -X disable-remote-debug $setup @Arguments | ForEach-Object { $script:SetupLines.Add([string]$_); Write-Host ('    ' + $_) } }
    catch {
        $why = Get-StartRefusal -Caught $_ -Program $Python
        if (-not $why) { throw }
        Write-EngineRefusal -Why $why
        return 1
    }
    finally { $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = $null }
    return $LASTEXITCODE
}

function Set-DesktopShortcut {
    <#
        The shortcut on the Desktop, where this run was asked about it: -DesktopShortcut or -NoDesktopShortcut, from the
        command line (the setup window's box is on its Finish page and asks the installed engine itself, once this run is
        over). Asked about nothing - -Silent alone, as winget runs it, and every update - it is left as it
        is. Either way it decides nothing: one that cannot be written is said (InstallerFlow reads these two lines for
        the Finish page), and the run goes on and ends as it would have.
    #>
    if (-not $DesktopShortcut -and -not $NoDesktopShortcut) { return }
    $word = if ($DesktopShortcut) { 'make' } else { 'remove' }
    try { $code = Invoke-Setup @('desktop-shortcut', $word) } catch { $code = 1 }
    if ($code -eq 0) {
        if ($DesktopShortcut) { Ok 'The shortcut on the Desktop is there' } else { Ok 'No shortcut of this installation is on the Desktop' }
    } elseif ($code -eq 3) {
        Warn 'Another shortcut with the same name is on the Desktop. It was left as it is, and none was made.'
    } else {
        Warn 'The desktop shortcut could not be changed. Everything else went on as usual.'
    }
}

function Install-KeptUninstaller {
    <#
        Keep a copy of this script in the installation, for the entry in Add or remove programs.

        The archive's own Uninstall.cmd is gone once a setup program has run: it unpacks the
        archive into a temporary folder and removes it. Windows' list of installed programs, and
        `winget uninstall` with it, runs a command line, so there has to be a file for that command
        to name. This script is that file - uninstalling is its -Uninstall branch, which asks the
        installed engine about the installation and needs nothing else from the archive.

        One file, in a folder of the installation's own, written beside its name and moved into
        place so a copy cut short is never the one that runs. A link or a junction where the
        folder should be is not followed and not replaced: the path is refused unless it resolves
        inside the verified root, the confinement every other write in this file keeps.

        Returns $true when the copy is there afterwards.
    #>
    param([string]$Source)
    $folder = Join-Path $OwnedHome 'uninstall'
    $target = Join-Path $folder 'install.ps1'
    if (-not (Test-PathInside $target $OwnedHome)) {
        Warn ('Not keeping an uninstaller: ' + $folder + ' is outside the verified installation.')
        return $false
    }
    $existing = Get-Item -LiteralPath $folder -Force -ErrorAction SilentlyContinue
    if ($existing -and (-not $existing.PSIsContainer -or $existing.LinkType)) {
        Warn ('Not keeping an uninstaller: ' + $folder + ' is not an ordinary folder.')
        return $false
    }
    if ((Resolve-Canonical $Source) -eq (Resolve-Canonical $target)) { return $true }
    $temp = $target + '.writing'
    try {
        if (-not $existing) { New-Item -ItemType Directory -Path $folder -ErrorAction Stop | Out-Null }
        Copy-Item -LiteralPath $Source -Destination $temp -Force -ErrorAction Stop
        Move-Item -LiteralPath $temp -Destination $target -Force -ErrorAction Stop
    } catch {
        Warn ('Could not keep an uninstaller: ' + $_.Exception.Message)
        $null = Remove-OwnedItem $temp
        return $false
    }
    return $true
}

function Test-DefaultHome {
    <#
        True when the installation root $Root is the ordinary one, `.codex-auto-resume` in the profile $Profile.

        The kept uninstaller (Install-KeptUninstaller), and with it the entry in Add or remove programs, is for the
        ordinary home. Whether CODEX_AUTO_RESUME_PLUGIN_HOME is set does not say which home this is: the Dashboard sets
        it to its own root for every update it starts (gui/DashboardMaintenance.cs, StartBootstrap), and that root is
        the ordinary home nearly always. Read as "set means moved", every update from the Dashboard kept no uninstaller,
        so no entry was ever written after one, and Repair could not add it (GitHub #43). So the root this run really
        installed is compared with the ordinary one.

        Both go through Resolve-Canonical, so one place has one spelling: a different case (the compare ignores it), a
        trailing separator, `.` and `..`, forward slashes, a `\\?\` prefix, an 8.3 short name (Windows PowerShell's
        GetFullPath gives the long name of a path that exists, and both exist here) and a junction are all the same
        folder. Environment variables are not expanded, on purpose: $InstallHome takes the variable as it is written, so
        a `%USERPROFILE%` in it names another folder, and $Root is the folder the files went to - which is what decides.
    #>
    param([string]$Root, [string]$Profile)
    if ([string]::IsNullOrWhiteSpace($Root) -or [string]::IsNullOrWhiteSpace($Profile)) { return $false }
    $ordinary = Resolve-Canonical (Join-Path $Profile '.codex-auto-resume')
    $here = Resolve-Canonical $Root
    if (-not $ordinary -or -not $here) { return $false }
    return [string]::Equals($ordinary, $here, [StringComparison]::OrdinalIgnoreCase)
}

function Protect-RelocatedHome {
    <#
        An installation root outside the person's profile $Profile (CODEX_AUTO_RESUME_PLUGIN_HOME) given an access list of
        its own: the person, SYSTEM and Administrators, full control, inherited by everything under it, and nothing
        inherited from above. A folder made under a drive root takes the root's `Authenticated Users: Modify`, and every
        other account on the PC could then replace the launcher, the program or the runtime that run as the person at
        each sign-in (v0.6.18 security review, R2). Inside the profile nothing changes: the profile is the person's own.

        Chosen over refusing such a home: an installation already relocated keeps working and is made private on its next
        update or repair, and nothing the person can do there today is taken away. Where the drive keeps no access list
        (FAT, exFAT) or the list cannot be written, it says so and goes on. Returns 'profile', 'protected' or 'failed'.
    #>
    param([string]$Root, [string]$Profile)
    if (-not [string]::IsNullOrWhiteSpace($Profile) -and (Test-PathInside $Root $Profile)) { return 'profile' }
    try {
        $person = [Security.Principal.WindowsIdentity]::GetCurrent().User
        $system = New-Object Security.Principal.SecurityIdentifier 'S-1-5-18'
        $administrators = New-Object Security.Principal.SecurityIdentifier 'S-1-5-32-544'
        $acl = New-Object Security.AccessControl.DirectorySecurity
        $acl.SetAccessRuleProtection($true, $false)
        $inherit = [Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
        foreach ($who in @($person, $system, $administrators)) {
            $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule(
                $who, [Security.AccessControl.FileSystemRights]::FullControl, $inherit,
                [Security.AccessControl.PropagationFlags]::None, [Security.AccessControl.AccessControlType]::Allow)))
        }
        (New-Object IO.DirectoryInfo $Root).SetAccessControl($acl)
        return 'protected'
    } catch {
        Warn ('The installation folder outside your profile could not be made private to you: ' + $_.Exception.Message)
        Write-Host '       Other accounts on this PC may be able to change its files. Install into your profile, or'
        Write-Host '       give the folder an access list that lets only you, SYSTEM and Administrators change it.'
        return 'failed'
    }
}

function Read-UninstallEntry {
    # The two values that say whose an entry in Add or remove programs is, or $null when there is none. The only
    # read of the registry in this file, and one of the two calls into it (Remove-UninstallEntry is the other);
    # tests stand in for both, so none of them reaches the real one.
    param([string]$Name)
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Uninstall\' + $Name)
    if ($null -eq $key) { return $null }
    try {
        return @{ InstallLocation = [string]$key.GetValue('InstallLocation'); UninstallString = [string]$key.GetValue('UninstallString') }
    } finally { $key.Close() }
}

function Remove-UninstallEntry {
    param([string]$Name)
    [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey('Software\Microsoft\Windows\CurrentVersion\Uninstall\' + $Name, $false)
}

function Remove-OwnUninstallEntry {
    <#
        Take this installation's entry in Add or remove programs away, and nobody else's.

        Called once, after every removal has succeeded: until then a failed uninstall stays listed, and the
        entry's own command is what runs it again. The engine writes the entry (src/codex_auto_resume/
        addremove.py) and would remove it too, early, in its own uninstall step; it is told not to
        (CODEX_AUTO_RESUME_KEEP_ENTRY) so that this is the only place it goes.

        An entry is this installation's when it is installed at this root and its command runs this root's
        kept uninstaller - the engine's own rule, in the same two conditions (addremove.owned): one of the
        command's arguments after the program it starts is the kept script. Both forms the engine writes are
        that: PowerShell's `-File "<root>\uninstall\install.ps1"`, and since v0.6.16 the installation's own
        program, `"<root>\CodexAutoResumeSettings.exe" "--uninstall" "<root>\uninstall\install.ps1"`, which
        the first version of this read only as the first and so left behind after every uninstall. One of the
        two fixed names, which differ by edition and never exist together; an entry that says anything else is
        left as it is.
    #>
    param([string]$Root)
    $kept = Resolve-Canonical (Join-Path (Join-Path $Root 'uninstall') 'install.ps1')
    foreach ($name in @('CodexAutoResume', 'CodexAutoResumeAdvanced')) {
        try {
            $entry = Read-UninstallEntry $name
            if ($null -eq $entry) { continue }
            $here = (Resolve-Canonical $entry.InstallLocation) -eq (Resolve-Canonical $Root)
            $runs = $false
            # The command's words as Windows reads them: a quoted one whole, any other up to a space. The first is
            # the program it starts, and is never the script.
            $words = @([regex]::Matches([string]$entry.UninstallString, '"([^"]*)"|(\S+)') |
                       ForEach-Object { if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value } })
            foreach ($word in @($words | Select-Object -Skip 1)) {
                if ($kept -and (Resolve-Canonical $word) -eq $kept) { $runs = $true }
            }
            if ($here -and $runs) {
                Step 'Removing the entry in Add or remove programs'
                Remove-UninstallEntry $name
            }
        } catch {
            Fail ('Could not remove the entry in Add or remove programs: ' + $_.Exception.Message)
        }
    }
}

function Remove-HomeLocks {
    <#
        -Purge: the watchers' lock files, the one thing of ours outside the installation (src/codex_auto_resume/win/
        homelock.py) - $Local\codex-auto-resume\homes\<sha256 of a Codex home's path>.lock and id-<volume>-<file
        index>.lock, empty files every installation of this Windows user shares. Only files of those two names go,
        never through a link, and each folder only once it is empty. A lock another installation's watcher holds is
        open and cannot be deleted: it stays, with the folders above it, and the uninstall goes on. Says what became
        of them in one line; nothing where there is no folder.
    #>
    param([string]$Local)
    if (-not $Local) { return }
    $top = Join-Path $Local 'codex-auto-resume'
    $folder = Join-Path $top 'homes'
    $topItem = Get-Item -LiteralPath $top -Force -ErrorAction SilentlyContinue
    if (-not $topItem -or -not $topItem.PSIsContainer) { return }
    if ($topItem.LinkType) { Step ('Left ' + $top + ': it is a link, not followed.'); return }
    $held = 0
    $folderItem = Get-Item -LiteralPath $folder -Force -ErrorAction SilentlyContinue
    if ($folderItem -and $folderItem.PSIsContainer -and $folderItem.LinkType) {
        Step ('Left ' + $folder + ': it is a link, not followed.')
        return
    }
    if ($folderItem -and $folderItem.PSIsContainer) {
        foreach ($file in @(Get-ChildItem -LiteralPath $folder -File -Force -ErrorAction SilentlyContinue)) {
            if ($file.LinkType -or $file.Name -notmatch '^([0-9a-f]{64}|id-[0-9a-f]{8}-[0-9a-f]{16})\.lock$') { continue }
            try { [IO.File]::Delete($file.FullName) } catch { $held++ }
        }
        if (@(Get-ChildItem -LiteralPath $folder -Force -ErrorAction SilentlyContinue).Count -eq 0) {
            try { [IO.Directory]::Delete($folder) } catch { }
        }
    }
    if (@(Get-ChildItem -LiteralPath $top -Force -ErrorAction SilentlyContinue).Count -eq 0) {
        try { [IO.Directory]::Delete($top) } catch { }
    }
    if (-not (Test-Path -LiteralPath $folder)) { Step ('Removed the watchers'' lock files in ' + $folder + '.') }
    elseif ($held -gt 0) {
        Step ('Left ' + $held + ' lock file(s) in ' + $folder + ': in use by another installation''s watcher.')
    } else { Step ('Left ' + $folder + ': it holds files that are not lock files.') }
}

function Get-PendingInstall {
    # A pre-record installer replaces app wholesale. Its complete tree without our tag
    # supersedes a leftover record, even after a downgrade to the same edition.
    param([string]$Root)
    $name = '.codex-auto-resume-installing'
    $path = Join-Path $Root $name
    if (-not (Test-Path -LiteralPath $path)) { return }
    $app = Join-Path $Root 'app'
    if ((Test-Path -LiteralPath (Join-Path $app '.codex-plugin\plugin.json') -PathType Leaf) -and
        -not (Test-Path -LiteralPath (Join-Path $app $name) -PathType Leaf)) { return }
    $line = [IO.File]::ReadAllText($path)
    if ($line -cnotmatch '\A(first|first-advanced|standard|advanced) (running|stopped) (on|off) ([0-9A-Za-z.+-]*)\z') {
        throw 'The unfinished installation record cannot be read. No program files were replaced. Uninstall, which keeps your settings, and install again.'
    }
    $returning = $Matches[1] -ceq 'first-advanced'
    $from = if ($returning) { 'first' } else { $Matches[1] }
    return @{ From = $from; Returning = $returning; Running = $Matches[2] -ceq 'running'
              Skip = $Matches[3] -ceq 'off'; Version = $Matches[4] }
}

function Save-PendingInstall {
    # The install mutex is held. Publish atomically before stopping a watcher or moving
    # anything. The copy journal cannot do this job: it ends before setup even starts.
    param([string]$From, [bool]$Running, [string]$Version)
    if (-not $From) { $From = 'first' }
    if ($Version -cnotmatch '\A[0-9A-Za-z.+-]*\z') { $Version = '' }
    $watch = if ($Running) { 'running' } else { 'stopped' }
    $signin = if ($SkipStartup) { 'off' } else { 'on' }
    $temp = $pendingPath + '.writing'
    if (Test-Path -LiteralPath $temp) { [IO.File]::Delete($temp) }
    $stream = [IO.File]::Open($temp, 'CreateNew', 'Write', 'None')
    try {
        $bytes = [Text.Encoding]::ASCII.GetBytes("$From $watch $signin $Version")
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
    # The record first, its tag after: a complete tree without the tag makes a record void, so a run cut short between
    # the two leaves a finished installation. The other way round the tag made a stale record true again (REV-INST-11).
    if (Test-Path -LiteralPath $pendingPath) { [IO.File]::Replace($temp, $pendingPath, [System.Management.Automation.Language.NullString]::Value) }
    else { [IO.File]::Move($temp, $pendingPath) }
    if (Test-Path -LiteralPath $AppDir) { Set-InstallTag }
}

function Set-InstallTag {
    if (-not (Test-Path -LiteralPath $installTag -PathType Leaf)) {
        [IO.File]::Open($installTag, 'CreateNew').Dispose()
    }
}

function Complete-InstallRecord {
    # The root record is authoritative. Losing power before the second delete
    # leaves only a harmless tag, which the next replacement takes away.
    [IO.File]::Delete($pendingPath)
    if (-not (Remove-OwnedItem $installTag)) { Warn 'A temporary installation tag could not be removed.' }
}

function Write-CopyJournal {
    <#
        Write down what is about to be moved aside, before any of it moves.

        The rollback further down only covers a failure this process survives to catch.
        A power cut between the move and the copy leaves the only complete tree under an
        `*.old-*` name - and the first thing the next run does is sweep every `*.old-*`
        directory away, so the recovery attempt is what destroys the installation. This
        file is the one thing that can tell that run the difference.

        Written atomically, because a half-written journal is worse than none: the text
        goes to a temporary name first and is then moved over the real one, so a crash
        during the write leaves either the previous journal or no journal at all.
        ConvertTo-Json, so whoever finds the file can read what happened to their
        installation without needing this script to explain it.
    #>
    param([string]$Path, [string]$Root, $Entries, [switch]$Copied)
    $moved = @()
    foreach ($entry in $Entries) {
        $moved += @{ name = $entry.src; target = $entry.dst; movedAside = $entry.aside }
    }
    # `copied` says whether the new trees were all in place when this was written: false before the copy starts, true
    # once it is done. A run that finds the journal with `copied` false knows a target that is there is half a copy,
    # not a tree to keep (v0.6.23 audit, N9); a journal without the field is an older run's and is read as before.
    $record = @{ version = 1
                 written = (Get-Date -Format 'yyyy-MM-ddTHH:mm:ssK')
                 home    = $Root
                 copied  = [bool]$Copied
                 moved   = $moved }
    $temp = $Path + '.writing'
    Set-Content -LiteralPath $temp -Value (ConvertTo-Json $record -Depth 4) -Encoding UTF8 -ErrorAction Stop
    Move-Item -LiteralPath $temp -Destination $Path -Force -ErrorAction Stop
}

function Restore-InterruptedCopy {
    <#
        Put back a program directory that an interrupted run left moved aside.

        Read before the sweep, because the sweep is the danger: a tree missing from its
        target and sitting under the aside name the journal records is the installation,
        not a leftover, and deleting it would leave nothing to install over.

        Both ends of every move are re-checked against the root this run already proved
        it owns. The journal is a file on disk like any other, and a path read out of a
        file is not permission to move something.

        Returns the aside paths the journal still accounts for, so the sweep that
        follows leaves them where they are until this run has written a complete copy.
    #>
    param([string]$Path, [string]$Root)
    $claimed = @()
    if (-not (Test-Path -LiteralPath $Path)) { return ,$claimed }
    try {
        $record = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json
    } catch {
        Warn 'An interrupted installation left a journal here that cannot be read.'
        Write-Host ('       ' + $Path)
        # An empty protected set would let the caller sweep every *.old-* tree,
        # including the only complete installation the unreadable journal described.
        # Refuse before the sweep rather than interpreting unknown as nothing to keep.
        throw 'Installation stopped before moving or sweeping anything. Preserve the journal and *.old-* folders for repair.'
    }
    if (-not $record -or -not $record.PSObject.Properties.Match('moved').Count -or
        $null -eq $record.moved -or @($record.moved).Count -eq 0) {
        throw 'The interrupted-installation journal has no usable move records. Nothing was moved or swept.'
    }
    # Validate the entire list before moving its first tree. Skipping a malformed
    # entry would give the sweep permission to delete the tree that entry described.
    foreach ($entry in @($record.moved)) {
        foreach ($field in @('name', 'target', 'movedAside')) {
            if ($null -eq $entry -or -not $entry.PSObject.Properties.Match($field).Count -or
                $entry.$field -isnot [string] -or [string]::IsNullOrWhiteSpace($entry.$field)) {
                throw 'The interrupted-installation journal contains an invalid move record. Nothing was moved or swept.'
            }
        }
    }
    $unfinished = $record.PSObject.Properties.Match('copied').Count -gt 0 -and $record.copied -eq $false
    foreach ($entry in @($record.moved)) {
        $target = $entry.target
        $aside  = $entry.movedAside
        if ([string]::IsNullOrWhiteSpace($target) -or [string]::IsNullOrWhiteSpace($aside)) { continue }
        if (-not (Test-PathInside $aside $Root) -or -not (Test-PathInside $target $Root)) {
            Warn ('The journal names a path outside this installation; ignoring it: ' + $aside)
            continue
        }
        $canonical = Resolve-Canonical $aside
        if ($canonical) { $claimed += $canonical }
        # The target being there means the copy got far enough to recreate it, so the
        # aside copy is a leftover this run will replace rather than the only one left.
        #
        # Unless the journal says the copy was not finished (`copied` false): then the target is half a copy, and the
        # aside tree is still the installation. Left as it was, the half-copied `app\src` could lack the advanced
        # package, read as the standard edition, and an agreed "change" installed the advanced edition from standard
        # with every feature off (v0.6.23 audit, N9). The half is cleared and the whole tree put back, as a failed
        # copy's own rollback does, before anything reads which edition is installed.
        if (Test-Path -LiteralPath $target) {
            if (-not $unfinished -or -not (Test-Path -LiteralPath $aside)) { continue }
            Step ('Clearing the half-copied ' + $entry.name + ' folder an interrupted installation left')
            if (-not (Remove-OwnedItem $target)) {
                Warn ('Could not clear ' + $target + '; it was left as it is, with the whole copy aside.')
                continue
            }
        }
        if (-not (Test-Path -LiteralPath $aside)) { continue }
        Step ('Putting back the ' + $entry.name + ' folder an interrupted installation left aside')
        try {
            Move-Item -LiteralPath $aside -Destination $target -ErrorAction Stop
            Ok ('Restored ' + $target)
            $claimed = @($claimed | Where-Object { $_ -ne $canonical })
        } catch {
            Warn ('Could not put ' + $aside + ' back as ' + $target + ': ' + $_.Exception.Message)
            Write-Host '       It was left exactly where it is and nothing will sweep it up.'
            Write-Host '       Close the ChatGPT/Codex app and run this installer again.'
        }
    }
    return ,$claimed
}

# What a failed migration's put-back must know of the Python version it puts back (Undo-Migration): the state's schema
# and the advanced settings' form each version reads. scripts/bootstrap.ps1's own tables at v0.6.26, copied as they are,
# with the three functions that read them (Get-VersionParts, Compare-ProductVersion, Get-SinceValue):
# tests/test_rust_install_undo_state.py holds each line to the tag's. The first row of each is v0.6.26's own, which the
# Rust version keeps (D13): a state on schema 5, advanced settings on form 9.
$StateSchemaSince = @(@('0.6.16-beta', 5), @('0.6.15', 4), @('0.6.15-beta', 5), @('0.6.11-beta', 4), @('0.6.0', 3))
# Older than every row: v0.5.2 to v0.5.7, whose store is schema 2 (store.py SCHEMA_VERSION at each of their tags), which
# the core's downgrade-state writes too (`--to 2`). The bootstrap offers none of them, so its table stops at v0.6.0.
$StateSchemaBefore = 2
$AdvancedStateSince = @(@('0.6.20-beta.3', 9), @('0.6.19-beta', 8), @('0.6.16-beta.4', 7), @('0.6.16-beta.3', 5), @('0.6.16-beta', 4),
                        @('0.6.15', 3), @('0.6.15-beta', 4), @('0.6.14', 3), @('0.6.11-beta.2', 2), @('0.6.11-alpha', 1))
$AdvancedReadableFrom = 7
$AdvancedMarkSince = '0.6.17'

function Get-VersionParts {
    param([string]$Version)
    # Get-PluginVersion's rule, with a ceiling on each number so it stays an integer.
    if ($Version -cnotmatch '^([0-9]{1,6})\.([0-9]{1,6})\.([0-9]{1,6})(?:-(alpha|beta)(?:\.([2-9]|[1-9][0-9]{1,2}))?)?\z') {
        throw ('Not a version this product uses: ' + $Version)
    }
    # A fourth and a fifth part order the pre-releases just before their own release - the
    # stage, then its number, where the plain word is the stage's first:
    # 0.6.11-alpha < 0.6.11-alpha.2 < 0.6.11-beta < 0.6.11-beta.2 < 0.6.11.
    $stage = 2
    $number = 0
    if ($Matches[4] -ceq 'alpha') { $stage = 0 }
    elseif ($Matches[4] -ceq 'beta') { $stage = 1 }
    if ($stage -lt 2) {
        $number = 1
        if ($Matches[5]) { $number = [int]$Matches[5] }
    }
    return @([int]$Matches[1], [int]$Matches[2], [int]$Matches[3], $stage, $number)
}

function Compare-ProductVersion {
    param([string]$Left, [string]$Right)
    # -1, 0 or 1, as integers. Compared as text, '0.10.0' sorts before '0.9.0' and the tenth
    # minor release of a line would look like a downgrade.
    $a = Get-VersionParts $Left
    $b = Get-VersionParts $Right
    for ($i = 0; $i -lt 5; $i++) {
        if ($a[$i] -lt $b[$i]) { return -1 }
        if ($a[$i] -gt $b[$i]) { return 1 }
    }
    return 0
}

function Get-SinceValue {
    # The value a table of (version, value) rows, newest first, gives $Version: the first row whose
    # version it is at or past - or $null where it is older than all of them.
    param([string]$Version, $Table)
    foreach ($row in $Table) {
        if ((Compare-ProductVersion -Left $Version -Right $row[0]) -ge 0) { return $row[1] }
    }
    return $null
}

function Convert-StateForPutBack {
    <#
        The state made readable for the Python version a failed migration puts back (-Version, read from its own
        manifest in the tree set aside), while the new core is still in place and its watcher has ended. The new setup
        opened the state (the core's `install` step, as v0.6.26's did), which raised an older schema to this version's
        own; put back over it, a version on schema 4 or older refuses it (v0.6.10's watcher ends with 4,
        EXIT_SCHEMA_NEWER) and recovers nothing. So the new core is asked what scripts/bootstrap.ps1's
        Convert-StateForOlder asks an installed version before an older one is installed - `downgrade-state --to <that
        version's schema> --stop-watcher`, which keeps a copy of the state as it was beside it
        (state.v<n>-backup-<stamp>.sqlite) - and its one `downgrade:` line is read as that function reads it.
        'kept' where nothing is to be converted (no state, or a version on this version's own schema), 'unread' where
        the version cannot be read; else Convert-StateForOlder's answers: 'converted <five numbers>', 'nothing',
        'watcher-running' (refused: a watcher holds the state) or 'failed' (anything else).
    #>
    param($Version)
    $state = Join-Path (Join-Path $OwnedHome 'config') 'state.sqlite'
    if (-not (Test-Path -LiteralPath $state -PathType Leaf)) { return 'kept' }
    try { $schema = Get-SinceValue -Version ([string]$Version) -Table $StateSchemaSince }
    catch { return 'unread' }
    if ($null -eq $schema) { $schema = $StateSchemaBefore }
    if ($schema -ge $StateSchemaSince[0][1]) { return 'kept' }
    if (-not (Test-Path -LiteralPath $Core -PathType Leaf)) { return 'failed' }
    $code = Invoke-Setup @('downgrade-state', '--to', [string]$schema, '--stop-watcher')
    $lines = @($script:SetupLines | Where-Object { $_.StartsWith('downgrade: ', [StringComparison]::Ordinal) })
    if ($lines.Count -ne 1) { return 'failed' }
    $line = $lines[0]
    if ($code -eq 0 -and $line -cmatch '^downgrade: converted ([0-9]{1,9}) ([0-9]{1,9}) ([0-9]{1,9}) ([0-9]{1,9}) ([01])\z') {
        $numbers = @($Matches[1], $Matches[2], $Matches[3], $Matches[4], $Matches[5])
        return ('converted ' + (@($numbers | ForEach-Object { [string][int]$_ }) -join ' '))
    }
    if ($code -eq 0 -and $line -ceq 'downgrade: nothing') { return 'nothing' }
    if ($code -eq 3 -and $line -ceq 'downgrade: watcher-running') { return 'watcher-running' }
    return 'failed'
}

function Save-AdvancedSettings {
    <#
        Before a migration's new setup runs, where the new version is the advanced edition: a copy of the advanced
        settings' folder (config\advanced) beside it, `advanced.migrating`, for Undo-Migration to put back
        (Restore-AdvancedSettings). That setup and the watcher it starts change them: the advanced core opens them on its
        own form (9), which an advanced Python version before v0.6.17, or on a form below 7, cannot read (every
        advanced feature is off there: the bootstrap's `advanced-off`), and entering the advanced edition from the
        standard one (`--edition-from standard`) turns every advanced feature off (car-adv plug.rs edition_changed,
        arming.rs, on entering the edition). Where there is no such folder, that is written down, and a folder the new version
        makes there goes aside again. A link is never followed: nothing is copied, and nothing is put back.
    #>
    $script:AdvancedCopy = $null
    $folder = Join-Path (Join-Path $OwnedHome 'config') 'advanced'
    $copy = $folder + '.migrating'
    if (Test-Path -LiteralPath $copy) { $null = Remove-OwnedItem $copy }
    $item = Get-Item -LiteralPath $folder -Force -ErrorAction SilentlyContinue
    if (-not $item) { $script:AdvancedCopy = @{ Path = $folder; Copy = $null }; return }
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return }
    try {
        Copy-Item -LiteralPath $folder -Destination $copy -Recurse -Force -ErrorAction Stop
        $script:AdvancedCopy = @{ Path = $folder; Copy = $copy }
    } catch {
        Warn ('Could not keep a copy of ' + $folder + ' to put back: ' + $_.Exception.Message)
        if (Test-Path -LiteralPath $copy) { $null = Remove-OwnedItem $copy }
    }
}

function Restore-AdvancedSettings {
    <#
        Undo-Migration's half for the advanced settings, once the Python trees are back (-Version, that version's own):
        the copy Save-AdvancedSettings kept goes back where the new setup was told the edition changed (it turned every
        advanced feature off), or where the version put back is an advanced one on an older form that does not read
        the readable-from mark - scripts/bootstrap.ps1's rule for `advanced-off` (Get-VersionVerdict), from the same
        tables. What the new version left there is kept beside it (`advanced.rust-<stamp>`), as the core keeps the state
        it converts. Otherwise the copy goes, and the settings stay as the new version left them, which that version
        reads.
    #>
    param($Version)
    $kept = $script:AdvancedCopy
    $script:AdvancedCopy = $null
    if ($null -eq $kept) { return }
    $back = [bool]$script:MigrationEditionFrom
    if (-not $back -and (Get-Edition -Src (Join-Path $AppDir 'src')) -eq 'advanced') {
        try {
            $form = Get-SinceValue -Version ([string]$Version) -Table $AdvancedStateSince
            $readsMark = (Compare-ProductVersion -Left ([string]$Version) -Right $AdvancedMarkSince) -ge 0 -and
                         $form -ge $AdvancedReadableFrom
            $back = $form -ne $AdvancedStateSince[0][1] -and -not $readsMark
        } catch { $back = $false }
    }
    if (-not $back) {
        if ($kept.Copy) { $null = Remove-OwnedItem $kept.Copy }
        return
    }
    $changed = $false
    try {
        if (Test-Path -LiteralPath $kept.Path) {
            Move-Item -LiteralPath $kept.Path -Destination ($kept.Path + '.rust-' + (Get-Date -Format 'yyyyMMddHHmmss')) -ErrorAction Stop
            $changed = $true
        }
        if ($kept.Copy) {
            Move-Item -LiteralPath $kept.Copy -Destination $kept.Path -ErrorAction Stop
            $changed = $true
        }
    } catch {
        Warn ('Could not put back ' + $kept.Path + ': ' + $_.Exception.Message)
        return
    }
    if ($changed) { Ok 'Its advanced settings were put back as they were; what this version left of them is kept beside them' }
}

function Save-MigratedFile {
    <#
        Before a migration replaces a file at the root that the Python version had - the window, its icon, the kept
        uninstaller - a copy of it beside it (`<name>.migrating`), for Undo-Migration to put back. Where the file is
        not there (a Python version before v0.6.17 kept no uninstaller), the path is written down instead: what this
        run adds there, Undo-Migration takes away again, and nothing is left naming it (review 9, B1) - with the
        folder it is in where that was not there either (uninstall\ before v0.6.17), after the file: a put-back leaves
        the home as that version had it (seat oldup).
    #>
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        $script:MigrationAdded += $Path
        $folder = Split-Path -Parent $Path
        if (-not (Test-Path -LiteralPath $folder)) { $script:MigrationAdded += $folder }
        return
    }
    $copy = $Path + '.migrating'
    try {
        Copy-Item -LiteralPath $Path -Destination $copy -Force -ErrorAction Stop
        $script:MigrationKept += @{ Path = $Path; Copy = $copy }
    } catch {
        Warn ('Could not keep a copy of ' + $Path + ' to put back: ' + $_.Exception.Message)
    }
}

function Undo-Migration {
    <#
        A migration from a Python version whose new setup did not complete (PLAN 6.5): the Python version is put back as
        it was, so a failed update never leaves less than there was. The new core is asked to stop a watcher it may have
        started; the new trees are cleared and the old ones moved back from where this run set them aside (the journal
        still names them, so a run cut short here finds them again); the window, its icon and the kept uninstaller are
        put back from their copies, and what the migration added where the Python version had nothing is taken away
        (the kept uninstaller of a version before v0.6.17, with the entry in Add or remove programs that names it).
        Then the Python version's own engine runs its `setup --keep-state` - always, whether or not a watcher ran
        before (review 9, B1): the Rust setup may have written the start at sign-in, the link handler and the entry
        onto app\bin before it failed, and only that setup writes them back onto the Python programs (its
        startup.belongs_to knows the Rust Run value by its --home). Where no watcher ran, `--watcher-was-stopped` is
        passed to a version that knows it (v0.6.16 on), so a stopped watcher stays stopped; an older version starts
        its watcher, as its own setup always did. Returns what was done, for the last word: 'restored' (every tree
        back and its setup ran), 'unregistered' (every tree back, its setup did not complete), 'partial' (a tree
        could not be put back: this version left in place, the Python trees aside), 'kept-new' (the new watcher
        did not end, or the state could not be converted for the Python version, so nothing was put back and the
        migration was finished instead).
        Before anything moves, the state is converted for the Python version's schema (Convert-StateForPutBack), and once
        its trees are back, its advanced settings are put back where it could not read them (Restore-AdvancedSettings).
    #>
    param($Moved, [bool]$WasRunning)
    $script:PendingMigration = $null
    # Undo starts the Python watcher itself (its setup, below); the `finally`'s Start-StoppedWatcher must not again.
    $script:WatcherStoppedForUpdate = $false
    # The new watcher has ended before anything is moved (review 9, B2): by its process and by its mutex, with the
    # hand-over's own minute. A put-back under a host still running deleted what it could of app\ around it - the
    # core, the scripts, the data - and could not move the Python tree back: neither version was left. Where it does
    # not end, nothing is put back: the new version is whole and running, so the migration is finished instead.
    if (Test-Path -LiteralPath $Core -PathType Leaf) { $null = Invoke-Setup @('stop') }
    if (-not (Wait-WatcherEnded)) {
        Fail 'The new version''s watcher did not stop within a minute, so the Python version was not put back.'
        Write-Host '       It was asked to stop, and was not stopped any other way. Putting the Python version back under it'
        Write-Host '       would have left neither version whole, so this version stays installed.'
        Complete-Migration -Moved $Moved
        return 'kept-new'
    }
    # The state, for the Python version this puts back (portfixb :138): converted to that version's schema while this
    # version's core is still in place and nothing has moved. Where it cannot be, nothing is put back either: that
    # version would refuse the state this one left, and neither would recover anything, while this one is whole - so the
    # migration is finished instead, as where its watcher does not end.
    $pythonVersion = $null
    foreach ($undo in $Moved) { if ([string]$undo.to -ieq [string]$AppDir) { $pythonVersion = Get-AppVersion -Root $undo.from } }
    # Where the new version's setup never ran - its program was taken away or stopped before it (issue #80) - the state is
    # still the Python version's own: there is nothing to convert, and no program to ask.
    $converted = 'kept'
    if (-not ((Test-Path variable:script:SetupNeverRan) -and $script:SetupNeverRan)) {
        $converted = Convert-StateForPutBack -Version $pythonVersion
    }
    if ($converted -ceq 'watcher-running' -or $converted -ceq 'failed') {
        if ($converted -ceq 'watcher-running') {
            Fail 'A watcher held the state when it was to be converted for the Python version, so that version was not put back.'
        } else {
            Fail 'The state could not be converted for the Python version that was installed, so that version was not put back.'
        }
        Write-Host '       That version would have refused the state this one left, and neither would have recovered anything,'
        Write-Host '       so this version stays installed, with the state as it left it.'
        Complete-Migration -Moved $Moved
        return 'kept-new'
    }
    if ($converted -ceq 'unread') {
        Warn 'The Python version that was installed names no version this installer can read, so the state was not converted for it.'
    } elseif ($converted -clike 'converted *') {
        Ok ('The state was converted for v' + $pythonVersion + ', which is put back; a copy of it as it was is kept beside it')
    }
    # Then the trees change places by renames alone, all or nothing: each new tree aside first (`.old-<stamp>-new`,
    # which the next run's sweep takes), then each Python tree back. A rename either happens or does not, so a file
    # still held can never leave half a tree; where one does not happen, every rename made is turned back, and the
    # Python trees stay aside under the names the journal keeps for them.
    $stamp = Get-Date -Format 'yyyyMMddHHmmss'
    $asideNew = @()
    $back = @()
    $failed = $null
    foreach ($undo in $Moved) {
        if (-not (Test-Path -LiteralPath $undo.to)) { continue }
        $rename = $undo.to + '.old-' + $stamp + '-new'
        try {
            Move-Item -LiteralPath $undo.to -Destination $rename -ErrorAction Stop
            $asideNew += @{ from = $rename; to = $undo.to }
        } catch { $failed = $undo; break }
    }
    if ($null -eq $failed) {
        foreach ($undo in $Moved) {
            try {
                Move-Item -LiteralPath $undo.from -Destination $undo.to -ErrorAction Stop
                $back += $undo
            } catch { $failed = $undo; break }
        }
    }
    if ($null -ne $failed) {
        foreach ($undo in $back) { Move-Item -LiteralPath $undo.to -Destination $undo.from -ErrorAction SilentlyContinue }
        foreach ($new in $asideNew) { Move-Item -LiteralPath $new.from -Destination $new.to -ErrorAction SilentlyContinue }
        Fail 'The Python version that was installed could not be put back:'
        Write-Host ('       ' + $failed.from + ' could not be put back at ' + $failed.to)
        Write-Host '       It is kept under that name until an installation completes, and this version was left in place.'
        Write-Host '       Close the ChatGPT/Codex app and run this installer again.'
        return 'partial'
    }
    foreach ($new in $asideNew) { $null = Remove-OwnedItem $new.from }
    Restore-AdvancedSettings -Version $pythonVersion
    foreach ($kept in @($script:MigrationKept)) {
        try { Move-Item -LiteralPath $kept.Copy -Destination $kept.Path -Force -ErrorAction Stop }
        catch { Warn ('Could not put back ' + $kept.Path + ': ' + $_.Exception.Message) }
    }
    $script:MigrationKept = @()
    $keptUninstaller = Join-Path (Join-Path $OwnedHome 'uninstall') 'install.ps1'
    foreach ($added in @($script:MigrationAdded)) {
        # The entry this run's setup wrote names the kept uninstaller; it goes first, while the file it names is there
        # for Remove-OwnUninstallEntry to know it by.
        if ([string]$added -ieq $keptUninstaller) { Remove-OwnUninstallEntry -Root $OwnedHome }
        $null = Remove-OwnedItem $added
    }
    $script:MigrationAdded = @()
    if (Test-Path -LiteralPath $Journal) { $null = Remove-OwnedItem $Journal }
    Ok 'The Python version that was installed here was put back as it was'
    # The put-back version's own words (Get-KeepStateSetup): v0.5.x takes no --keep-state.
    $restartArgs = @(Get-KeepStateSetup (Get-AppVersion -Root $AppDir))
    if ($SkipStartup) { $restartArgs += '--no-startup' }
    if (-not $WasRunning -and (Test-KnowsWatcherWasStopped (Get-AppVersion -Root $AppDir))) { $restartArgs += '--watcher-was-stopped' }
    $code = Invoke-InstalledEngine $restartArgs
    # 2: everything done, the watcher only not confirmed (plugin_setup.py EXIT_UNCONFIRMED).
    if ($code -eq 0 -or $code -eq 2) {
        Ok 'Its own setup wrote its start at sign-in, its link handler and its entry onto its programs again'
        if ($WasRunning -and $code -eq 0) { Ok 'Its watcher was started again' }
        elseif ($WasRunning) {
            Warn 'Its watcher, stopped for this update, could not be confirmed running, so nothing may be recovered now.'
            Write-Host '       Open Start Menu > Codex Auto Resume and use Start watcher, or sign out and back in.'
        }
        # The transaction also ends when the previous installation has been
        # put back and its own setup confirmed. It may be picked again.
        if ($code -eq 0) { Complete-InstallRecord }
        return 'restored'
    }
    Warn 'Its own setup did not complete: its start at sign-in and its link handler may still name the programs that were removed.'
    if ($WasRunning) { Write-Host '       Its watcher, stopped for this update, is not running, so nothing is being recovered now.' }
    Write-Host '       Install that version again (the Dashboard''s Install another version, or its own installer) to write them back.'
    return 'unregistered'
}

function Resolve-MigratingCopies {
    <#
        The `<name>.migrating` copies a migration that was cut short left (Save-MigratedFile: the window, its icon, the
        kept uninstaller), and of the advanced settings' folder (Save-AdvancedSettings). Where the installation is a
        Python version (-PythonInstalled: the trees are its own again, put back by Restore-InterruptedCopy or never
        replaced), each copy is that version's own file and goes back over the one there; beside a Rust installation
        the copy is a leftover and is removed. Each one only inside the verified root, as every other change here.
    #>
    param([bool]$PythonInstalled)
    $copies = @('CodexAutoResumeSettings.exe.migrating', 'codex-auto-resume.ico.migrating', 'uninstall\install.ps1.migrating') |
        ForEach-Object { Get-Item -LiteralPath (Join-Path $OwnedHome $_) -Force -ErrorAction SilentlyContinue } |
        Where-Object { -not $_.PSIsContainer }
    foreach ($copy in $copies) {
        if ($copy.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        $target = $copy.FullName.Substring(0, $copy.FullName.Length - '.migrating'.Length)
        if (-not (Test-PathInside $copy.FullName $OwnedHome) -or -not (Test-PathInside $target $OwnedHome)) { continue }
        if ($PythonInstalled) {
            try {
                Move-Item -LiteralPath $copy.FullName -Destination $target -Force -ErrorAction Stop
                Ok ('Put back ' + $target + ', which an interrupted update had replaced')
            } catch { Warn ('Could not put back ' + $target + ': ' + $_.Exception.Message) }
        } else {
            $null = Remove-OwnedItem $copy.FullName
        }
    }
    # And the copy of the advanced settings' folder (Save-AdvancedSettings): beside a Python version it goes back, what is
    # there now kept beside it as Restore-AdvancedSettings keeps it; beside a Rust installation it is a leftover.
    $folder = Join-Path (Join-Path $OwnedHome 'config') 'advanced'
    $kept = Get-Item -LiteralPath ($folder + '.migrating') -Force -ErrorAction SilentlyContinue
    if ($kept -and $kept.PSIsContainer -and -not ($kept.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        if ($PythonInstalled) {
            try {
                if (Test-Path -LiteralPath $folder) {
                    Move-Item -LiteralPath $folder -Destination ($folder + '.rust-' + (Get-Date -Format 'yyyyMMddHHmmss')) -ErrorAction Stop
                }
                Move-Item -LiteralPath $kept.FullName -Destination $folder -ErrorAction Stop
                Ok ('Put back ' + $folder + ', which an interrupted update had changed')
            } catch { Warn ('Could not put back ' + $folder + ': ' + $_.Exception.Message) }
        } else {
            $null = Remove-OwnedItem $kept.FullName
        }
    }
}

function Test-KnowsWatcherWasStopped {
    # Whether a Python version's plugin_setup.py takes `setup --watcher-was-stopped`: from the v0.6.16 final on (no
    # v0.6.16 pre-release has it, and argparse refuses a word it does not know with 2).
    param([string]$Version)
    if ([string]$Version -notmatch '^(\d+)\.(\d+)\.(\d+)(-.+)?$') { return $false }
    $number = [version]('{0}.{1}.{2}' -f $Matches[1], $Matches[2], $Matches[3])
    if ($number -gt [version]'0.6.16') { return $true }
    return ($number -eq [version]'0.6.16' -and -not $Matches[4])
}

function Get-KeepStateSetup {
    <#
        The words that run a version's own `setup` without changing a decision a person made: `setup --keep-state` - from
        v0.6.0 on, and for this version's core - and for v0.5.0 to v0.5.7, which have no such word (their argparse refuses
        it with 2, the same code as plugin_setup.py's EXIT_UNCONFIRMED, so a put-back read its refusal as done and left
        the start at sign-in and the link handler on the programs it had just removed: seat oldup), plain `setup`, the
        line their own bootstraps' repair branch ran. A version that cannot be read takes --keep-state.
    #>
    param([string]$Version)
    if ([string]$Version -match '^(\d+)\.(\d+)\.(\d+)(-.+)?$' -and
        [version]('{0}.{1}.{2}' -f $Matches[1], $Matches[2], $Matches[3]) -lt [version]'0.6.0') { return 'setup' }
    # Two words written out, so @(Get-KeepStateSetup ...) is the two of them, never one array inside another.
    return @('setup', '--keep-state')
}

function Wait-WatcherEnded {
    <#
        Whether this installation's watcher has ended, waiting up to the hand-over's minute: no process of it is left
        (Get-OwnedWatcherProcess, by its image) and its mutex is let go (the installed core's `watcher-running` answers
        anything but 0 - 2 is "not running" in plugin_setup.py's contract, which the core keeps). Both, because a
        process can outlive its mutex by the moments it takes to end, and its files are held until it has. A core that
        cannot be started leaves the process alone to decide. Only waits: nothing is ever ended here.
    #>
    $deadline = (Get-Date).AddSeconds(60)
    while ($true) {
        if ((Get-OwnedWatcherProcess).Count -eq 0) {
            $free = $true
            if (Test-Path -LiteralPath $Core -PathType Leaf) {
                $ErrorActionPreference = 'Continue'
                $global:LASTEXITCODE = 1
                try { $null = @(& $Core 'watcher-running' 2>$null) }
                catch {
                    $why = Get-StartRefusal -Caught $_ -Program $Core
                    if (-not $why) { throw }
                    Write-EngineRefusal -Why $why
                }
                $free = $LASTEXITCODE -ne 0
            }
            if ($free) { return $true }
        }
        if ((Get-Date) -ge $deadline) { return $false }
        Start-Sleep -Milliseconds 500
    }
}

function Remove-LeftLauncher {
    <#
        The watcher launcher a Python version left at the root (`watcher-launcher.py`, 36,829 bytes in v0.6.26): this version's
        watcher is its host, and nothing here reads the file (car-control's start paths take it only where there is no
        host; a Rust installation is told by its host and runtime.json), so a home updated from that version kept an
        unused program file that a home made fresh never has (beta.3's live check, V4 note 4). It goes once the new setup has
        run - after Complete-Migration, never before, so Undo-Migration still finds the Python version whole - on every
        update and repair, so a home an earlier version of this one migrated is tidied too. Going back to v0.6.26 writes
        its own again: its installer's install_launcher copies it on every install, whatever the home held. A file a
        running program still holds stays, and the next run retries; nothing here says so, as nothing is wrong.
    #>
    $path = Join-Path $OwnedHome 'watcher-launcher.py'
    if (Test-Path -LiteralPath $path -PathType Leaf) { $null = Remove-OwnedItem $path }
}

# The proof that a folder is ours (car-config paths.rs OWNER_MARKER), and the note that an uninstall got as far as its
# program files: from then on nothing is left to ask the core, which goes with them.
$OwnerMarker = '.owned-by-codex-auto-resume'
$RemovalNote = '.codex-auto-resume-removing'

function Test-OrdinaryFile {
    # A plain file, not a folder and not a link.
    param([string]$Path)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    return [bool]($item -and -not $item.PSIsContainer -and -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint))
}

function Write-RemovalFile {
    # $Name at the root, unless it is there. Whether it is there afterwards.
    param([string]$Name, [string]$Text)
    $path = Join-Path $OwnedHome $Name
    if (Test-OrdinaryFile $path) { return $true }
    try {
        $stream = [IO.File]::Open($path, 'CreateNew', 'Write', 'None')
        try {
            $bytes = [Text.Encoding]::ASCII.GetBytes($Text + "`r`n")
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush($true)
        } finally { $stream.Dispose() }
        return $true
    } catch { return $false }
}

$PickRecord = '.codex-auto-resume-pick.json'
$PickUninstaller = '.codex-auto-resume-pick-uninstaller.ps1'

function Get-StateForm {
    # SQLite's user_version, or its file change counter in the store's rollback journal mode.
    param([string]$Path, [switch]$Change)
    try {
        $stream = [IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            $head = New-Object byte[] 64
            if ($stream.Read($head, 0, 64) -ne 64) { return $null }
        } finally { $stream.Dispose() }
        if ([Text.Encoding]::ASCII.GetString($head, 0, 15) -cne 'SQLite format 3') { return $null }
        if ($Change) {
            if ($head[18] -ne 1 -or $head[19] -ne 1) { return $null }
            return (16777216 * [int64]$head[24] + 65536 * $head[25] + 256 * $head[26] + $head[27])
        }
        return [int](16777216 * [int64]$head[60] + 65536 * $head[61] + 256 * $head[62] + $head[63])
    } catch { return $null }
}

function Restore-PickedState {
    <#
        Install another version... converted the state for an older version, and a restart ended it before that version's
        installer ran (scripts/bootstrap.ps1, Save-PickRecord): the copy it took of the state goes back before this version
        opens the converted one, which has lost what the older version cannot hold (REV-INST-5). Only while nothing has
        opened it since - it is still on the older schema - and only for the installation that record is of. The entry in
        Settings > Apps, its uninstaller and the watcher are this installation's own to make again.
    #>
    param([string]$Root, [string]$Installed, [switch]$WasRunning)
    $path = Join-Path $Root $PickRecord
    if (-not $Installed -or -not (Test-OrdinaryFile $path)) { return }
    $record = $null
    try { $record = [IO.File]::ReadAllText($path) | ConvertFrom-Json | Select-Object -Property installed, before, change, stopped } catch { return }
    if (-not $record -or [string]$record.installed -cne $Installed) { return }
    if ($WasRunning) { return ($record.stopped -is [bool] -and -not $record.stopped -and $record.before -is [array]) }
    $config = Join-Path $Root 'config'
    $state = Join-Path $config 'state.sqlite'
    $known = @($record.before | Where-Object { $_ })
    $copy = @(Get-ChildItem -LiteralPath $config -File -Filter 'state.v*-backup-*.sqlite' -ErrorAction SilentlyContinue |
              Where-Object { $_.Name -cmatch '^state\.v[345]-backup-[0-9]{8}T[0-9]{6}Z\.sqlite\z' -and
                             -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
                             $known -cnotcontains ($_.Name + '|' + $_.LastWriteTimeUtc.Ticks + '|' + $_.Length) } |
              Sort-Object -Property Name -Descending) | Select-Object -First 1
    $form = Get-StateForm $state
    if (-not $copy -or $null -eq $form -or $form -ge (Get-StateForm $copy.FullName)) { return }
    $log = New-Object IO.FileInfo ($state + '-wal')
    if ($log.Exists -and $log.Length -gt 0) { return }
    $writing = $state + '.restoring'
    # More than once: a virus scan holds a file that was just written for a moment.
    for ($try = 1; $try -le 5; $try++) {
        $guard = $null
        try {
            # The single commit Save-PickRecord allowed, with writers excluded until Replace.
            $guard = [IO.File]::Open($state, 'Open', 'Read', 'Read, Delete')
            if ($null -eq $record.change -or (Get-StateForm $state -Change) -ne $record.change -or
                [IO.File]::Exists($state + '-journal') -or [IO.File]::Exists($state + '-wal')) {
                return
            }
            [IO.File]::Copy($copy.FullName, $writing, $true)
            # [NullString]: a plain $null reaches .NET as an empty path, which Replace refuses.
            [IO.File]::Replace($writing, $state, [System.Management.Automation.Language.NullString]::Value)
            Ok 'The recovery history was put back as it was before "Install another version..." was interrupted'
            return
        } catch { Start-Sleep -Milliseconds 300 }
        finally { if ($guard) { $guard.Dispose() } }
    }
    Remove-Item -LiteralPath $writing -Force -ErrorAction SilentlyContinue
    Warn ('The recovery history stays as "Install another version..." left it; its copy is ' + $copy.FullName)
}

# The record of the "Run at Windows sign-in" choice an uninstall that keeps the data leaves beside edition-left.txt
# (v0.6.27-beta.4, the maintainer's decision 7 of 2026-12-10; gui/InstallerFlow.cs SignInLeftFile and SignInLeftAt read it).
$SignInLeftName = 'sign-in-left.txt'

function Save-SignInLeft {
    <#
        After an uninstall that keeps the data: whether this installation started at Windows sign-in, as `on` or `off`
        in config\sign-in-left.txt, so the setup window of a reinstall over the kept data starts its switch from it
        rather than on (the beta's live acceptance, finding 6: the choice lived only in the Run value the uninstall
        removes). Read from what the engine's uninstall said: its `removed:` line names the login autostart value only
        where the value was this installation's (v0.6.26's plugin_setup.py and the Rust core say it alike); an uninstall
        that said no `removed:` line leaves no record, for nothing is known. Only into a config folder inside the
        installation that is no link; one that cannot be written leaves no record, and the switch starts on as before.
    #>
    param([string[]]$Said, [string]$Config)
    $lines = @($Said | ForEach-Object { ([string]$_).Trim() })
    $removed = @($lines | Where-Object { $_.StartsWith('removed: ') })
    if ($removed.Count -eq 0) { return }
    $folder = Get-Item -LiteralPath $Config -Force -ErrorAction SilentlyContinue
    if (-not $folder -or -not $folder.PSIsContainer -or ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return }
    if ($OwnedHome -and -not (Test-PathInside $folder.FullName $OwnedHome)) { return }
    # Nothing is known where the Run key could not be read, or where the value there starts another installation - this
    # one's own choice went with it. An `off` that nobody chose would keep a later installation from starting.
    if (@($lines | Where-Object { $_ -clike "warning: Cannot read the current user's Run key*" -or
                                  $_ -clike 'kept the login autostart value*' }).Count -gt 0) { return }
    $on = @($removed | Where-Object { $_ -like '*login autostart value*' }).Count -gt 0
    # A retry cannot remove the Run value a second time. Successful setup
    # clears this note, so an existing choice belongs to this removal - the
    # core's own `on` too, written before it takes the value away.
    if (Test-Path -LiteralPath (Join-Path $folder.FullName $SignInLeftName)) { return }
    $word = if ($on) { 'on' } else { 'off' }
    try { [IO.File]::WriteAllText((Join-Path $folder.FullName $SignInLeftName), ($word + "`r`n")) } catch { }
}

function Get-SignInLeft {
    # What Save-SignInLeft wrote: 'on', 'off', or $null where there is no such record that can be read, as
    # gui/InstallerFlow.cs SignInLeftAt reads it.
    $path = Join-Path (Join-Path $OwnedHome 'config') $SignInLeftName
    $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if (-not $item -or $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -gt 64) { return $null }
    try { $word = ([IO.File]::ReadAllText($item.FullName)).Trim() } catch { return $null }
    if ($word -ceq 'on' -or $word -ceq 'off') { return $word }
    return $null
}

function Remove-SignInLeft {
    <#
        The sign-in record an earlier uninstall left (Save-SignInLeft), once an installation has been set up again: the
        window that started this run has read it, and the next uninstall writes its own.
    #>
    $path = Join-Path (Join-Path $OwnedHome 'config') $SignInLeftName
    if (Test-Path -LiteralPath $path -PathType Leaf) { $null = Remove-OwnedItem $path }
}

function Complete-Migration {
    <#
        A migration whose new setup ran (PLAN 6.5): the Python version's trees, which this run set aside, go now, through
        the same set-aside path as every update's - a file a running program still holds stays under its `.old-` name
        and the next run sweeps it - and so do the copies kept for Undo-Migration (the advanced settings' too) and the
        journal.
    #>
    param($Moved)
    $script:PendingMigration = $null
    if (Test-Path -LiteralPath $Journal) { $null = Remove-OwnedItem $Journal }
    $left = 0
    foreach ($old in $Moved) { if (-not (Remove-OwnedItem $old.from)) { $left++ } }
    foreach ($kept in @($script:MigrationKept)) { $null = Remove-OwnedItem $kept.Copy }
    $script:MigrationKept = @()
    $script:MigrationAdded = @()
    if ($null -ne $script:AdvancedCopy -and $script:AdvancedCopy.Copy) { $null = Remove-OwnedItem $script:AdvancedCopy.Copy }
    $script:AdvancedCopy = $null
    if ($left -gt 0) { Step 'Part of the Python version is still open in a running program, usually the window that started this update; it is removed after that program has closed, at the latest when the watcher next starts' }
    else { Ok 'The Python runtime of the version this replaced was removed' }
}

Write-Host ''
Write-Host 'Codex Auto Resume'
Write-Host ''

if ($env:OS -ne 'Windows_NT') { Fail 'This tool targets Windows only.'; exit 1 }

# ----------------------------------------------------------------------- uninstall
if ($Uninstall) {
    # Nothing is deleted until this installation can prove the root belongs to it.
    #
    # $InstallHome comes from an environment variable, so it can point anywhere, and
    # this branch used to delete `app`, `runtime`, every `*.old-*`, and - with -Purge -
    # `config` and `logs` beneath it, with no check at all. A directory that happened to
    # contain folders with those names was indistinguishable from an installation.
    #
    # The question is answered by the engine rather than re-implemented here: `verify-home`
    # applies the same provenance rule the Python uninstall has always applied, and prints
    # the canonical root. Every deletion below is confined to that canonical path, not to
    # the string this script started from - so a junction cannot widen the target after
    # the check has passed.
    # Ask the *payload's* copy of the core, not the installed one.
    #
    # `verify-home` arrived in v0.5.4, and this uninstaller has to work against an
    # installation made by an earlier version - where asking the installed copy gets an
    # argparse error, a non-zero exit, and a refusal to uninstall a perfectly legitimate
    # installation. The payload travels with this script and is always its own version,
    # so it can always answer. Measured, by running exactly that against a v0.5.3 tree.
    # The kept uninstaller has no payload beside it, and asks the installation's own core.
    $verifier = $PayloadCore
    if (-not (Test-Path -LiteralPath $verifier -PathType Leaf)) { $verifier = $Core }
    # Unless an uninstall here already did what the core does, and a restart ended it among the program files, the core
    # with them (REV-INST-9): its note and the proof beside it are enough to take the rest away.
    $finishing = -not (Test-Path -LiteralPath $verifier -PathType Leaf) -and
                 (Test-OrdinaryFile (Join-Path $InstallHome $RemovalNote)) -and
                 (Test-OrdinaryFile (Join-Path $InstallHome $OwnerMarker))
    # Refused only when neither core is there: an uninstall run from the archive (Uninstall.cmd) over an installation
    # whose program an earlier run already removed still has the payload's to ask (v0.6.18 audit, R3).
    if (-not $finishing -and -not (Test-Path -LiteralPath $verifier -PathType Leaf)) {
        Warn 'No installed runtime found here, so nothing can be verified or removed.'
        Write-Host ('       Looked in ' + $InstallHome)
        exit 1
    }
    # 'Continue' for this call: under 'Stop', Windows PowerShell 5.1 makes a native stderr line a terminating error even
    # with 2>$null, and a traceback then replaced the refusal below with a raw error (v0.6.18 installer audit, M1).
    # A failure until it answers, and an answer is its own two lines: one that was taken away or stopped is said as that,
    # never as a directory that is not ours (issue #80).
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = 1
    $verify = $null
    $why = $null
    try {
        if ($finishing) { $verify = @('owned', $InstallHome); $global:LASTEXITCODE = 0 }
        else { $verify = & $verifier 'verify-home' 2>$null }
    } catch {
        $why = Get-StartRefusal -Caught $_ -Program $verifier
        if (-not $why) { throw }
    }
    $ErrorActionPreference = 'Stop'
    if (-not $why -and $LASTEXITCODE -ne 0 -and @($verify).Count -lt 2) { $why = Get-NoAnswer -Program $verifier -Code $LASTEXITCODE }
    if ($why) {
        Write-StartRefusal -Why $why -Then 'Nothing was removed: the installed version is as it was and goes on.'
        exit 1
    }
    if ($LASTEXITCODE -ne 0) {
        Fail 'This directory is not a Codex Auto Resume installation, so nothing was removed.'
        Write-Host ('       ' + $InstallHome)
        Write-Host '       Refusing to delete anything here: no installation of ours has ever'
        Write-Host '       claimed this directory. If you meant a different location, set'
        Write-Host '       CODEX_AUTO_RESUME_PLUGIN_HOME to it and run this again.'
        exit 1
    }
    $OwnedHome = Resolve-Canonical (@($verify)[-1])
    if (-not $OwnedHome -or -not (Test-PathInside $AppDir $OwnedHome)) {
        Write-RootNotResolved -Done 'removed'
        exit 1
    }
    # Before the first removal: the Dashboard asked to close, and nothing else of this installation's left holding
    # its files (Get-UninstallBlocker). An uninstall that stops here has changed nothing, and says what holds them.
    $blockers = Get-UninstallBlocker
    if ($blockers.Count -gt 0) {
        Fail 'Codex Auto Resume is still in use here, so nothing was removed:'
        foreach ($line in $blockers) { Write-Host ('       ' + $line) }
        Write-Host '       Close it, and run this uninstaller again.'
        exit 1
    }
    # The core removes config\'s marker and runtime.json with a purge, and an installation from before the root had a
    # marker is known by those alone: stopped by a held file after that, no uninstaller would have known it again
    # (REV-INST-8). So the root says it first.
    if (-not (Write-RemovalFile $OwnerMarker 'Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.')) {
        Warn 'The installation folder could not be marked as this program''s; if this uninstall stops half way, delete the folder yourself.'
    }
    # The installed engine: the core of a Rust installation, the plugin_setup.py of a Python one this archive removes.
    if ($finishing) {
        Step 'Finishing an uninstall that was interrupted'
    } elseif (Test-Path -LiteralPath $verifier -PathType Leaf) {
        Step 'Removing the watcher, autostart, notification identity and Start Menu entry'
        # Without -Purge this keeps settings and pending recoveries, which is what the
        # message at the end of this branch promises. It used to call plain `uninstall`,
        # which deletes them - so a reinstall silently lost everything that was waiting.
        $setupArgs = @('uninstall')
        if ($Purge) { $setupArgs += '--purge' }
        # The exit code matters. That step fails closed when the watcher is still
        # running or its state cannot be verified, and throwing the code away meant
        # deleting the engine and the interpreter out from under a live watcher and
        # then printing "Removed." over the top of its refusal.
        # The engine is asked to leave the entry in Add or remove programs for the end of this branch.
        $env:CODEX_AUTO_RESUME_KEEP_ENTRY = '1'
        try {
            # A cut-off move can leave both installed trees under aside names.
            # Run the archive's verifier in that case, never an aside.
            if (-not (Test-Path -LiteralPath $Core -PathType Leaf) -and
                -not ((Test-Path -LiteralPath $Python -PathType Leaf) -and
                      (Test-Path -LiteralPath (Join-Path $AppDir 'src\codex_auto_resume\__init__.py') -PathType Leaf))) {
                $code = Invoke-Setup $setupArgs -Program $verifier
            } else { $code = Invoke-InstalledEngine $setupArgs }
        } finally { $env:CODEX_AUTO_RESUME_KEEP_ENTRY = $null }
        if ($code -ne 0 -and $script:StartRefused) {
            Write-Host '       So the watcher could not be asked to stop, and nothing was removed: the installed version is as it was.'
            exit 1
        }
        if ($code -ne 0) {
            Fail 'The watcher could not be stopped, so nothing was removed.'
            Write-Host '       Close the ChatGPT/Codex app, wait a moment, and run this again.'
            exit 1
        }
        # The data stays: so does the sign-in choice, for the reinstall's window (decision 7, Save-SignInLeft).
        if (-not $Purge) { Save-SignInLeft -Said @($script:SetupLines) -Config (Join-Path $OwnedHome 'config') }
    } else {
        Fail 'The uninstaller could not start. Run the uninstaller from the archive.'
        exit 1
    }
    # An older core may leave no record. Publish before contacting Codex: even
    # a failed plugin removal has already taken away the startup registration.
    $removal = if ($Purge) { 'purge' } else { 'An uninstall of Codex Auto Resume is under way here.' }
    if (-not (Write-RemovalFile $RemovalNote $removal)) {
        Fail 'The uninstall could not be recorded. Run this uninstaller again.'
        exit 1
    }
    $unfinished = Join-Path $OwnedHome '.codex-auto-resume-installing'
    if (Test-OrdinaryFile $unfinished) { [IO.File]::Delete($unfinished) }
    $codex = Get-CodexCli
    if ($codex) {
        # Remove the plugin and the marketplace only while they still point at this
        # installation. A user may repoint the same marketplace name at a fork of their
        # own; removing it by name would take their configuration with ours.
        # A step line of its own while Codex is asked (decision 6): the setup window's list shows the wait as a step
        # under way (InstallerFlow, codex_wait), never the step before it, done, as the bar stands still.
        Step 'Asking Codex which plugins it has (this can take a few minutes)'
        $pluginSource = Get-InstalledPluginSource $codex $PluginName $MarketplaceName
        # Get-InstalledPluginSource restores the default. Bound each follow-up as well.
        $script:CodexWaitSeconds = $CodexListSeconds
        if ($script:CodexTimedOut) {
            # What v0.6.26 would leave too, said rather than left unsaid: the plugin still registered, at a folder this
            # uninstall goes on to remove. The setup window's Finish page says it as well (InstallerFlow.PluginLeftLine).
            Warn ('Codex did not answer within ' + [int]($CodexListSeconds / 60) + ' minutes, so its plugin was left registered.')
            Write-Host '       Codex still lists the plugin at this installation''s folder, which is being removed.'
            Write-Host '       Once Codex answers again, remove it there, or run these two commands:'
            Write-Host ('       codex plugin remove ' + $PluginName + '@' + $MarketplaceName)
            Write-Host ('       codex plugin marketplace remove ' + $MarketplaceName)
        } elseif ($null -eq $pluginSource) {
            Warn 'Could not tell where the installed Codex plugin came from; leaving it alone.'
        } elseif ($pluginSource -eq '') {
            Step 'The Codex plugin is not installed; nothing to remove'
        } elseif (Test-PathInside $pluginSource $AppDir) {
            Step 'Removing the Codex plugin'
            # Not `$null =`. Codex refuses this while it holds the plugin cache open - the
            # same os error 5 the install path handles by name - and throwing the code away
            # printed "Removed." over the top of a plugin that is still registered and now
            # points at a directory being deleted.
            $gone = Invoke-Codex $codex @('plugin', 'remove', ($PluginName + '@' + $MarketplaceName))
            if ($gone.Code -ne 0) {
                Fail ("Codex could not remove the plugin '" + $PluginName + "'.")
                Write-Host '       Close the ChatGPT/Codex app and run this again.'
            }
        } else {
            Warn ("The installed plugin '" + $PluginName + "' now comes from a different source;")
            Write-Host ('       leaving it installed. Source: ' + $pluginSource)
        }

        # Codex that did not answer the list is not asked again: the commands above remove the marketplace too.
        $marketplaceRoot = $null
        if (-not $script:CodexTimedOut) { $marketplaceRoot = Get-MarketplaceRoot $codex $MarketplaceName }
        if ($script:CodexTimedOut) { }
        elseif ($null -eq $marketplaceRoot) {
            Fail ("Codex could not tell whether marketplace '" + $MarketplaceName + "' is configured.")
            Write-Host '       Close the ChatGPT/Codex app and run this again.'
        } elseif ($marketplaceRoot -eq '') {
            Step ("Marketplace '" + $MarketplaceName + "' is not configured; nothing to remove")
        } elseif (Test-PathInside $marketplaceRoot $AppDir) {
            Step 'Removing the marketplace this installation registered'
            $gone = Invoke-Codex $codex @('plugin', 'marketplace', 'remove', $MarketplaceName)
            if ($gone.Code -ne 0) {
                Fail ("Codex could not remove the marketplace '" + $MarketplaceName + "'.")
                Write-Host '       Close the ChatGPT/Codex app and run this again.'
            }
        } else {
            Warn ("Marketplace '" + $MarketplaceName + "' now points to a different source.")
            Write-Host '       Leaving it configured because this installation no longer owns it.'
            Write-Host ('       Source: ' + $marketplaceRoot)
        }
    }
    # Registration failures must leave a runnable uninstaller behind. Deleting the
    # runtime here used to make the requested retry fail at the initial runtime check,
    # while Codex still held a registration pointing at the deleted application.
    if ($script:Failed) {
        Write-Host 'The installed runtime was kept so this uninstall can be retried.'
        exit 1
    }
    Step 'Removing program files'
    if ($Purge) {
        # Only on an explicit request: this is the user's recovery history.
        # Asked whether it worked: a held log file used to stay while this said it was removed (v0.6.18 audit, M3).
        $kept = @()
        $linkedKept = $false
        # v0.6.22: and the advanced edition's saved Codex sign-ins (accounts\), never through a link or a junction there.
        foreach ($dir in @((Join-Path $OwnedHome 'config'), (Join-Path $OwnedHome 'logs'), (Join-Path $OwnedHome 'accounts'))) {
            $item = Get-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue
            if (-not $item) { continue }
            # A folder that is a link or a junction is never followed, and is not removed: said as kept, not skipped in
            # silence under "Removed, including settings" (v0.6.23 audit, N3 - b13c22d99 had made the skip silent).
            if ($item.LinkType) { $kept += $dir; $linkedKept = $true; continue }
            # Keep each directory's proof until its contents are gone. In particular,
            # the core may have left a locked state.sqlite and its marker for this retry.
            $held = $false
            foreach ($child in @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction Stop)) {
                if ($child.Name -ne $OwnerMarker -and -not (Remove-OwnedItem $child.FullName)) { $held = $true }
            }
            if ($held -or -not (Remove-OwnedItem $dir)) { $kept += $dir }
        }
        if ($kept.Count -gt 0) {
            Fail 'Some settings or recovery history could not be removed:'
            foreach ($dir in $kept) { Write-Host ('       ' + $dir) }
            if ($linkedKept) { Write-Host '       A folder that is a link is not followed or removed; what it points to is yours to delete.' }
            Write-Host '       Close what is using them and run this uninstaller again.'
            exit 1
        }
    }
    # Codex keeps this plugin's MCP server running, and that holds the bundled
    # interpreter's DLLs open; a loaded image cannot be deleted. The install path has
    # been hardened against exactly this since v0.5.1 and the uninstall path had not, so
    # removal half-failed in silence and still reported success. Stopping only our own
    # launchers is enough - nothing else has a reason to run them.
    $ours = Get-OwnedMcpProcess -Roots @($OwnedHome, $PluginCacheRoot)
    if ($ours.Count -gt 0) {
        Step 'Releasing the files this installation is holding open'
        foreach ($process in $ours) { Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue }
        Start-Sleep -Milliseconds 800
    }
    $stuck = @()
    foreach ($stale in (Get-ChildItem -LiteralPath $OwnedHome -Filter '*.old-*' -ErrorAction SilentlyContinue)) {
        if ($stale.Name -notmatch '^(app|runtime|CodexAutoResumeSettings\.exe|codex-auto-resume\.ico)\.old-[0-9]{14}(-new)?\z') { continue }
        # Its True or False is not a line for the log or the setup window.
        if (-not (Remove-OwnedItem $stale.FullName)) { $stuck += $stale.FullName }
    }
    # What is in the two program folders goes entry by entry, each proved inside the installation again
    # (Remove-OwnedItem), so the setup window's bar follows the removal (Progress); then each folder itself, as before.
    #
    # The retry this branch asks for below needs what it ran on: app\bin, the core that answers verify-home (the kept
    # uninstaller has no payload to fall back on) - and, for a Python installation, runtime\python.exe, app\scripts and
    # app\src. Leave the engine last: on Rust the compatibility runtime can go
    # before app, on Python it must stay until the application is gone.
    $retryNeeds = @('bin', 'scripts', 'src')
    # v0.6.23: first the Python a person chose in the advanced edition; neither the retry nor anything else needs it.
    $trees = if (Test-Path -LiteralPath $Core -PathType Leaf) { $RunDir, $AppDir } else { $AppDir, $RunDir }
    $programDirs = @((@($ChosenRuntimes) + $trees) | Where-Object { Test-Path -LiteralPath $_ })
    $programEntries = @{}
    $removeTotal = $programDirs.Count
    foreach ($dir in $programDirs) {
        $inside = @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction SilentlyContinue)
        if ($dir -eq $AppDir) {
            $inside = @($inside | Where-Object { $retryNeeds -notcontains $_.Name }) +
                      @($inside | Where-Object { $retryNeeds -contains $_.Name -and $_.Name -ne 'bin' }) +
                      @($inside | Where-Object { $_.Name -eq 'bin' })
        }
        $programEntries[$dir] = $inside
        $removeTotal += $inside.Count
    }
    # Settings > Apps needs the window, its kept script and the verifier in
    # app\bin. Ask for delete sharing before deleting any part of that chain.
    $retryFiles = @('CodexAutoResumeSettings.exe', 'codex-auto-resume.ico', 'uninstall\install.ps1',
                    'CodexAutoResumeSettings.exe.migrating', 'codex-auto-resume.ico.migrating') |
        ForEach-Object { Join-Path $OwnedHome $_ }
    foreach ($dir in @($RunDir, (Join-Path $AppDir 'bin'))) {
        if (Test-Path -LiteralPath $dir -PathType Container) {
            $retryFiles += @(Get-ChildItem -LiteralPath $dir -File -Force | ForEach-Object { $_.FullName })
        }
    }
    foreach ($path in $retryFiles) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
        if (-not (Test-PathInside $path $OwnedHome)) { $stuck += $path; continue }
        try {
            $handle = [IO.FileStream]::new($path, [IO.FileMode]::Open,
                [Security.AccessControl.FileSystemRights]'Read,Delete', [IO.FileShare]'ReadWrite,Delete',
                4096, [IO.FileOptions]::None)
            $handle.Dispose()
        } catch { $stuck += $path }
    }
    $removedCount = 0
    foreach ($dir in $programDirs) {
        if ($stuck.Count -gt 0) { break }
        foreach ($programEntry in $programEntries[$dir]) {
            if ($stuck.Count -gt 0 -and $retryNeeds -contains $programEntry.Name) { continue }
            # -ErrorAction SilentlyContinue swallows a sharing violation, so Remove-OwnedItem asks afterwards. A
            # half-deleted installation reported as "Removed." is worse than an honest failure.
            if (-not (Remove-OwnedItem $programEntry.FullName)) { $stuck += $programEntry.FullName }
            $removedCount++
            Progress 'remove_files' $removedCount $removeTotal
        }
        if ($stuck.Count -eq 0) {
            $dirGone = Remove-OwnedItem $dir
            $removedCount++
            Progress 'remove_files' $removedCount $removeTotal
            if (-not $dirGone) { $stuck += $dir }
        }
        # Nothing of runtime\ goes while anything of app\ is left.
        if ($stuck.Count -ne 0) { break }
    }
    if ($stuck.Count -gt 0) {
        Write-Host ''
        Fail 'Some program files are still in use and could not be removed:'
        foreach ($dir in $stuck) { Write-Host ('       ' + $dir) }
        Write-Host '       Close the ChatGPT/Codex app and run this again. The watcher is'
        Write-Host '       already stopped and unregistered, so nothing is running now.'
        if ((Test-Path -LiteralPath $Core) -or (Test-Path -LiteralPath $Python)) {
            Write-Host 'The installed runtime was kept so this uninstall can be retried.'
        }
        exit 1
    }
    # The last thing to go is the proof that any of this was ours.
    #
    # A purge has already taken the other two: the Python step deletes `config/`'s marker
    # and always unlinks `runtime.json`, so the root marker is the only route left through
    # `owns_home()`. Deleting it before the check below - which can still stop the run and
    # ask the user to close Codex and try again - made that retry impossible: the second
    # run finds no proof and refuses to remove the half-deleted installation, permanently.
    # So the check comes first, and the proof only goes when there is nothing left to do.
    # The copy journal is ours too, and an installation being removed has nothing left to
    # put back, so it goes with the rest rather than outliving the thing it described.
    # Every removal that can fail has succeeded: only now does the program leave the list of installed programs.
    Remove-OwnUninstallEntry $OwnedHome
    if ($script:Failed) {
        Write-Host '       Close the ChatGPT/Codex app and run this again.'
        exit 1
    }
    # This script may be the copy being removed: PowerShell has read all of it, and nothing holds the file.
    $kept = Join-Path $OwnedHome 'uninstall'
    $keptItem = Get-Item -LiteralPath $kept -Force -ErrorAction SilentlyContinue
    if ($keptItem -and $keptItem.PSIsContainer -and -not $keptItem.LinkType) { $null = Remove-OwnedItem $kept }
    foreach ($file in @('CodexAutoResumeSettings.exe', 'codex-auto-resume.ico', 'watcher-launcher.py',
                        'CodexAutoResumeSettings.exe.migrating', 'codex-auto-resume.ico.migrating',
                        '.codex-auto-resume-install-journal.json.writing',
                        'runtime.json', '.codex-auto-resume-installing', '.codex-auto-resume-installing.writing',
                        $PickRecord, ($PickRecord + '.writing'), $PickUninstaller,
                        '.codex-auto-resume-install-journal.json', $RemovalNote, $OwnerMarker)) {
        $path = Join-Path $OwnedHome $file
        if ((Test-Path -LiteralPath $path -PathType Leaf) -and -not (Remove-OwnedItem $path)) {
            Fail ('Could not remove ' + $path + '. Close what is using it and run the archive uninstaller again.')
            exit 1
        }
    }
    if ($Purge) {
        # The folder itself goes when nothing is left in it - not recursively, so a file that is somebody's, or a folder
        # still held, keeps it (v0.6.23 audit, N12: an empty .codex-auto-resume was left after every purge).
        $homeItem = Get-Item -LiteralPath $OwnedHome -Force -ErrorAction SilentlyContinue
        if ($homeItem -and $homeItem.PSIsContainer -and -not $homeItem.LinkType -and
            @(Get-ChildItem -LiteralPath $OwnedHome -Force -ErrorAction SilentlyContinue).Count -eq 0) {
            try { [IO.Directory]::Delete($homeItem.FullName) } catch { }
        }
        # And the watchers' lock files in %LOCALAPPDATA% (2026-11-12 standards audit, S5 - F3): one another installation
        # holds stays, and never fails the uninstall.
        Remove-HomeLocks -Local $env:LOCALAPPDATA
        Write-Host ''
        Write-Host 'Removed, including settings and recovery history.'
    } else {
        Write-Host ''
        Write-Host 'Removed. Settings and pending recoveries were kept.'
        Write-Host ('They are in ' + $InstallHome + ' - re-installing picks them up again.')
        # The advanced edition's saved Codex sign-ins stay too, and the closing text used to list only the settings and the
        # recoveries (v0.6.23 audit, N12).
        if (Test-Path -LiteralPath (Join-Path $OwnedHome 'accounts')) {
            Write-Host 'The Codex accounts you saved for switching were kept too, sealed for this Windows user.'
            Write-Host 'Uninstall again with the settings deleted (-Purge) to remove them.'
        }
    }
    Write-Host 'Your Codex conversations were not touched.'
    # `Fail` records rather than exits, so a step that could not finish - a plugin Codex
    # would not let go of, a file it could not delete - has to be answered for here. The
    # install path has read $script:Failed at the end since v0.1; this branch exited 0
    # regardless, which is how a refused removal came to be reported as a removal.
    if ($script:Failed) {
        Write-Host ''
        Write-Host 'Finished with problems. See the messages above.'
        exit 1
    }
    exit 0
}

# -------------------------------------------------------------------------- install
if (-not (Test-Path -LiteralPath $Payload)) { Fail 'This installer is missing its payload folder.'; exit 1 }

# Said before anything is done: which edition this archive installs. Every route in - Install.cmd,
# the bootstrap, an update - passes here, so every install says it.
$edition = Get-Edition -Src (Join-Path $Payload 'app\src')
Write-Host ('edition: ' + $edition)

# The bootstrap's last look was before the handover. Under the install lock and before
# claim-home or any move, check that the installation it was asked to replace is still here.
$gate = Join-Path (Split-Path -Parent $Payload) '.codex-auto-resume-expected.json'
if (Test-Path -LiteralPath $gate) {
    $expected = [IO.File]::ReadAllText($gate) | ConvertFrom-Json
    $nowEdition = ''
    if (Test-Path -LiteralPath $AppDir) { $nowEdition = Get-Edition -Src (Join-Path $AppDir 'src') }
    if ($expected.edition -cne $nowEdition -or $expected.version -cne [string](Get-AppVersion -Root $AppDir)) {
        Fail 'The installation changed while this version was being prepared.'
        Write-Host 'Nothing was installed or changed.'
        exit 1
    }
}

$script:SetupClaim = Get-SetupClaim -ClaimedHome $script:SetupClaimedHome -ClaimedCore $script:SetupClaimedCore `
                                    -ClaimedToken $script:SetupClaimedToken -OwnHome $InstallHome -OwnCore $PayloadCore
$codex = Get-CodexCli
if ($null -eq $codex) {
    Fail 'The ChatGPT/Codex desktop app was not found.'
    Write-Host '       Install it and run it once, then run this installer again.'
    exit 1
}
Ok 'Found Codex'

# An engine still to be asked about ($script:EngineUnproven) is not started: the setup program, which did ask, has seen
# that it takes plugins.
if (-not $script:EngineUnproven -and (Invoke-Codex $codex @('plugin', '--help')).Code -ne 0) {
    Fail 'This Codex build has no plugin support. Update Codex and try again.'; exit 1
}

# Nothing under this root is destroyed unless the installation can claim it.
#
# `$InstallHome` comes from an environment variable, and three deletions below act on
# whatever is beneath it: the `*.old-*` sweep, the move-aside of `app` and `runtime`, and
# the removal of the copies moved aside. The uninstall branch above already refuses a
# directory no installation of ours has claimed - and an install into that same directory
# used to delete inside it and finish with "Installed and running."
#
# `claim-home` answers the install-side half of the question, in the same engine and by
# the same rule: ours already, or empty of anything of ours - in which case it is claimed
# now, before a byte is written. That ordering is the whole point. A marker written after
# the deletions would authorise them backwards, which is not authorisation.
# The archive's own core asks it, as the uninstall branch asks verify-home - started by the setup program before this
# script where there is one ($script:SetupClaim: the marker is there, and this is the root), and here everywhere else.
# Either way the new core has started and answered on this PC before the first file moves (issue #80).
$nothingChanged = 'Nothing was installed or changed.'
if (Test-Path -LiteralPath $AppDir) { $nothingChanged = 'Nothing was changed: the version installed here is as it was and goes on.' }
if (-not (Test-Path -LiteralPath $PayloadCore -PathType Leaf)) {
    Fail 'Payload is incomplete: app\bin\codex-auto-resume.exe'
    Write-StartRefusal -Why ('A security program on this PC may have stopped or removed codex-auto-resume.exe: this installer came with it, ' +
                             'and it is not there.') -Then $nothingChanged
    exit 1
}
$missing = Get-MissingWatcherFile -App (Join-Path $Payload 'app')
if ($missing) {
    Fail ('Incomplete watcher payload at app\' + $missing)
    Write-MissingWatcherFile -Missing $missing -From 'this installer came with it' -Then $nothingChanged
    exit 1
}
# 'Continue' for this call, as for verify-home above: the exit code decides, never a stderr line (M1).
# A failure until it answers, and an answer is its own two lines (issue #80, Avast: the program was taken away between the
# look above and this start, $LASTEXITCODE kept the 0 of the call before, and the run named a root it had never asked about).
$ErrorActionPreference = 'Continue'
$global:LASTEXITCODE = 1
$claim = $null
$why = $null
if ($script:SetupClaim) {
    $claim = @('owned', $script:SetupClaim)
    $global:LASTEXITCODE = 0
} else {
    try { $claim = & $PayloadCore 'claim-home' 2>$null }
    catch {
        $why = Get-StartRefusal -Caught $_ -Program $PayloadCore
        if (-not $why) { throw }
    }
}
$ErrorActionPreference = 'Stop'
if (-not $why -and $LASTEXITCODE -ne 0 -and @($claim).Count -lt 2) { $why = Get-NoAnswer -Program $PayloadCore -Code $LASTEXITCODE }
if ($why) {
    Write-StartRefusal -Why $why -Then $nothingChanged
    exit 1
}
if ($LASTEXITCODE -ne 0) {
    Write-NotOurs -Names @($claim | Select-Object -Skip 2)
    exit 1
}
$OwnedHome = Resolve-Canonical (@($claim)[1])
if (-not $OwnedHome -or -not (Test-PathInside $AppDir $OwnedHome)) {
    Write-RootNotResolved -Done 'installed'
    exit 1
}
# The marker says whose the root is, not what is in it: it may be a moment old (the setup program claims before this script
# starts), or from an installation that stopped before it copied anything, in a folder that is used for something else.
# Where no installation of ours has been, a folder this script would move or delete is somebody's (REV-INST-1).
$firstHere = -not (Test-InstalledHere $OwnedHome)
if ($firstHere) {
    $theirs = @(Get-NotOurs $OwnedHome)
    if ($theirs.Count -gt 0) {
        Write-NotOurs -Names $theirs
        exit 1
    }
}
# A root outside the profile is made private to the person before a file of the program goes into it (R2).
if ((Protect-RelocatedHome -Root $OwnedHome -Profile $env:USERPROFILE) -eq 'protected') {
    Ok 'The installation folder, outside your profile, is private to you'
}

# Finish the previous run's move before deciding anything else.
#
# This comes first because everything below it assumes the installation is where it was
# left: `$upgrade` is decided by whether `app\` is there, and the sweep deletes every
# `*.old-*` directory it finds. A run that lost power between moving the old tree aside
# and copying the new one over leaves the only complete copy under exactly that name, so
# the two steps in that order used to answer "not installed" and then delete the proof.
$claimedAside = Restore-InterruptedCopy -Path $Journal -Root $OwnedHome

function Open-ClosedDashboard {
    <#
        Opens again each Dashboard window this update asked to close (the close step below), where it was: the
        arguments it wrote are its own reopen's (WindowReopen.ReopenArguments), taken only in that form, and it
        checks each again. On every way out once the windows were asked - an update that finished, and one that
        stopped or was put back (the `finally` at the end) - so an update that fails never leaves the person's
        Dashboard closed. Each window writes a record of its own, reopen-after-update-<its process id>.txt, so two
        windows open again as two. Only a record written after this run asked is opened, and every record is removed
        once read: none is left behind for a later update to open. Nothing is opened that was not open before. Once.
    #>
    param([switch]$Updated)
    if ($null -eq $script:DashboardsAskedAt -or $script:DashboardsReopened) { return }
    $script:DashboardsReopened = $true
    $dashboard = Join-Path $InstallHome 'CodexAutoResumeSettings.exe'
    # Only the words the window's own ParseArguments takes (gui/WindowReopen.cs): its pages, sections, themes and
    # designs by name, the bounds and the frame as numbers, a generation from 1 to 9 and a place for the keyboard it
    # gives - nothing else, such as the window's --uninstall. The numbers' ranges are the window's to check again.
    # The advanced edition's window writes its own pages too - Advanced features and Chat (advanced/gui/AdvancedPage.cs,
    # ReopenArgumentsWritten) - and a window that could not leave another app's view adds --outside (gui/HostApp.cs,
    # Outside), which every window takes: a record with either was refused here and the window, closed for a repair or
    # an update, never opened again (v0.6.19 live acceptance A8). A standard window ignores the advanced pages' names.
    $pages = 'overview|pending|history|statistics|diagnostics|settings|advanced|chat'
    $sections = 'general|recovery|continuation|appearance|advanced'
    $word = '--settings|--maximized|--outside|--page=(' + $pages + ')|--section=(' + $sections + ')' +
            '|--theme=(system|light|dark)|--design=(soft|classic|plain)' +
            '|--bounds=(-[0-9]{1,5}|[0-9]{1,6}),(-[0-9]{1,5}|[0-9]{1,6}),[0-9]{1,6},[0-9]{1,6}' +
            '|--frame=[0-9]{1,2},[0-9]{1,2},[0-9]{1,2},[0-9]{1,2}|--reopened=[1-9]' +
            '|--focus=(save|restore|close|start|page\.(' + $pages + ')|section\.(' + $sections + ')|setting\.[a-z0-9_]{1,64})'
    $rule = '^(' + $word + ')( (' + $word + '))*$'
    $records = @(Get-ChildItem -LiteralPath (Join-Path $InstallHome 'config') -File -Filter 'reopen-after-update*.txt' `
                               -ErrorAction SilentlyContinue)
    foreach ($record in $records) {
        $fresh = $record.LastWriteTimeUtc -ge $script:DashboardsAskedAt
        $line = ([string](Get-Content -LiteralPath $record.FullName -Raw -ErrorAction SilentlyContinue)).Trim()
        $null = Remove-OwnedItem $record.FullName
        if ($record.Name -cnotmatch '^reopen-after-update-[0-9]{1,10}\.txt$') { continue }
        if (-not $fresh -or -not (Test-Path -LiteralPath $dashboard -PathType Leaf)) { continue }
        if ($line -cnotmatch $rule) { continue }
        try {
            # Through the shell, never -NoNewWindow: that hands the window this script's own output and error handles,
            # so whoever reads them - the Dashboard that started an update, `$o = & Setup.exe -Silent` - waited for
            # this Dashboard to close before it saw the end. The Dashboard is a Windows program, built
            # /target:winexe, so the shell opens no console for it.
            # --after-update (gui/WindowReopen.cs): a Dashboard a person opened during the update takes this over.
            Start-Process -FilePath $dashboard -ArgumentList ($line + ' --after-update') -WorkingDirectory $InstallHome
            if ($Updated) { Ok 'The Dashboard was opened again on the new version' }
            else { Ok 'The Dashboard was opened again' }
        } catch {
            Warn 'The Dashboard could not be opened again; open it from the Start menu.'
        }
    }
    # A window of an earlier version, closed by the fallback (Close-OwnedDashboard), wrote no record: it opens on the
    # page its command line named, else the Overview - one for each window closed so.
    foreach ($page in @($script:DashboardsFallback)) {
        if (-not (Test-Path -LiteralPath $dashboard -PathType Leaf)) { break }
        try {
            if ($page -cmatch ('^(' + $pages + ')$')) {
                Start-Process -FilePath $dashboard -ArgumentList ('--page=' + $page) -WorkingDirectory $InstallHome
            } else {
                Start-Process -FilePath $dashboard -WorkingDirectory $InstallHome
            }
            if ($Updated) { Ok 'The Dashboard was opened again on the new version' }
            else { Ok 'The Dashboard was opened again' }
        } catch {
            Warn 'The Dashboard could not be opened again; open it from the Start menu.'
        }
    }
}

function Start-StoppedWatcher {
    <#
        Starts again the watcher this update stopped (the hand-over below), when the update stops before its own setup
        starts the new version's: a copy that was put back, a payload found incomplete, anything that throws. Without
        this the closing line said nothing was changed while recovery stayed off until the next sign-in (v0.6.18
        installer audit, R2). It is the installation's own `setup --keep-state` - whichever version's files are in
        place, the put-back ones after a rollback - which changes no decision a person made, as the bootstrap's repair
        runs it. Where that cannot run or does not confirm the watcher, it says recovery is off and how to start it.
        Once, and only while $script:WatcherStoppedForUpdate says a watcher was stopped and nothing has started one.
    #>
    if (-not $script:WatcherStoppedForUpdate) { return }
    $script:WatcherStoppedForUpdate = $false
    if ((Test-Path -LiteralPath $Core) -or
        ((Test-Path -LiteralPath $Python) -and (Test-Path -LiteralPath (Join-Path $AppDir 'scripts\plugin_setup.py')))) {
        Step 'Starting the watcher that was stopped for this update again'
        $restartArgs = @(Get-KeepStateSetup (Get-AppVersion -Root $AppDir))
        if ($SkipStartup) { $restartArgs += '--no-startup' }
        if ((Invoke-InstalledEngine $restartArgs) -eq 0) {
            Ok 'The watcher was started again'
            return
        }
    }
    $script:WatcherLeftStopped = $true
    Warn 'The watcher that was stopped for this update is not running, so nothing is being recovered now.'
    Write-Host '       Open Start Menu > Codex Auto Resume and use Start watcher, or sign out and back in.'
}

# From here on, the Dashboard windows an update asks to close (below) open again on every way out, through the
# `finally` at the end - an update that finishes, and one that stops, is refused or is put back alike. So does the
# watcher the update stopped, until the update's own setup takes over (Start-StoppedWatcher).
$script:WatcherStoppedForUpdate = $false
$script:DashboardsAskedAt = $null
$script:DashboardsReopened = $false
$script:DashboardsFallback = @()
# A migration's copies of the files at the root it replaces, for Undo-Migration (Save-MigratedFile).
$script:MigrationKept = @()
# And the files at the root it adds where the Python version had none, for Undo-Migration to take away again.
$script:MigrationAdded = @()
# Set once a migration's copy is done, until Undo-Migration or Complete-Migration has run (the `finally` reads it).
$script:PendingMigration = $null
# A migration's copy of the advanced settings (Save-AdvancedSettings), and whether its setup was told the edition changed to
# the advanced one, which turns every advanced feature off (Restore-AdvancedSettings reads both).
$script:AdvancedCopy = $null
$script:MigrationEditionFrom = $false
# An update that failed and put the whole installation back leaves a finished one, unless its watcher stayed stopped.
$script:PutBackWhole = $false
$script:WatcherLeftStopped = $false
try {
    $upgrade = Test-Path -LiteralPath $AppDir
    $pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
    $installTag = Join-Path $AppDir '.codex-auto-resume-installing'
    $pending = Get-PendingInstall $OwnedHome
    if ($pending) {
        $upgrade = $pending.From -cne 'first'
    } elseif (Test-OrdinaryFile (Join-Path $OwnedHome $RemovalNote)) {
        # A completed purge needs first setup even if Codex kept the program files.
        # Never enable a state a failed purge could not remove.
        $purging = [IO.File]::ReadAllText((Join-Path $OwnedHome $RemovalNote)).Trim() -ceq 'purge'
        $upgrade = $purging -and (Test-Path -LiteralPath (Join-Path $OwnedHome 'config\state.sqlite'))
    }
    # A first installation starts the program at sign-in - unless a person switched that off and was not asked again: with
    # the run this one finishes, or before the uninstall that kept the data here (Save-SignInLeft).
    if (-not $upgrade -and -not $SkipStartup -and -not $script:SignInAnswered) {
        if ($pending) { $SkipStartup = [bool]$pending.Skip }
        elseif ((Get-SignInLeft) -ceq 'off') {
            $SkipStartup = $true
            Step 'Run at Windows sign-in stays off, as it was before the uninstall that kept these settings; the Dashboard turns it on'
        }
    }

    # Which edition is installed, read while the old program files are still where they were.
    # The move-aside below takes the whole app tree away, which is why no advanced package can
    # outlive a move to the standard edition - and why this is the last moment to read it.
    #
    # Moving between editions is a reinstall, never an update, so it happens only when asked for.
    # Refused before the sweep, the handover and the move: a run that stops here has changed
    # nothing, and says what going ahead would keep and change. Install.cmd reads the code as its
    # cue to ask y/N and run this again with -AllowEditionChange; the bootstrap passes that only
    # after -Edition and -Force.
    $EDITION_CHANGE_REFUSED = 14
    $previousEdition = $null
    if ($upgrade -and $pending) { $previousEdition = $pending.From }
    elseif ($upgrade) { $previousEdition = Get-Edition -Src (Join-Path $AppDir 'src') }
    $editionChange = $upgrade -and ($previousEdition -ne $edition)
    # A repair is this archive's version over the same version, in the same edition (the setup program's Repair, or
    # Install.cmd run again): the last word says it repaired, not that it updated (v0.6.17, the live acceptance).
    # Read now, while the installed program files are still where they were.
    $repair = $false
    $installedVersion = ''
    if ($pending) { $installedVersion = $pending.Version }
    elseif ($upgrade) { $installedVersion = Get-AppVersion -Root $AppDir }
    if ($upgrade -and -not $editionChange) {
        if ($installedVersion -and ($installedVersion -ceq (Get-AppVersion -Root (Join-Path $Payload 'app')))) { $repair = $true }
    }
    # A Python version is installed here (v0.5.2 to v0.6.26): this run is the migration of PLAN 6.2-6.5. Its own engine
    # stops its watcher, and its runtime goes only once the new setup has run (Complete-Migration) - or the whole
    # version is put back where that setup does not complete (Undo-Migration). A Rust installation carries the core;
    # a Python one its package's source, which no Rust archive ships.
    $fromPython = $upgrade -and -not (Test-Path -LiteralPath $Core -PathType Leaf) -and
                  (Test-Path -LiteralPath (Join-Path $AppDir 'src\codex_auto_resume\__init__.py') -PathType Leaf)
    if ($editionChange) {
        Write-Host ''
        Write-Host (Get-EditionStatement -From $previousEdition -To $edition)
        if (-not $AllowEditionChange) {
            Fail ('This archive is the ' + $edition + ' edition, and the ' + $previousEdition + ' edition is installed here.')
            Write-Host '       An edition is changed only when that is asked for, so nothing was changed.'
            Write-Host '       Install.cmd asks before it changes it; run by hand, add -AllowEditionChange.'
            exit $EDITION_CHANGE_REFUSED
        }
        Ok ('Replacing the ' + $previousEdition + ' edition with the ' + $edition + ' edition, as asked')
    }

    $runningNow = (Get-OwnedWatcherProcess).Count -gt 0
    $watcherWasRunning = $runningNow -or ($pending -and $pending.Running)
    if ($upgrade -and -not $pending -and (Restore-PickedState -Root $OwnedHome -Installed $installedVersion -WasRunning)) {
        $watcherWasRunning = $true
    }
    # Setup consumes edition-left.txt before registering startup. Preserve its
    # answer across a later failure, including an advanced reinstall (K2).
    $advancedLeft = Test-Path -LiteralPath (Join-Path (Join-Path $InstallHome 'config') 'advanced')
    $leftFile = Join-Path (Join-Path $InstallHome 'config') 'edition-left.txt'
    $leftBy = $null
    $leftItem = Get-Item -LiteralPath $leftFile -Force -ErrorAction SilentlyContinue
    if ($leftItem -and -not $leftItem.PSIsContainer -and -not ($leftItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        try { $leftBy = ([IO.File]::ReadAllText($leftItem.FullName)).Trim() } catch { $leftBy = $null }
    }
    if ($pending -and $pending.Returning) { $leftBy = 'advanced' }
    $origin = $previousEdition
    if (-not $upgrade -and $edition -eq 'advanced' -and $advancedLeft -and $leftBy -ceq 'advanced') {
        $origin = 'first-advanced'
    }
    Save-PendingInstall -From $origin -Running $watcherWasRunning -Version $installedVersion
    # An uninstall that stopped half way is over: what is here is being installed again.
    $null = Remove-OwnedItem (Join-Path $OwnedHome $RemovalNote)

    if ($upgrade) { Step 'Updating program files' } else { Step 'Installing program files' }

    # Sweep up copies moved aside by an earlier upgrade. They are only removable once
    # whatever was using them has exited, which is normally by now - except the ones the
    # journal still accounts for, which are either the tree just put back or the one an
    # interrupted run was replacing and could not.
    foreach ($stale in (Get-ChildItem -LiteralPath $OwnedHome -Directory -Filter '*.old-*' -ErrorAction SilentlyContinue)) {
        if ($stale.Name -notmatch '^(app|runtime)\.old-[0-9]{14}(-new)?\z') { continue }
        $canonical = Resolve-Canonical $stale.FullName
        if ($canonical -and ($claimedAside -contains $canonical)) {
            Step ('Keeping ' + $stale.Name + ' until this installation is complete')
            continue
        }
        $null = Remove-OwnedItem $stale.FullName
    }
    # And the copies a migration cut short left of the files at the root (Save-MigratedFile; review 9, note 1): beside a
    # Python version they are its own files, which the run never got to put back, so they go back; beside a Rust one
    # they are leftovers, which nothing else sweeps.
    Resolve-MigratingCopies -PythonInstalled $fromPython

    # Hand over from a running watcher before its files are replaced.
    #
    # Renaming app\ and runtime\ under a live watcher succeeds - Windows allows it - and the
    # old process carries on running the old code from the renamed copy, while setup below
    # sees the watcher mutex held, reports it already running and starts nothing. For an
    # ordinary upgrade that only delays the new version until the next sign-in. For a
    # security fix it means the fix is installed and not in effect. So the running watcher
    # is asked to stop through its own stop event - the same request "stop" and uninstall
    # make - and waited for.
    #
    # It is asked, never killed. A watcher stopped mid-submission would leave that recovery
    # unable to prove whether it was sent, and the product then refuses to send it again.
    # If it does not finish within the wait, the upgrade still completes and says plainly
    # that the old version is still running and how to replace it.
    $previousWatcherStillRunning = $false
    # Whether a watcher of this installation ran before the update: the setup below starts the new version's again only
    # then, or where it runs at sign-in anyway - never one the person had stopped (--watcher-was-stopped, v0.6.16).
    if ($runningNow) {
        Step 'Stopping the running watcher so the new version takes over'
        # The version installed now stops its own: a Python one through its plugin_setup.py, a Rust one through its core.
        # The watcher's mutex is the hand-over (PLAN 6.2): the Rust watcher takes the same named objects the Python one
        # held, so the new one starts only once this one has let go.
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $null = Invoke-InstalledEngine @('stop')
        while ($clock.ElapsedMilliseconds -lt 60000 -and (Get-OwnedWatcherProcess).Count -gt 0) {
            $left = 60000 - $clock.ElapsedMilliseconds
            if ($left -gt 0) { Start-Sleep -Milliseconds ([Math]::Min(500L, $left)) }
        }
        if ((Get-OwnedWatcherProcess).Count -gt 0) {
            $previousWatcherStillRunning = $true
            Warn 'The previous watcher is still finishing and was left running.'
        } else {
            Ok 'The previous watcher stopped'
            # Started again on every way out before the setup below (the `finally` at the end, Start-StoppedWatcher).
            if ($upgrade) { $script:WatcherStoppedForUpdate = $true }
        }
    }

    # The Dashboard, as the watcher (v0.6.16, the maintainer: after an update everything runs on the new version). An
    # open window of this installation is asked to close itself (Close-OwnedDashboard): a window of this version
    # writes where it was (config\reopen-after-update-<its process id>.txt) and closes - unless it has unsaved
    # Settings changes, which it keeps, and says so, and stays open; a window of an earlier version, which does not
    # listen, is closed as a person closes it. A window that stayed runs the previous version until it is opened
    # again, and is said as what it is. Nothing is ended by force. Each window opens again where it was once setup
    # has run (below) - and on every other way out from here, through the `finally` at the end, so an update that
    # stops or is put back leaves it open as it was. A record an earlier update left, one that stopped before it
    # read it, is never opened: removed before asking.
    if ($upgrade) {
        foreach ($stale in @(Get-ChildItem -LiteralPath (Join-Path $InstallHome 'config') -File `
                                           -Filter 'reopen-after-update*.txt' -ErrorAction SilentlyContinue)) {
            $null = Remove-OwnedItem $stale.FullName
        }
    }
    $dashboardsOpen = $upgrade -and (Get-OwnedDashboardProcess).Count -gt 0
    if ($dashboardsOpen) {
        Step 'Closing the Dashboard so it opens again on the new version'
        $closed = Close-OwnedDashboard
        if ($closed.Fallback.Count -gt 0) {
            Ok 'A Dashboard of an earlier version, which cannot be asked, was closed as a window is closed'
        }
        if ($closed.Unsaved -gt 0) {
            Warn 'A Dashboard window with unsaved changes stayed open; it runs the previous version until it is opened again.'
        }
        if ($closed.Stuck -gt 0) {
            Warn 'A Dashboard window could not be closed; it runs the previous version until it is opened again.'
        }
        if ($closed.Unsaved -eq 0 -and $closed.Stuck -eq 0) { Ok 'The Dashboard closed' }
    }

    # Replace only the program directories. Settings, state and logs sit beside them and are
    # deliberately not in this list, so an upgrade cannot lose a pending recovery.
    #
    # Moved aside, never deleted in place. Codex keeps this plugin's MCP server running, and
    # that holds the bundled interpreter's DLLs open; a loaded DLL cannot be deleted, so
    # `Remove-Item` failed part-way through and left the installation half-replaced. Windows
    # does allow renaming the directory that contains an open file - the running process
    # keeps working - so the old copy is moved out of the way and swept up next time.
    $pairs = @(@{ src = 'app'; dst = $AppDir }, @{ src = 'runtime'; dst = $RunDir })
    # The files the payload carries at its root, by name - the settings window and its icon,
    # which is exactly what build/make_release.py puts there. Named rather than enumerated:
    # copying whatever happened to be at the payload root wrote every stray file into the
    # installation home, including names this product reads as proof that the home is ours
    # (`runtime.json`, `.owned-by-codex-auto-resume`) or as state. An installer authors
    # neither. Checked here, before anything is moved, so a payload missing one of them
    # fails while putting it back is still free.
    $rootFiles = @('CodexAutoResumeSettings.exe', 'codex-auto-resume.ico')
    foreach ($pair in $pairs) {
        if (-not (Test-Path -LiteralPath (Join-Path $Payload $pair.src))) { Fail ('Payload is incomplete: ' + $pair.src); exit 1 }
    }
    # What earlier versions' updaters need of the installation (D9): checked before anything is moved, as the rest.
    foreach ($name in @('app\bin\codex-auto-resume.exe', 'runtime\python.exe', 'runtime\pythonw.exe', 'app\scripts\plugin_setup.py')) {
        if (-not (Test-Path -LiteralPath (Join-Path $Payload $name) -PathType Leaf)) { Fail ('Payload is incomplete: ' + $name); exit 1 }
    }
    foreach ($name in $rootFiles) {
        if (-not (Test-Path -LiteralPath (Join-Path $Payload $name))) { Fail ('Payload is incomplete: ' + $name); exit 1 }
    }

    # Advanced settings an earlier advanced installation left here, entered again from the standard edition: every
    # advanced feature goes off BEFORE any file of the advanced edition is in place, asked of the archive's own core.
    # Setup is told the same below, but the start at sign-in names app\bin: a PC restarted between the copy and setup
    # would start the advanced watcher with what was armed then. Where it cannot be done, nothing is installed.
    $entersAdvanced = $edition -eq 'advanced' -and $advancedLeft -and
                      ($editionChange -or (-not $upgrade -and $leftBy -cne 'advanced'))
    if ($entersAdvanced) {
        if ($fromPython) { $script:MigrationEditionFrom = $true; Save-AdvancedSettings }
        if ((Invoke-Setup @('enter-edition', 'standard') -Program $PayloadCore) -ne 0) {
            if ($fromPython) { Restore-AdvancedSettings }
            $script:PutBackWhole = $upgrade -and -not $pending
            Fail 'The advanced features left on by an earlier installation could not be turned off, so nothing was installed.'
            Write-Host '       They would have run before you turned them on again. Close the Dashboard and run this again.'
            Write-Host ('       If this is said again, delete ' + (Join-Path (Join-Path $OwnedHome 'config') 'advanced') + ':')
            Write-Host '       it holds the advanced settings alone, not your other settings or pending recoveries.'
            exit 1
        }
    }

    Restore-PickedState -Root $OwnedHome -Installed $installedVersion

    # Move everything aside first, copy second, and undo the whole thing on any failure -
    # including a failure during the copy. An upgrade that stops half way is worse than one
    # that does not happen: the first attempt at this rolled back a failed move but not a
    # failed copy, and left the application present and the interpreter missing.
    #
    # The names every tree will be moved to are decided before the first move and written to
    # the journal, because the undo below cannot run at all if the power goes. One stamp for
    # the whole run: the two trees have different base names, so they cannot collide.
    $stamp = Get-Date -Format 'yyyyMMddHHmmss'
    $plan = @()
    foreach ($pair in $pairs) {
        if (-not (Test-Path -LiteralPath $pair.dst)) { continue }
        $aside = $pair.dst + '.old-' + $stamp
        $plan += @{ src = $pair.src; dst = $pair.dst; aside = $aside }
    }
    $moved = @()
    # Its own line, so the installer window's step follows the copy rather than staying on what came before it.
    Step 'Copying the program files into place'
    try {
        if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan }
        foreach ($pair in $plan) {
            $aside = $pair.aside
            Move-Item -LiteralPath $pair.dst -Destination $aside -ErrorAction Stop
            $moved += @{ from = $aside; to = $pair.dst }
        }
        # File by file, so the setup window's bar follows the copy as it goes (Progress): every folder first, then
        # every file, of both trees - hidden ones too, as the copy of each whole tree took them.
        $copying = @()
        foreach ($pair in $pairs) {
            New-Item -ItemType Directory -Force -Path $pair.dst | Out-Null
            # Join-Path takes two paths in Windows PowerShell; a third argument is a
            # parameter-binding error, not a longer path.
            if ($pair.src -eq 'app') { Set-InstallTag }
            $copying += @(Get-PayloadTree -Source (Join-Path $Payload $pair.src) -Destination $pair.dst)
        }
        # Nothing is compiled after the copy any more (v0.6.24's precompile was for Python): the step is the copy alone.
        $copyFiles = @($copying | Where-Object { -not $_.Folder }).Count
        $copied = 0
        foreach ($payloadItem in @($copying | Where-Object { $_.Folder })) {
            New-Item -ItemType Directory -Force -Path $payloadItem.To | Out-Null
        }
        foreach ($payloadItem in @($copying | Where-Object { -not $_.Folder })) {
            [IO.File]::Copy($payloadItem.From, $payloadItem.To, $true)
            $copied++
            Progress 'files' $copied $copyFiles
        }
        # Keep this inside the existing copy rollback, before marking either tree complete.
        $missing = Get-MissingWatcherFile -App $AppDir
        if ($missing) {
            Write-MissingWatcherFile -Missing $missing -From 'it was copied into place'
            throw ('Incomplete watcher copy at app\' + $missing)
        }
        # setup's installed() also needs both compatibility programs and the package directory.
        foreach ($name in @('runtime\python.exe', 'runtime\pythonw.exe', 'app\bin\codex-auto-resume.exe')) {
            $file = Get-Item -LiteralPath (Join-Path $OwnedHome $name) -Force -ErrorAction SilentlyContinue
            if (-not $file -or $file.PSIsContainer -or $file.Length -eq 0 -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw ('Payload is incomplete: ' + $name)
            }
        }
        if (-not (Test-Path -LiteralPath (Join-Path $AppDir 'src\codex_auto_resume') -PathType Container)) {
            throw 'Payload is incomplete: app\src\codex_auto_resume'
        }
        # Every file is in place: the journal now says so, so a run cut short from here on keeps the trees (N9).
        if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied }
    } catch {
        Warn ('Could not replace the installation: ' + $_.Exception.Message)
        if (-not $upgrade) {
            # Only the trees we created, never one that was already there.
            foreach ($pair in $pairs) {
                if (@($plan | Where-Object { $_.dst -eq $pair.dst }).Count -eq 0 -and
                    (Test-Path -LiteralPath $pair.dst) -and -not (Remove-OwnedItem $pair.dst)) {
                    Warn ('Could not clear ' + $pair.dst + '. Close what is using it and run this again.')
                }
            }
        }
        $notBack = @()
        foreach ($undo in $moved) {
            if (Test-Path -LiteralPath $undo.to) { $null = Remove-OwnedItem $undo.to }
            # Moved back only where the half-copied tree is gone: moved onto a folder that is still there, it went INTO
            # it (app\app.old-<stamp>), and a later run swept it with the rest (v0.6.18 installer audit, M5). Left
            # aside under its own name, the journal below keeps it from every sweep.
            if (Test-Path -LiteralPath $undo.to) { $notBack += $undo; continue }
            Move-Item -LiteralPath $undo.from -Destination $undo.to -Force -ErrorAction SilentlyContinue
            if (-not (Test-Path -LiteralPath $undo.to)) { $notBack += $undo }
        }
        # The journal is deliberately left where it is. The undo above is best-effort, and if
        # any part of it did not take, that file is the only record of where the tree went.
        if ($notBack.Count -gt 0) {
            Fail 'The existing installation could not be put back completely:'
            foreach ($undo in $notBack) { Write-Host ('       ' + $undo.from + ' could not be put back at ' + $undo.to) }
            Write-Host '       It is kept under that name until an installation completes.'
            Write-Host '       Close the ChatGPT/Codex app and run this installer again.'
            exit 1
        }
        if ($fromPython) { Restore-AdvancedSettings }
        # What was put back is finished only where it was before this run: not the tree an earlier run left.
        $script:PutBackWhole = $upgrade -and -not $pending
        if ($upgrade) { Fail 'The existing installation was put back; nothing was changed.' }
        else { Fail 'The first installation did not finish.' }
        Write-Host '       Close the ChatGPT/Codex app and run this installer again.'
        exit 1
    }
    # Both trees are in place, so nothing is waiting to be put back and the copies moved
    # aside are leftovers again rather than the last good ones - except in a migration, where they are the Python
    # version, kept with the journal until the new setup has run (Complete-Migration, Undo-Migration).
    # In a migration, every way out from here goes through Undo-Migration or Complete-Migration (review 9, note 2): the
    # setup's own outcome below calls one of them, and any other way out - the core missing after the copy (an
    # antivirus), a throw - reaches the `finally` at the end, which puts the Python version back while this is set.
    $script:SetupNeverRan = $true
    if ($fromPython) { $script:PendingMigration = @{ Moved = $moved; WasRunning = $watcherWasRunning } }
    if (-not $fromPython) {
        if (Test-Path -LiteralPath $Journal) { $null = Remove-OwnedItem $Journal }
        foreach ($old in $moved) { $null = Remove-OwnedItem $old.from }
    }

    # The settings window and the icon live at the payload root because the window
    # resolves runtime\python.exe and app\src relative to its own directory. The window may
    # be open right now, so the same move-aside rule applies to it. By name, from the list
    # checked above - never everything the payload root happens to hold.
    foreach ($name in $rootFiles) {
        $source = Join-Path $Payload $name
        $target = Join-Path $InstallHome $name
        if ($fromPython) { Save-MigratedFile $target }
        try {
            Copy-Item -LiteralPath $source -Destination $target -Force -ErrorAction Stop
        } catch {
            $aside = $target + '.old-' + (Get-Date -Format 'yyyyMMddHHmmss')
            Move-Item -LiteralPath $target -Destination $aside -Force -ErrorAction SilentlyContinue
            # A second failure is said, and the run goes on to its setup: thrown here, it ended the update after the
            # program trees were replaced and before the watcher was set up, with no last word (v0.6.18 audit, M6).
            try { Copy-Item -LiteralPath $source -Destination $target -Force -ErrorAction Stop }
            catch {
                Fail ($name + ' could not be replaced: ' + $_.Exception.Message)
                Write-Host '       Close the Dashboard and run this installer again; the rest of the update goes on.'
            }
        }
    }
    foreach ($stale in (Get-ChildItem -LiteralPath $OwnedHome -File -Filter '*.old-*' -ErrorAction SilentlyContinue)) {
        if ($stale.Name -notmatch '^(CodexAutoResumeSettings\.exe|codex-auto-resume\.ico)\.old-[0-9]{14}(-new)?\z') { continue }
        $null = Remove-OwnedItem $stale.FullName
    }
    if (-not (Test-Path -LiteralPath $Core)) {
        # Copied a moment ago, so it is not the payload that lacks it. In a migration the `finally` at the end puts the
        # Python version back and says so; in every other run the version that was here is already replaced.
        $then = 'The version that was installed is put back now.'
        if (-not $fromPython -and $upgrade) {
            $then = @('The installed version had already been replaced, so nothing is being recovered now.',
                      'Your settings and pending recoveries were kept. Run this installer again to finish it.')
        } elseif (-not $fromPython) { $then = 'The other files were copied, but nothing was set up and nothing runs.' }
        Write-StartRefusal -Why ('A security program on this PC may have stopped or removed codex-auto-resume.exe: it was copied into ' +
                                 'place and is gone.') -Then $then
        exit 1
    }
    # No Python runs from here on (PLAN 6.5), and the line a person reads names none (maintainer 2026-12-05): the program's own
    # files are in place. It is the setup window's milestone for this step (gui/InstallerFlow.cs), beside the
    # "[ok] Bundled Python" one an earlier version's own installer still prints.
    Ok 'The program files are in place'
    # The payload is itself a valid local marketplace, so the plugin installs from the bytes
    # already on disk rather than from GitHub, with no network access. Nothing *here*
    # verifies those bytes: on the plugin route the bootstrap checked the archive before
    # unpacking it, and a hand-extracted download carries only the assurance whoever
    # downloaded it obtained for themselves.
    Step 'Registering the Codex plugin'
    if ($script:EngineUnproven) {
        # The Store package's engine, named before the copy and not started since: the core just installed says whether it
        # is OpenAI's. Refused, nothing of Codex is started, and the plugin is told as one that could not be registered.
        $codex = Get-CodexCli -RuntimeCore $Core
        if ($null -eq $codex) { Warn 'The Codex found before the files were copied is not one this installer may start.' }
    }
    $notRun = @{ Code = 1; TimedOut = $false; Out = ''; Err = '' }
    $added = if ($null -eq $codex) { $notRun } else { Invoke-Codex $codex @('plugin', 'marketplace', 'add', $AppDir) }
    if ($added.Code -ne 0) {
        # A previous install may have registered the same marketplace name from GitHub.
        # Repointing it at the payload is the upgrade path, so replace rather than fail.
        if (($added.Err + $added.Out) -match 'already added from a different source') {
            Step 'Repointing the existing marketplace at this installation'
            $null = Invoke-Codex $codex @('plugin', 'marketplace', 'remove', $MarketplaceName)
            $added = Invoke-Codex $codex @('plugin', 'marketplace', 'add', $AppDir)
        }
    }
    if ($added.Code -ne 0) { Warn 'Could not register the local marketplace; the Codex skill may be unavailable.' }
    # Three commands to Codex - add the marketplace, upgrade it, add the plugin - each counted once done (Progress).
    Progress 'plugin' 1 3
    # Ours, by name - never the no-name form. Without a name, Codex refreshes every Git
    # marketplace the user has configured and reinstalls those vendors' plugins: an action on
    # other people's software that nobody asked this installer to take, and a network fetch on
    # the route that promises none. Measured in an isolated CODEX_HOME: for the local
    # marketplace registered above, the named form is a no-op ("not configured as a Git
    # marketplace"); it only does anything when a GitHub registration survived the repoint.
    if ($null -ne $codex) { $null = Invoke-Codex $codex @('plugin', 'marketplace', 'upgrade', $MarketplaceName) }
    Progress 'plugin' 2 3
    $installed = if ($null -eq $codex) { $notRun } else { Invoke-Codex $codex @('plugin', 'add', ($PluginName + '@' + $MarketplaceName)) }
    if ($installed.Code -ne 0 -and (($installed.Err + $installed.Out) -match 'os error 5|back up plugin cache')) {
        # Codex replaces the plugin by backing up its cache directory, and it cannot while
        # a file inside that directory is open. The open file is ours: Codex starts this
        # plugin's MCP launcher, which lives in the plugin, so the plugin cannot be updated
        # while Codex is using it. Stopping only our own launchers is enough - Codex starts
        # a fresh one the next time it needs the server.
        $ours = Get-OwnedMcpProcess -Roots @($InstallHome, $PluginCacheRoot)
        if ($ours.Count -gt 0) {
            Step 'Releasing the plugin files this installation is holding open'
            foreach ($process in $ours) {
                Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue
            }
            Start-Sleep -Milliseconds 800
            $installed = Invoke-Codex $codex @('plugin', 'add', ($PluginName + '@' + $MarketplaceName))
        }
    }
    if ($installed.Code -ne 0) {
        # After an edition change, what is and is not the new edition yet (Write-PluginNotUpdated).
        if ($editionChange) { Write-PluginNotUpdated -From $previousEdition -To $edition }
        else { Write-PluginNotUpdated }
    } else { Ok 'Codex plugin installed' }
    Progress 'plugin' 3 3

    # Every run, not only when a locked file forced it: a tool server Codex started before the
    # files were replaced is still running the previous version's code, and that code may not
    # read the state the new version writes. It holds no state of its own, so ending it only
    # costs a restart - Codex starts a fresh one, from the new files, when it next needs the
    # tools. Only this installation's own launchers are touched, found by path, never by name.
    $stale = Get-OwnedMcpProcess -Roots @($InstallHome, $PluginCacheRoot)
    if ($stale.Count -gt 0) {
        Step 'Restarting the plugin tools on the new version'
        foreach ($process in $stale) {
            Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue
        }
    }

    # The entry in Add or remove programs is written by the engine's setup below, and only where this has
    # left an uninstaller for it to name. Only for the ordinary home: an installation somewhere the person
    # chose through CODEX_AUTO_RESUME_PLUGIN_HOME would need the uninstaller told where it is, and gets none.
    # The ordinary home named by that variable is still the ordinary home (Test-DefaultHome): every update the
    # Dashboard starts names it so, and kept nothing until v0.6.17 - which this puts back, update by update.
    if ([string]::IsNullOrWhiteSpace($env:CODEX_AUTO_RESUME_PLUGIN_HOME) -or
        (Test-DefaultHome -Root $OwnedHome -Profile $env:USERPROFILE)) {
        if ($fromPython) { Save-MigratedFile (Join-Path (Join-Path $OwnedHome 'uninstall') 'install.ps1') }
        $null = Install-KeptUninstaller -Source $PSCommandPath
    }

    # The advanced settings as they are, before the new advanced setup may change them, for a put-back (Undo-Migration).
    # Where the edition is entered the copy is there already, from before its features went off (above).
    if ($fromPython -and $edition -eq 'advanced' -and -not $entersAdvanced) { Save-AdvancedSettings }
    Step 'Setting up the watcher'
    # From here the new version's setup starts the watcher, and nothing else does.
    $script:WatcherStoppedForUpdate = $false
    $setupArgs = @('setup')
    # An upgrade repairs an installation; it does not get to decide anything for its owner.
    # Plain `setup` runs the engine's `enable` and registers the sign-in entry, so upgrading
    # over an installation whose owner had paused recovery switched it back on, and put back
    # a sign-in entry they had removed - silently, under the name of an update. `--keep-state`
    # leaves the pause switch alone and only re-registers an autostart that is already ours,
    # which still repairs a stale path after the runtime moves.
    #
    # Only on the upgrade branch. A first install has no decision to preserve, and has to end
    # up enabled and registered or nothing is being watched.
    if ($upgrade) { $setupArgs += '--keep-state' }
    # An edition change is the new edition's to act on, and only it knows what that means for it:
    # entering the advanced edition starts every advanced feature off, whatever an earlier advanced
    # installation left on. Setup carries the edition it replaced across to `install --edition-from`.
    #
    # A home with no program in it but advanced state in config\advanced is the other way in. An
    # uninstall keeps config\ unless it purges, so the state of an advanced installation that was
    # armed, moved to the standard edition and then uninstalled is still there, and nothing says
    # which edition ran here last. The advanced archive installed over it enters from standard as
    # far as setup is told, so every advanced feature starts off rather than coming back on.
    # Unless the uninstall said it took the advanced edition away (config\edition-left.txt, v0.6.16): then this is the
    # same edition coming back, and its choices stay as an update keeps them (K2, amended by the maintainer on 2026-10-18).
    if ($editionChange) { $setupArgs += @('--edition-from', $previousEdition) }
    if ($fromPython -and $editionChange -and $edition -eq 'advanced') { $script:MigrationEditionFrom = $true }
    elseif (-not $upgrade -and $edition -eq 'advanced' -and $advancedLeft -and $leftBy -cne 'advanced') {
        $setupArgs += @('--edition-from', 'standard')
    }
    if ($SkipStartup) { $setupArgs += '--no-startup' }
    if ($upgrade -and -not $watcherWasRunning) { $setupArgs += '--watcher-was-stopped' }
    # 2 means everything was done but the watcher was not seen running - a real outcome that
    # is neither success nor failure. Treating it as failure would roll back a good install;
    # treating it as success is how this script came to end with "Installed and running."
    # about a watcher nobody had looked at.
    $SETUP_UNCONFIRMED = 2
    # 4 means everything was done and the watcher, which was not running before this update, was left stopped
    # (--watcher-was-stopped): a success, whose last word says so rather than "Nothing else to do" (v0.6.23 acceptance
    # G1). Setup says it only when asked (CODEX_AUTO_RESUME_SETUP_SAYS_LEFT_STOPPED), so a caller that does not ask -
    # an older installer, the bootstrap - still hears 0.
    $SETUP_LEFT_STOPPED = 4
    # 5 means everything was done and the watcher, which was not running before this update because it had ended
    # unexpectedly in this sign-in - a crash, not a stop, a restart, a shutdown or a sign-out - was started again and
    # seen running (plugin_setup.py ended_by_itself, v0.6.24): a success, whose last word says why a watcher that was not running runs now. Said only
    # when asked (CODEX_AUTO_RESUME_SETUP_SAYS_STARTED_AGAIN), as 4 is.
    $SETUP_STARTED_AGAIN = 5
    # This run looks at the watcher again after the health check (watcher-running, below) and says the last word, so a
    # watcher setup could not confirm within its wait is "not confirmed yet" in setup's own line, not a verdict
    # the last word then contradicts (v0.6.17, the live acceptance's second round). Said as a variable for this one
    # call, the way the bootstrap says it to an installed setup that may be older.
    $env:CODEX_AUTO_RESUME_SETUP_WILL_LOOK_AGAIN = '1'
    $env:CODEX_AUTO_RESUME_SETUP_SAYS_LEFT_STOPPED = '1'
    $env:CODEX_AUTO_RESUME_SETUP_SAYS_STARTED_AGAIN = '1'
    try { $code = Invoke-Setup $setupArgs }
    finally {
        $script:SetupNeverRan = [bool]$script:StartRefused
        $env:CODEX_AUTO_RESUME_SETUP_WILL_LOOK_AGAIN = $null; $env:CODEX_AUTO_RESUME_SETUP_SAYS_LEFT_STOPPED = $null
        $env:CODEX_AUTO_RESUME_SETUP_SAYS_STARTED_AGAIN = $null
    }
    # A missing host cannot become ready by waiting longer. Use the existing setup failure path.
    $missing = Get-MissingWatcherFile -App $AppDir
    if ($missing) {
        Fail ('Watcher file missing or invalid after setup at app\' + $missing)
        Write-MissingWatcherFile -Missing $missing -From 'it was installed' -Then 'The watcher cannot run without it.'
        $code = 1
    }
    $watcherUnconfirmed = $code -eq $SETUP_UNCONFIRMED
    $watcherLeftStopped = $code -eq $SETUP_LEFT_STOPPED
    $watcherStartedAgain = $code -eq $SETUP_STARTED_AGAIN
    if ($watcherStartedAgain) { $code = 0 }
    if ($code -ne 0 -and -not $watcherUnconfirmed -and -not $watcherLeftStopped -and $fromPython) {
        Fail 'Setup did not complete, so the Python version that was installed is put back; read the message above.'
        # The last word says what was put back, and only that (review 9, B1).
        $undone = Undo-Migration -Moved $moved -WasRunning $watcherWasRunning
        if ($undone -ceq 'restored') {
            Write-Host 'Nothing was changed: the version that was installed is installed again.'
        } elseif ($undone -ceq 'unregistered') {
            Write-Host 'The version that was installed is installed again, but its own setup did not complete; read the messages above.'
        } elseif ($undone -ceq 'kept-new') {
            Write-Host 'This version stays installed, but its setup did not complete, and its watcher was asked to stop; read the messages above.'
            Write-Host 'Run this installer again to repair it and start the watcher again.'
        }
        exit 1
    }
    if ($code -ne 0 -and -not $watcherUnconfirmed -and -not $watcherLeftStopped) {
        Fail 'Setup did not complete. Nothing was removed; read the message above.'
        if ($missing) {
            Write-Host '       Nothing is being watched yet.'
            Write-Host '       Your settings and pending recoveries were kept. Run this installer again to finish it.'
        } elseif ($script:StartRefused) {
            Write-Host '       The files of this version were already in place by then, and it was not set up.'
            Write-Host '       Your settings and pending recoveries were kept. Run this installer again to finish it.'
        }
        # A watcher stopped for this update that the failed setup did not start again is said, not left unsaid.
        if ($watcherWasRunning -and (Invoke-Setup @('watcher-running')) -ne 0) {
            Warn 'The watcher that was stopped for this update is not running, so nothing is being recovered now.'
            Write-Host '       Open Start Menu > Codex Auto Resume and use Start watcher, or run this again.'
        }
        exit 1
    }

    # The new setup has run: the Python version this replaced goes now (PLAN 6.5).
    # Even if the health check never finishes, the choices now belong to the installed
    # edition. Replaying a first setup would enable recovery and register startup again.
    Save-PendingInstall -Version (Get-AppVersion -Root $AppDir) -From $edition -Running $false
    if ($fromPython) { Complete-Migration -Moved $moved }
    Remove-LeftLauncher
    Remove-SignInLeft
    foreach ($name in @($PickRecord, ($PickRecord + '.writing'), $PickUninstaller)) {
        $left = Join-Path $OwnedHome $name
        if (Test-OrdinaryFile $left) { $null = Remove-OwnedItem $left }
    }
    # The trees an interrupted run left aside that its journal still claimed (Restore-InterruptedCopy) were kept until
    # this run had a complete installation; it has one now, set up, so they go too, as Complete-Migration's do - one a
    # migration cut off at its setup left was the Python version, and stayed through this run (review 9, note 1).
    foreach ($aside in @($claimedAside)) {
        if ($aside -and (Test-Path -LiteralPath $aside)) { $null = Remove-OwnedItem $aside }
    }
    # D8: the Pythons a person chose in the advanced edition (runtimes\ and runtimes\chosen.json) - this version runs
    # none, in either edition, and has no card to delete them on. A first installation here has none to delete.
    if (-not $firstHere -and (Test-Path -LiteralPath $ChosenRuntimes)) {
        if (Remove-OwnedItem $ChosenRuntimes) { Ok 'Removed the Pythons chosen in the advanced edition, which this version does not use' }
        else { Step 'A Python chosen in the advanced edition is still in use; it is removed by the next update or repair' }
    }

    # After the change succeeded, never before: setup has finished, so the standard edition is what is installed.
    $null = Remove-SavedAccounts -Asked ([bool]$DeleteSavedAccounts) -EditionChange $editionChange -Edition $edition

    Set-DesktopShortcut

    Step 'Checking the installation'
    $null = Invoke-Setup @('doctor')
    # v0.6.26 (update resilience, proposal 8): the health check's own problem line, which the last word repeats in place
    # of "Nothing else to do." - a ChatGPT app that is only closed is no problem there, and says so.
    $doctorProblem = $null
    if ($LASTEXITCODE -ne 0) {
        Warn 'The health check reported a problem. Recovery is installed but may not be ready.'
        $doctorProblem = @($script:SetupLines | Where-Object { $_ -like 'health check     : problem - *' }) | Select-Object -Last 1
        if (-not $doctorProblem) { $doctorProblem = 'health check     : problem - see the lines above' }
        # Set up, and its program no longer starts: never "Installed and running."
        if ($script:StartRefused) { Write-Host '       This version was installed and set up, and its program does not start any more.' }
        $doctorProblem = $doctorProblem.Substring('health check     : problem - '.Length)
    }
    $nothingElse = if ($doctorProblem) { 'Recommended settings are already on. The health check found a problem: ' + $doctorProblem }
                   else { 'Recommended settings are already on. Nothing else to do.' }
    # Setup waits for the watcher it started while its process is alive, up to 45 seconds (plugin_setup.WATCHER_WAIT;
    # v0.6.22: the launcher takes 10 to 15 seconds before it starts the supervised child). A watcher can still take its
    # mutex just after that (v0.6.17 live acceptance: 6 to 9 seconds, on the wait it had then), and this run then ended
    # "could not be confirmed" under a health check that had just seen the mutex held. So it is looked at once more,
    # now, before the last word: a watcher running now is a watcher running.
    # The look's one line is said in English, for this English log, whatever Interface language the PC stores.
    if ($watcherUnconfirmed) {
        $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = '1'
        try { if ((Invoke-Setup @('watcher-running')) -eq 0) { $watcherUnconfirmed = $false } }
        finally { $env:CODEX_AUTO_RESUME_SETUP_ENGLISH = $null }
    }

    $missing = Get-MissingWatcherFile -App $AppDir
    if ($missing) {
        Fail ('Watcher file missing or invalid after the health check at app\' + $missing)
        Write-MissingWatcherFile -Missing $missing -From 'it was installed' `
                                 -Then 'The watcher cannot run without it, so nothing is being watched.'
    }
    # The Dashboard that closed for this update opens again on the new version, where it was (Open-ClosedDashboard).
    Open-ClosedDashboard -Updated

    Write-Host ''
    if ($script:Failed) { Write-Host 'Finished with problems. See the messages above.'; exit 1 }
    # What was done to an installation that was there: repaired (this version over itself) or updated.
    $keptLine = if ($repair) { 'Repaired. Your settings and pending recoveries were kept.' }
                else { 'Updated. Your settings and pending recoveries were kept.' }
    if ($watcherUnconfirmed) {
        if ($upgrade) { Write-Host $keptLine }
        else { Write-Host 'Installed.' }
        Write-Host 'The watcher could not be confirmed running, so nothing is being watched yet.'
        Write-Host 'Open Start Menu > Codex Auto Resume and use Start watcher, or run this again.'
    } elseif ($previousWatcherStillRunning) {
        Write-Host $keptLine
        Write-Host 'The previous version of the watcher was asked to stop and is still finishing'
        Write-Host 'what it was doing; nothing was ended by force. Once it has stopped, open'
        Write-Host 'Start Menu > Codex Auto Resume and use Start watcher - or sign out and back in.'
    } elseif ($watcherLeftStopped) {
        # The setup window reads the line after $keptLine for its Finish page (InstallerFlow.LeftStoppedLine).
        Write-Host $keptLine
        $what = if ($repair) { 'repair' } else { 'update' }
        Write-Host ('The watcher was not running before this ' + $what + ', so it was left stopped; nothing is being watched yet.')
        # v0.6.24: which - a watcher that ended by itself is started again ($watcherStartedAgain, below).
        Write-Host 'It had been stopped, or had ended with a restart, a shutdown or a sign-out, or had never started.'
        Write-Host 'Open Start Menu > Codex Auto Resume and use Start watcher, or use Start watcher on the Dashboard.'
    } elseif ($watcherStartedAgain) {
        Write-Host $keptLine
        $what = if ($repair) { 'repair' } else { 'update' }
        # Not InstallerFlow.LeftStoppedLine's start: the Finish page's left-stopped box is not this one's.
        Write-Host ('The watcher had ended unexpectedly before this ' + $what + ' (in this sign-in, not by a stop or ' +
                    'a restart), so it was started again and is running.')
        Write-Host $nothingElse
    } else {
        if ($upgrade) { Write-Host $keptLine }
        else { Write-Host 'Installed and running.' }
        Write-Host $nothingElse
    }
    Write-Host ''
    Write-Host 'To change anything: open Codex and ask "open auto resume settings",'
    Write-Host 'or use Start Menu > Codex Auto Resume.'
    Complete-InstallRecord
    exit 0
} finally {
    # Every way out before the setup step - a put-back installation, a stop, an error - starts the stopped watcher again.
    # A migration that left by any way but its setup's outcome puts the Python version back first (Undo-Migration),
    # which starts its watcher itself.
    if ($null -ne $script:PendingMigration) {
        try {
            $pending = $script:PendingMigration
            Fail 'The update stopped before its setup ran, so the Python version that was installed is put back.'
            $undone = Undo-Migration -Moved $pending.Moved -WasRunning $pending.WasRunning
            if ($undone -ceq 'restored') { Write-Host 'Nothing was changed: the version that was installed is installed again.' }
        } catch { }
    }
    try { Start-StoppedWatcher } catch { $script:WatcherLeftStopped = $true }
    if ($script:PutBackWhole -and -not $script:WatcherLeftStopped) { try { Complete-InstallRecord } catch { } }
    # Every way out once the Dashboard was asked to close - a stop, a put-back installation, an error - opens it again.
    try { Open-ClosedDashboard } catch { }
}
