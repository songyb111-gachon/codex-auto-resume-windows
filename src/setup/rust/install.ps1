<#
    Installer for codex-auto-resume-windows, from v0.6.27: the Rust payload (PLAN 6.1).

    The installation is done by this archive's setup program, payload\app\bin\codex-auto-resume-setup.exe. What this script
    still does itself: it answers whoever starts it with that program's lines and exit code; it runs again outside an app
    installed as a package; and it removes an installation (-Uninstall), since no program can take its own file away.

    It keeps its name, its switches, its lines and its exit codes. Install.cmd and Uninstall.cmd start it, and so do the
    updaters of every version already installed; Settings > Apps starts the copy an installation keeps in uninstall\.

    Re-running it is the upgrade and the repair path. Settings, pending recoveries, retry budgets and logs live beside
    the installation and are not touched by it. There is no administrator requirement, and nothing is registered outside
    the current user.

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

if ($MarketplaceName -cne 'codex-auto-resume-windows') {
    throw 'Only the Codex Auto Resume marketplace can be installed or removed.'
}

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
# Text in and out as UTF-8. The programs' lines are UTF-8, and PowerShell 5.1 decodes a program's output by [Console]::OutputEncoding - the console's code
# page, 949 on a Korean Windows - so its Korean lines arrived as broken characters (issue #33). The Dashboard
# reads this script's output as UTF-8 too. A process with no console to set is no failure.
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch { }

function Step { param([string]$m) Write-Host ('  ' + $m) }
function Ok   { param([string]$m) Write-Host ('  [ok] ' + $m) }
function Warn { param([string]$m) Write-Host ('  [!]  ' + $m) -ForegroundColor Yellow }
function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) -ForegroundColor Red; $script:Failed = $true }

function Write-Line {
    # A line of the setup program's, in the colour the ones above give it.
    param([string]$Text)
    if ($Text.StartsWith('  [!]  ')) { Write-Host $Text -ForegroundColor Yellow }
    elseif ($Text.StartsWith('  [x]  ')) { Write-Host $Text -ForegroundColor Red }
    else { Write-Host $Text }
}

# ----------------------------------------------------------------------- the setup program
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

# One installation at a time, whichever way it is asked for. The programs take this lock themselves.
$LockName = 'Local\CodexAutoResume.Install'
# What the setup program ends with where Windows takes this run for a part of an app installed as a package: nothing was
# done, and this script has to get out first (car-bin's module script).
$OutsideFirst = 96

function Invoke-SetupProgram {
    <#
        The setup program with this script's own switches: its lines as they come, each where it says it belongs, and its
        exit code. $null where Windows did not start it, which is said unless -Quiet. The line for a run that is inside
        an app goes into $script:InsideLine and is not said here. -Marked: this run is one that got out, or could not.

        "Install another version" of a version before v0.6.28 holds the installer's lock on this very thread and calls this
        script on it. Another process cannot get in then, so the lock is let go for it: only once the program says that it
        stands in the queue, which is what keeps anybody else out, and it is taken back when the program has ended.
    #>
    param([string]$Program, [string[]]$Switches, [switch]$Marked, [switch]$Quiet)
    $lock = New-Object System.Threading.Mutex($false, $LockName)
    $free = $false
    try { $free = $lock.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $free = $true }
    if ($free) { $lock.ReleaseMutex() }
    $letGo = 'Local\CodexAutoResume.LetGo.' + [guid]::NewGuid().ToString('N')
    $queued = New-Object System.Threading.EventWaitHandle($false, [System.Threading.EventResetMode]::AutoReset, $letGo)
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $Program
    $start.Arguments = @(foreach ($word in @('-Script') + @($Switches)) { Quote-Argument $word }) -join ' '
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.StandardOutputEncoding = New-Object System.Text.UTF8Encoding $false
    $process = $null
    # In this process's own variables, which the program is given: a copy of them cannot be made where two names differ
    # in their case alone.
    if ($free) { $env:CODEX_AUTO_RESUME_LET_GO_EVENT = $letGo }
    if ($Marked) { $env:CODEX_AUTO_RESUME_OUTSIDE = '1' }
    try { $process = [System.Diagnostics.Process]::Start($start) }
    catch {
        $refused = $_.Exception.GetBaseException()
        if ($refused -isnot [System.ComponentModel.Win32Exception]) { throw }
        # As `&` would have thrown it, which is what Get-StartRefusal reads.
        $why = Get-StartRefusal -Program $Program -Caught @{
            Exception = New-Object System.Management.Automation.ApplicationFailedException 'It did not start', $refused }
        if (-not $Quiet) { Write-NotStarted -Why $why }
        return $null
    } finally {
        $env:CODEX_AUTO_RESUME_LET_GO_EVENT = $null
        $env:CODEX_AUTO_RESUME_OUTSIDE = $null
    }
    $taken = 0
    if ($free) {
        while (-not $queued.WaitOne(50) -and -not $process.HasExited) { }
        # As often as this thread holds it, which is not at all unless whoever called this script took it.
        try { while ($true) { $lock.ReleaseMutex(); $taken++ } } catch { }
    }
    $answered = $false
    while ($null -ne ($line = $process.StandardOutput.ReadLine())) {
        if (-not $line) { continue }
        $answered = $true
        $text = $line.Substring(1)
        if ($line.StartsWith('2')) { $script:InsideLine = $text }
        # A run outside has one stream for all it says (Get-OutsideSource).
        elseif ($line.StartsWith('1') -and -not $script:Marked) { [Console]::Error.WriteLine($text) }
        else { Write-Line $text }
    }
    $process.WaitForExit()
    for (; $taken -gt 0; $taken--) {
        try { $null = $lock.WaitOne(60000) } catch [System.Threading.AbandonedMutexException] { }
    }
    $code = $process.ExitCode
    if (-not $answered -and $code -ne 0 -and -not $Quiet) {
        Write-NotStarted -Why (Get-NoAnswer -Program $Program -Code $code)
        return 1
    }
    return $code
}

function Write-Title {
    Write-Host ''
    Write-Host 'Codex Auto Resume'
    Write-Host ''
}

function Write-NotStarted {
    # The setup program did not run, so nothing at all was done.
    param([string]$Why, [string]$Missing)
    Write-Title
    if ($Missing) { Fail ('Payload is incomplete: app\bin\' + $Missing) }
    $then = 'Nothing was installed or changed.'
    if (Test-Path -LiteralPath $AppDir) { $then = 'Nothing was changed: the version installed here is as it was and goes on.' }
    if ((Test-Path -LiteralPath (Join-Path $InstallHome '.codex-auto-resume-deploy')) -or
        (Test-Path -LiteralPath (Join-Path $InstallHome '.codex-auto-resume-install-journal.json'))) {
        # An installation that was cut off is still to be settled, so what is here is not as it was.
        $then = 'Your settings and pending recoveries were kept. Run this installer again to finish it.'
    }
    Write-StartRefusal -Why $Why -Then $then
}

# ----------------------------------------------------------------------- inside another app (v0.6.17)
# A process descended from an MSIX app - the Codex app (OpenAI.Codex), Claude desktop - writes HKCU and %APPDATA%
# into that app's private view, which Windows itself never reads (measured 2026-10-19). Run by an agent inside one
# of them, this installer would put the entry in Settings > Apps, the Run value, the notifications' identity, the
# link handler and the Start menu shortcut where Windows never looks. The setup program sees it (car-platform kernel
# host_app: a live ancestor with package identity) and says so before it does anything. Then this script runs again
# outside through WMI's Win32_Process.Create - the WMI service creates the process, with this run's environment and
# parameters and CODEX_AUTO_RESUME_OUTSIDE=1, which stops a second relaunch - passes on what that run prints as it prints
# it, and ends with its exit code. Where it cannot get out, it carries on and says once what will stay inside the app.
# scripts/bootstrap.ps1 has the same four functions for its own runs.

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
    # The exit code of the run outside that did this run's work instead, or $null where this run cannot get out.
    param([string]$Script, [string[]]$Switches, [hashtable]$Values, [string[]]$Arguments, [hashtable]$Environment)
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) ('CodexAutoResume-Outside-' + [guid]::NewGuid().ToString('N').Substring(0, 16))
    try {
        $null = New-Item -ItemType Directory -Path $folder -ErrorAction Stop
        $log = Join-Path $folder 'output.txt'
        $codeFile = Join-Path $folder 'code.txt'
        $variables = Get-OutsideVariables -Script $Script -Switches $Switches -Values $Values -Arguments $Arguments `
                                          -Log $log -CodeFile $codeFile -Environment $Environment
        return (Invoke-Outside -Source (Get-OutsideSource) -Variables $variables -Log $log -CodeFile $codeFile)
    } catch {
        return $null
    } finally {
        Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($DesktopShortcut -and $NoDesktopShortcut) {
    Fail '-DesktopShortcut and -NoDesktopShortcut ask for opposite things; nothing was changed.'
    exit 1
}
if ($env:OS -ne 'Windows_NT') { Fail 'This tool targets Windows only.'; exit 1 }

# The same override the Python side honours. It exists for a machine whose profile is
# not where the state should live, and the two have to agree about it: the installer
# deploying to one home while setup configures another is exactly the split this
# release removes.
$InstallHome = $env:CODEX_AUTO_RESUME_PLUGIN_HOME
if ([string]::IsNullOrWhiteSpace($InstallHome)) {
    $InstallHome = Join-Path $env:USERPROFILE '.codex-auto-resume'
}
$Payload     = Join-Path (Split-Path -Parent $PSScriptRoot) 'payload'
$AppDir      = Join-Path $InstallHome 'app'
$RunDir      = Join-Path $InstallHome 'runtime'
$ChosenRuntimes = Join-Path $InstallHome 'runtimes'
# Each Codex call has the same budget as plugin listing (which took up to 150 s in live acceptance).
$CodexListSeconds = 300
$script:CodexWaitSeconds = $CodexListSeconds
# Where Codex keeps its copy of this plugin. The MCP launcher runs from there rather than
# from the installation, so recognising our own process needs both roots.
$codexHomeDir = $env:CODEX_HOME
if ([string]::IsNullOrWhiteSpace($codexHomeDir)) { $codexHomeDir = Join-Path $env:USERPROFILE '.codex' }
$PluginCacheRoot = Join-Path (Join-Path (Join-Path $codexHomeDir 'plugins') 'cache') $MarketplaceName
# The Rust core (PLAN 1.7): every command this script asks of the installation, and of this archive's copy of it.
$Core        = Join-Path $AppDir 'bin\codex-auto-resume.exe'
$PayloadCore = Join-Path $Payload 'app\bin\codex-auto-resume.exe'
# car-legacy's console stand-in in a Rust installation; a Python version's own interpreter in the one being replaced.
$Python      = Join-Path $RunDir 'python.exe'
# The one this archive came with; the installed one for the copy an installation keeps, which only removes.
$SetupProgram = Join-Path $Payload 'app\bin\codex-auto-resume-setup.exe'
if ($Uninstall -and -not (Test-Path -LiteralPath $SetupProgram -PathType Leaf)) {
    $SetupProgram = Join-Path $AppDir 'bin\codex-auto-resume-setup.exe'
}

$switches = @(foreach ($name in 'SkipStartup', 'Uninstall', 'Purge', 'AllowEditionChange', 'Silent',
                                'DesktopShortcut', 'NoDesktopShortcut', 'DeleteSavedAccounts') {
    if (Get-Variable -Name $name -ValueOnly) { $name }
})
$words = @(foreach ($name in $switches) { '-' + $name }) + @('-PluginName', $PluginName)
$script:InsideLine = $null
# A run CODEX_AUTO_RESUME_OUTSIDE=1 marks is one that got out: it never relaunches, and the mark goes no further than it.
$script:Marked = $env:CODEX_AUTO_RESUME_OUTSIDE -ceq '1'
$env:CODEX_AUTO_RESUME_OUTSIDE = $null

if (-not $Uninstall) {
    if (-not (Test-Path -LiteralPath $Payload)) { Write-Title; Fail 'This installer is missing its payload folder.'; exit 1 }
    if (-not (Test-Path -LiteralPath $SetupProgram -PathType Leaf)) {
        $leaf = Split-Path -Leaf $SetupProgram
        Write-NotStarted -Missing $leaf -Why ('A security program on this PC may have stopped or removed ' + $leaf +
                                              ': this installer came with it, and it is not there.')
        exit 1
    }
}
$code = 0
if (-not $Uninstall -or (-not $script:Marked -and (Test-Path -LiteralPath $SetupProgram -PathType Leaf))) {
    $code = Invoke-SetupProgram -Program $SetupProgram -Switches $words -Marked:$script:Marked -Quiet:$Uninstall
    if ($code -eq $OutsideFirst) {
        $code = Resolve-OutsideRun -Script $PSCommandPath -Switches $switches `
                                   -Values @{ PluginName = $PluginName; MarketplaceName = $MarketplaceName }
        if ($null -ne $code) { exit $code }
        Write-Line $script:InsideLine
        if (-not $Uninstall) { $code = Invoke-SetupProgram -Program $SetupProgram -Switches $words -Marked }
    }
}
if (-not $Uninstall) {
    # They were for this installation. Whoever called this script starts other things in the same process.
    foreach ($name in 'PROGRESS_LINES', 'SETUP_SIGN_IN_ANSWERED', 'SETUP_CLAIMED_HOME', 'SETUP_CLAIMED_CORE', 'SETUP_CLAIMED_TOKEN') {
        [Environment]::SetEnvironmentVariable('CODEX_AUTO_RESUME_' + $name, $null)
    }
    $env:CODEX_AR_HANDOVER_UPDATE = $null
    if ($null -eq $code) { $code = 1 }
    exit $code
}

# ----------------------------------------------------------------------- from here on: taking an installation away
# The setup window's progress lines (Progress), read once and then taken out of the environment: what this run starts that
# lives on never inherits it.
$script:ProgressLines = $env:CODEX_AUTO_RESUME_PROGRESS_LINES -ceq '1'
$script:ProgressSaid = @{}
# Why the program asked last did not start, or $null (Write-EngineRefusal), and the reasons already said.
$script:StartRefused = $null
$script:RefusalsSaid = @{}
$env:CODEX_AUTO_RESUME_PROGRESS_LINES = $null

# The mutex is not released explicitly. This script has many exit points, and Windows
# releases a mutex when the owning process ends, which for an installer is moments after
# the last of them. A previous run that was killed leaves it abandoned rather than held:
# WaitOne then throws instead of returning, and an abandoned lock means the holder is
# gone, so it is taken rather than treated as contention.
$script:InstallLock = New-Object System.Threading.Mutex($false, $LockName)
$held = $false
try { $held = $script:InstallLock.WaitOne(0) }
catch [System.Threading.AbandonedMutexException] { $held = $true }
if (-not $held) {
    Fail 'Another Codex Auto Resume installation is already running.'
    Write-Host '       Wait for it to finish, then run this again.'
    exit 1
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

function Get-OwnedMcpProcess {
    # A name alone never authorizes stopping a launcher. Require a known image under an owned root,
    # including this plugin's specific cache folder. Skip unreadable paths.
    param([string[]]$Roots)
    $found = @()
    $all = @(Get-CimInstance Win32_Process -Filter "Name='codex-auto-resume-mcp.exe'" -Property ProcessId,ExecutablePath -ErrorAction SilentlyContinue)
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
    # Only this home's windows. The initiating Dashboard reopens itself after setup exits.
    $found = @()
    $starter = 0
    [void][int]::TryParse([string]$env:CODEX_AUTO_RESUME_UPDATING_DASHBOARD, [ref]$starter)
    $all = @(Get-CimInstance Win32_Process -Filter "Name='CodexAutoResumeSettings.exe'" -Property ProcessId,ExecutablePath -ErrorAction SilentlyContinue)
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
        A Python image is only a candidate. The installed engine confirms a running watcher.
        HostOnly selects the Rust host for rollback and the uninstall exemption.
    #>
    param([switch]$RequireAnswer, [switch]$HostOnly, [switch]$Watching)
    $found = @()
    $onError = if ($RequireAnswer) { 'Stop' } else { 'SilentlyContinue' }
    $all = @(Get-CimInstance Win32_Process -Filter "Name='pythonw.exe' OR Name='python.exe' OR Name='CodexAutoResume.exe'" -Property Name,ProcessId,ExecutablePath -ErrorAction $onError)
    foreach ($process in $all) {
        $exe = $process.ExecutablePath
        if ($RequireAnswer -and [string]::IsNullOrWhiteSpace($exe)) { throw 'The watcher could not be confirmed stopped, so nothing was removed.' }
        if ([string]::IsNullOrWhiteSpace($exe)) { continue }
        if ([string]$process.Name -ieq 'CodexAutoResume.exe') {
            if (Test-PathInside $exe (Join-Path $AppDir 'bin')) { $found += $process }
            continue
        }
        if ($HostOnly) { continue }
        if (-not (Test-PathInside $exe $RunDir) -and -not (Test-PathInside $exe $ChosenRuntimes)) { continue }
        # The installed interpreter may be the watcher. Only the installed engine can confirm that.
        $found += $process
    }
    if ($Watching -and $found.Count -and -not ($found | Where-Object { $_.Name -ieq 'CodexAutoResume.exe' }) -and
        (Invoke-InstalledEngine @('watcher-running')) -ne 0) { return ,@() }
    # Always return one array, including when empty.
    return ,$found
}

function Get-DashboardPage {
    param($window)
    if (Get-Variable Uninstall -ValueOnly -ErrorAction SilentlyContinue) { return '' }
    $exe = $window.ExecutablePath
    if ($exe -ine (Join-Path $OwnedHome 'CodexAutoResumeSettings.exe')) { return '' }
    try {
        $live = Get-Process -Id $window.ProcessId -ErrorAction Stop
        try {
            $handle = $live.MainWindowHandle
            if ($live.Path -ine $exe -or $handle -eq [IntPtr]::Zero) { return '' }
            # Dashboard.cs NavAccessible exposes Selected. PageOrder is independent of the display language.
            Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes -ErrorAction Stop
            if (-not $live.Responding) { return '' }
            $root = [Windows.Automation.AutomationElement]::FromHandle($handle)
            if ($root.Current.ProcessId -ne $window.ProcessId) { return '' }
            $type = [Windows.Automation.AutomationElement]::ControlTypeProperty
            $tabs = $root.FindAll('Descendants', [Windows.Automation.PropertyCondition]::new($type, [Windows.Automation.ControlType]::Tab))
            foreach ($tab in $tabs) {
                $items = $tab.FindAll('Children', [Windows.Automation.PropertyCondition]::new($type, [Windows.Automation.ControlType]::TabItem))
                if ($items.Count -ne 6) { continue }
                $selected = [Windows.Automation.SelectionItemPattern]::IsSelectedProperty
                $index = @(0..5 | Where-Object { $items[$_].GetCurrentPropertyValue($selected) -eq $true })
                if ($index.Count -eq 1) { return @('overview','pending','history','statistics','diagnostics','settings')[$index[0]] }
            }
            return ''
        } finally { $live.Dispose() }
    } catch { return '' }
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
    # Ask each window to write its reopen record or report unsaved edits. Only silent windows get WM_CLOSE.
    # Keep pages only for those that actually exited, including when the update rolls back.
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
            $page = Get-DashboardPage $process
            if (Close-DashboardWindow $process.ProcessId) {
                $fallback += @{ Id = [int]$process.ProcessId; Page = $page }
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
    # Wait for tools holding the installation. Uninstall stops the host, launchers and their children itself.
    param([int]$Seconds = 10)
    $roots = @($OwnedHome, $InstallHome) | Where-Object { $_ } | Select-Object -Unique
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ($true) {
        $all = @(Get-CimInstance Win32_Process -Property Name,ProcessId,ParentProcessId,ExecutablePath -ErrorAction SilentlyContinue)
        # Each list taken whole first: the two hand back one array (their leading comma).
        $watchers = Get-OwnedWatcherProcess -HostOnly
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
            if ([int]$process.ProcessId -eq $PID -or $spared -contains [int]$process.ProcessId) { continue }
            if ([string]::IsNullOrWhiteSpace($exe)) {
                if ($process.Name -in 'python.exe','pythonw.exe','CodexAutoResume.exe') { $held += $process }
                continue
            }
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
    # Bound each request. End only the process this call started.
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
        $p = Start-Process -FilePath $Exe -ArgumentList $line -NoNewWindow -PassThru `
             -RedirectStandardOutput $out -RedirectStandardError $err
        # The handle taken now, so the exit code can still be read once it has ended.
        $null = $p.Handle
        if (-not $p.WaitForExit($TimeoutSeconds * 1000)) {
            try { $p.Kill() } catch { }
            $null = $p.WaitForExit(10000)
            return @{ Code = $null; TimedOut = $true; Out = $null; Err = $null }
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
        # The ordinary caller supplies no argument: the core the uninstall verified the installation with.
        if (-not $PSBoundParameters.ContainsKey('RuntimeCore')) {
            $RuntimeCore = $verifier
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
    # Only a valid array can establish absence. Timeout has its own removal policy.
    param([string]$Exe, [string]$Plugin, [string]$Marketplace)
    $script:CodexTimedOut = $false
    $script:CodexWaitSeconds = $CodexListSeconds
    try {
        $result = Invoke-Codex $Exe @('plugin', 'list', '--json', '--marketplace', $Marketplace)
        # An older Codex does not know --marketplace and says so at once (exit code 2): it is asked for the whole list.
        if (-not $result['TimedOut'] -and $result.Code -eq 2) { $result = Invoke-Codex $Exe @('plugin', 'list', '--json') }
    } finally { $script:CodexWaitSeconds = 0 }
    # A missing key means no timeout. Indexing also works under the bootstrap's Set-StrictMode 2.0.
    if ($result['TimedOut']) { $script:CodexTimedOut = $true; return $null }
    if ($result.Code -ne 0 -or [string]::IsNullOrWhiteSpace($result.Out)) { return $null }
    try { $parsed = $result.Out | ConvertFrom-Json } catch { return $null }
    if ($null -eq $parsed -or -not $parsed.PSObject.Properties.Match('installed').Count -or
        $parsed.installed -isnot [array]) { return $null }
    $path = ''
    foreach ($entry in $parsed.installed) {
        if ($null -eq $entry -or -not $entry.PSObject.Properties.Match('name').Count -or
            $entry.name -isnot [string] -or [string]::IsNullOrWhiteSpace($entry.name)) { return $null }
        if ($entry.name -ne $Plugin) { continue }
        if (-not $entry.PSObject.Properties.Match('marketplaceName').Count -or
            $entry.marketplaceName -isnot [string] -or [string]::IsNullOrWhiteSpace($entry.marketplaceName)) { return $null }
        if ($entry.marketplaceName -ne $Marketplace) { continue }
        if ($path -or -not $entry.PSObject.Properties.Match('source').Count -or -not $entry.source -or
            -not $entry.source.PSObject.Properties.Match('path').Count -or $entry.source.path -isnot [string] -or
            $entry.source.path -notmatch '\A(?:[a-z]:[\\/]|[\\/]{2}[^\\/]+[\\/][^\\/]+)') { return $null }
        $path = $entry.source.path
    }
    return $path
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
        kept uninstaller. Check the program and the positions of the arguments in both forms:
        PowerShell's `-File "<root>\uninstall\install.ps1"`, and since v0.6.16 the installation's own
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
            $location = Resolve-Canonical $entry.InstallLocation
            $here = $location -and $location -eq (Resolve-Canonical $Root)
            $runs = $false
            # The command's words as Windows reads them: a quoted one whole, any other up to a space. The first is
            # the program it starts, and is never the script.
            $words = @([regex]::Matches([string]$entry.UninstallString, '"([^"]*)"|(\S+)') |
                       ForEach-Object { if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value } })
            if ($words.Count -eq 3 -and $words[1] -eq '--uninstall') {
                $window = Resolve-Canonical (Join-Path $Root 'CodexAutoResumeSettings.exe')
                $runs = $window -and $kept -and (Resolve-Canonical $words[0]) -eq $window -and
                        (Resolve-Canonical $words[2]) -eq $kept
            } elseif ($words.Count -ge 3) {
                $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
                $program = $words[0] -eq 'powershell.exe' -or $words[0] -eq $shell
                $runs = $program -and $kept -and (
                    ($words.Count -eq 3 -and $words[1] -eq '-File' -and (Resolve-Canonical $words[2]) -eq $kept) -or
                    ($words.Count -in @(5, 8) -and $words[-1] -eq '-Uninstall' -and
                     ($words[1..($words.Count - 3)] -join ' ') -in @('-NoLogo -File', '-NoLogo -NoProfile -ExecutionPolicy Bypass -File') -and
                     (Resolve-Canonical $words[-2]) -eq $kept))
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

function Remove-PurgeRemainder {
    param($Item, [switch]$Staged)
    if ($Staged) {
        # A staged account tree need not have a marker. Inspect each child before
        # descending and remove directories only once empty, never recursively.
        $path = $Item.FullName
        try {
            $attributes = [IO.File]::GetAttributes($path)
            if (($attributes -band [IO.FileAttributes]::ReparsePoint) -or
                -not (Test-PathInside $path $OwnedHome)) { return $false }
            if ($attributes -band [IO.FileAttributes]::Directory) {
                foreach ($child in @(Get-ChildItem -LiteralPath $path -Force -ErrorAction Stop)) {
                    if (-not (Remove-PurgeRemainder $child -Staged)) { return $false }
                }
                [IO.Directory]::Delete($path)
            } else {
                [IO.File]::Delete($path)
            }
        } catch { return $false }
        return $true
    }
    $dir = $Item.FullName; $marker = Join-Path $dir $OwnerMarker
    if (-not $Item.PSIsContainer -or -not (Test-PathInside $dir $OwnedHome) -or -not (Test-OrdinaryFile $marker)) { return $true }
    $temporary = { param($file)
        $file -cmatch '^([1-9][0-9]{0,9})-(0|[1-9][0-9]{0,19})(?:-(0|[1-9][0-9]{0,19}))?\.tmp\z' -and
            [long]$Matches[1] -le [uint32]::MaxValue -and [decimal]$Matches[2] -le [decimal][uint64]::MaxValue -and [decimal]$Matches[3] -le [decimal][uint64]::MaxValue
    }
    foreach ($child in @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction Stop)) {
        $name = $child.Name
        $known = $Item.Name -eq 'logs' -and $name -cmatch '^((auto-resume|errors|numbers)\.log(\.\d+)?|launcher\.log|codex-start\.log|unsupervised\.txt)\z'
        if ($Item.Name -eq 'config' -and -not $child.LinkType) {
            if ($child.PSIsContainer) {
                if ($name -cne 'usage-checks' -or -not (Test-PathInside $child.FullName $dir)) { continue }
                try {
                    Get-ChildItem -LiteralPath $child.FullName -Force -File -ErrorAction Stop | ForEach-Object {
                        if (-not $_.LinkType -and ($_.Name -cmatch '^([a-f0-9]{64}|early)(\.lock)?\z' -or (& $temporary $_.Name))) {
                            [IO.File]::Delete($_.FullName)
                        }
                    }
                    $left = Get-ChildItem -LiteralPath $child.FullName -Force -ErrorAction Stop | Select-Object -First 1
                    if (-not $left) { [IO.Directory]::Delete($child.FullName) }
                } catch { return $false }
                continue
            }
            $known = $name -cmatch '^(state|usage-answers)\.sqlite(-journal|-wal|-shm)?\z' -or
                $name -cmatch '^((default-home|homes-lost|edition-left|sign-in-left)\.txt|dashboard-place\.(txt|tmp))\z' -or
                ($name -cmatch '^\.state-(.+\.tmp)(-journal)?\z' -and (& $temporary $Matches[1])) -or
                $name -cmatch '^(\.state-new\.lock|state\.sqlite-mj[0-9a-fA-F]+|state\.sqlite\.restoring|once-words-[0-9a-f]{64}\.spent)\z' -or
                $name -cmatch '^(settings|compatibility|compat-cache|failure-seen|status|power-action|split-chains|once-words|codex-layout|selfcheck|compat-advanced(\.download)?|strings-cache|advanced-words-cache)\.json\z' -or
                ($name -ceq 'compatibility.json.unavailable' -and $child.Length -eq 0) -or
                $name -cmatch '^(failure-seen|power-action|once-words)\.[a-z0-9_]{8}\.tmp\z' -or
                $name -cmatch '^(settings|compatibility|compat-cache|status|selfcheck)\.[a-z0-9_]{8}\.json\.tmp\z'
            if ($name -cmatch '^state\.v[1-6]-backup-([0-9]{8}T[0-9]{6}Z)\.sqlite\z' -or
                $name -cmatch '^settings\.unreadable-([0-9]{8}T[0-9]{6}Z)(-[1-9][0-9]?)?\.json\z') {
                $stamp = [datetime]::MinValue
                $known = [datetime]::TryParseExact($Matches[1], 'yyyyMMddTHHmmssZ', [Globalization.CultureInfo]::InvariantCulture,
                                                   [Globalization.DateTimeStyles]::None, [ref]$stamp)
            } elseif ($name -cmatch '^(?:homes-lost|default-home|edition-left|split-chains|codex-layout|power-action|strings-cache|advanced-words-cache)\.([1-9][0-9]{0,9})\.tmp\z' -or
                      $name -cmatch '^(?:reopen-after-update|update-unsaved)-([1-9][0-9]{0,9})\.txt\z') {
                $known = $known -or [long]$Matches[1] -le [uint32]::MaxValue
            } elseif ($name -cmatch '^(?:compatibility|compat-cache|selfcheck)\.([1-9][0-9]{1,29})\.json\.tmp\z') {
                # A decimal process id immediately followed by a decimal u64 counter.
                $digits = $Matches[1]
                for ($n = 1; -not $known -and $n -le 10 -and $n -lt $digits.Length; $n++) {
                    $tail = $digits.Substring($n)
                    $known = [long]$digits.Substring(0,$n) -le [uint32]::MaxValue -and $tail -cmatch '^(0|[1-9][0-9]{0,19})\z' -and
                             [decimal]$tail -le [decimal][uint64]::MaxValue
                }
            }
        }
        if (-not $known -or $child.LinkType -or $child.PSIsContainer) { continue }
        try { [IO.File]::Delete($child.FullName) } catch { return $false }
    }
    if (@(Get-ChildItem -LiteralPath $dir -Force -ErrorAction Stop).Count -gt 1) { return $true }
    try { [IO.File]::Delete($marker); [IO.Directory]::Delete($dir) } catch { return $false }
    return $true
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
    if (-not $Local -or $Local -notmatch '^(?:[a-z]:[\\/]|\\\\[^\\]+\\[^\\]+)') { return }
    $top = Join-Path $Local 'codex-auto-resume'
    $folder = Join-Path $top 'homes'
    $topItem = Get-Item -LiteralPath $top -Force -ErrorAction SilentlyContinue
    if (-not $topItem -or -not $topItem.PSIsContainer) { return }
    if (($topItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) { Step ('Left ' + $top + ': it is a link, not followed.'); return }
    $held = 0
    $folderItem = Get-Item -LiteralPath $folder -Force -ErrorAction SilentlyContinue
    if ($folderItem -and $folderItem.PSIsContainer -and ($folderItem.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        Step ('Left ' + $folder + ': it is a link, not followed.')
        return
    }
    if ($folderItem -and $folderItem.PSIsContainer) {
        foreach ($file in @(Get-ChildItem -LiteralPath $folder -File -Force -ErrorAction SilentlyContinue)) {
            if ($file.LinkType -or $file.Name -notmatch '^([0-9a-f]{64}|id-[0-9a-f]{8}-[0-9a-f]{16})\.lock$') { continue }
            if ($file.Length -ne 0 -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
            try {
                # Deny readers and writers through deletion. A watcher already holding it refuses this open.
                $stream = [IO.File]::Open($file.FullName, 'Open', 'Read', 'Delete')
                try { if ($stream.Length -eq 0) { [IO.File]::Delete($file.FullName) } }
                finally { $stream.Dispose() }
            } catch { $held++ }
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

# The proof that a folder is ours (car-config paths.rs OWNER_MARKER), and the note that an uninstall got as far as its
# program files: from then on nothing is left to ask the core, which goes with them.
$OwnerMarker = '.owned-by-codex-auto-resume'
$RemovalNote = '.codex-auto-resume-removing'
# What the setup program keeps of an installation that is not finished (car-deploy records/phase.rs PHASE).
$DeployRecord = '.codex-auto-resume-deploy'

function Test-OrdinaryFile {
    # Synced files can have a reparse attribute without being links.
    param([string]$Path)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    return [bool]($item -and -not $item.PSIsContainer -and -not $item.LinkType)
}

function Write-RemovalFile {
    # $Name at the root, unless it is there. Whether it is there afterwards. -Replace: with this text, whatever it said.
    param([string]$Name, [string]$Text, [switch]$Replace)
    $path = Join-Path $OwnedHome $Name
    $mode = 'CreateNew'
    if (Test-OrdinaryFile $path) {
        if (-not $Replace) { return $true }
        $mode = 'Open'
    }
    try {
        $stream = [IO.File]::Open($path, $mode, 'Write', 'None')
        try {
            $bytes = [Text.Encoding]::ASCII.GetBytes($Text + "`r`n")
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.SetLength($bytes.Length)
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
            $head = New-Object byte[] 72
            $read = $stream.Read($head, 0, 72)
            if ($read -lt 64) { return $null }
            if ([IO.Path]::GetFileName($Path) -clike 'state.v6-backup-*') {
                # Only the folder writer's 6, readable from 5. Reject a partial VACUUM INTO.
                $size = 256 * $head[16] + $head[17]
                if ($size -eq 1) { $size = 65536 }
                $pages = 16777216 * [int64]$head[28] + 65536 * $head[29] + 256 * $head[30] + $head[31]
                if ($read -ne 72 -or ($head[60..63] -join '.') -cne '0.0.0.6' -or
                    ($head[68..71] -join '.') -cne '67.65.6.5' -or $pages * $size -ne $stream.Length) { return $null }
            }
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
    # Restore only this pick's untouched conversion. Keep a transient failure retryable.
    param([string]$Root, [string]$Installed, [switch]$WasRunning)
    $path = Join-Path $Root $PickRecord
    if (-not $Installed -or -not (Test-OrdinaryFile $path)) { return }
    $text = [IO.File]::ReadAllText($path)
    try { $record = $text | ConvertFrom-Json | Select-Object -Property installed, before, change, stopped, form } catch { return }
    if (-not $record -or [string]$record.installed -cne $Installed) { return }
    if ($WasRunning) { return ($record.stopped -is [bool] -and -not $record.stopped -and $record.before -is [array]) }
    $config = Join-Path $Root 'config'
    $state = Join-Path $config 'state.sqlite'
    $known = @($record.before | Where-Object { $_ })
    $copy = @(Get-ChildItem -LiteralPath $config -File -Filter 'state.v*-backup-*.sqlite' -ErrorAction SilentlyContinue |
              Where-Object { $_.Name -cmatch '^state\.v[3456]-backup-[0-9]{8}T[0-9]{6}Z\.sqlite\z' -and
                             -not $_.LinkType -and
                             $known -cnotcontains ($_.Name + '|' + $_.LastWriteTimeUtc.Ticks + '|' + $_.Length) } |
              Sort-Object -Property Name -Descending) | Select-Object -First 1
    $form = Get-StateForm $state
    if ($record.form -eq 6 -and $form -ne 6 -and (-not $copy -or $copy.Name -cnotlike 'state.v6-*')) {
        throw 'the state changed or could not be checked'
    }
    if (-not $copy) { return }
    $original = Get-StateForm $copy.FullName
    $warning = 'The recovery history stays as "Install another version..." left it; its copy is ' + $copy.FullName
    if ($null -eq $form -or $null -eq $original) { throw $warning }
    if ($form -ge $original) { return }
    $writing = $state + '.restoring'
    # More than once: a virus scan holds a file that was just written for a moment.
    for ($try = 1; $try -le 5; $try++) {
        $guard = $null
        try {
            # The single commit Save-PickRecord allowed, with writers excluded until Replace.
            $guard = [IO.File]::Open($state, 'Open', 'Read', 'Read, Delete')
            $current = Get-StateForm $state -Change
            if ($null -eq $record.change) { Warn $warning; return }
            if ($null -eq $current -or [IO.File]::Exists($state + '-journal') -or [IO.File]::Exists($state + '-wal')) { throw $warning }
            if ($current -ne $record.change) { Warn $warning; return }
            [IO.File]::Copy($copy.FullName, $writing, $true)
            [IO.File]::Replace($writing, $state, [System.Management.Automation.Language.NullString]::Value)
            Ok 'The recovery history was put back as it was before "Install another version..." was interrupted'
            return
        } catch { Start-Sleep -Milliseconds 300 }
        finally { if ($guard) { $guard.Dispose() } }
    }
    Remove-Item -LiteralPath $writing -Force -ErrorAction SilentlyContinue
    throw $warning
}

# The record of the "Run at Windows sign-in" choice an uninstall that keeps the data leaves beside edition-left.txt
# (v0.6.27-beta.4, the maintainer's decision 7 of 2026-12-10; gui/InstallerFlow.cs SignInLeftFile and SignInLeftAt read it).
$SignInLeftName = 'sign-in-left.txt'

function Save-SignInLeft {
    # An uninstall that keeps data saves the sign-in choice for reinstall in config\sign-in-left.txt.
    # Both engines name our Run value on the removed: line. Without that line or a writable, verified
    # config folder there is no record and the switch starts on as before.
    param([string[]]$Said, [string]$Config)
    $lines = @($Said | ForEach-Object { ([string]$_).Trim() })
    $removed = @($lines | Where-Object { $_.StartsWith('removed: ') })
    if ($removed.Count -eq 0) { return }
    $folder = Get-Item -LiteralPath $Config -Force -ErrorAction SilentlyContinue
    if (-not $folder -or -not $folder.PSIsContainer -or $folder.LinkType) { return }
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

Write-Title

if ($Uninstall) {
    # Nothing is deleted until the locked installation matches the confirmation, including the purge answer.
    if ($env:CODEX_AR_REMOVE_CONFIRM) {
        $rootStamp = (Get-Item -LiteralPath $InstallHome -Force -ErrorAction Stop).CreationTimeUtc.ToFileTimeUtc()
        $stamp = 0; $kind = ''
        if (Test-Path -LiteralPath $AppDir -PathType Container -ErrorAction Stop) {
            $stamp = (Get-Item -LiteralPath $AppDir -Force -ErrorAction Stop).CreationTimeUtc.ToFileTimeUtc()
            $kind = Get-Edition -Src (Join-Path $AppDir 'src')
        }
        $accounts = Join-Path $InstallHome 'accounts'
        $saved = (Test-Path -LiteralPath $accounts -PathType Container -ErrorAction Stop) -and
            -not (Get-Item -LiteralPath $accounts -Force -ErrorAction Stop).LinkType -and
            @(Get-ChildItem -LiteralPath $accounts -File -Force -ErrorAction Stop | Where-Object {
                $_.Extension -ieq '.dat' -and $_.LinkType -notin 'SymbolicLink','Junction'
            } | Select-Object -First 1).Count -gt 0
        $current = @($rootStamp,$stamp,$kind,[string](Get-AppVersion -Root $AppDir),[int]$saved,[int][bool]$Purge) -join '|'
        $proof = $env:CODEX_AR_REMOVE_CONFIRM -split '\|',2
        if ($proof.Count -ne 2 -or $proof[0] -cnotmatch '^\d+-\d+-\d+$' -or $proof[1] -cne $current) {
            Fail 'The installation changed while this version was being prepared.'
            exit 1
        }
    }
    # Verify ownership using the payload core or, for a kept script, the installed core.
    $verifier = $PayloadCore
    if (-not (Test-Path -LiteralPath $verifier -PathType Leaf)) { $verifier = $Core }
    if (-not (Test-Path -LiteralPath $verifier -PathType Leaf) -and
        -not (Test-Path -LiteralPath (Join-Path $InstallHome $RemovalNote))) {
        # An update that was cut off has moved the program folder away. The version that was installed is whole in there.
        $moved = @(Get-ChildItem -LiteralPath $InstallHome -Filter 'app.old-*' -Directory -Force -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match '^app\.old-[0-9]{14}\z' -and -not $_.LinkType } |
            ForEach-Object { Join-Path $_.FullName 'bin\codex-auto-resume.exe' } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Sort-Object)
        if ($moved.Count -gt 0) { $verifier = $moved[-1] }
    }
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
        if (@($verify)[0] -ceq 'changed') { Fail 'The installation changed while this version was being prepared.'; exit 1 }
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
    if ($finishing) {
        # A previous uninstall stopped its watcher. Its note cannot vouch for a later start.
        try { $stopped = (Get-OwnedWatcherProcess -RequireAnswer).Count -eq 0 }
        catch { $stopped = $false }
        if (-not $stopped) {
            Fail 'The watcher could not be confirmed stopped, so nothing was removed.'
            exit 1
        }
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
    if ($finishing) {
        Step 'Finishing an uninstall that was interrupted'
    } elseif (Test-Path -LiteralPath $verifier -PathType Leaf) {
        Step 'Removing the watcher, autostart, notification identity and Start Menu entry'
        # Only an explicit purge may discard pending recoveries.
        $setupArgs = @('uninstall')
        if ($Purge) {
            $setupArgs += '--purge'
            # Older engines remove even surviving folders' markers. Remember the original directories.
            $marked = @{}
            foreach ($name in 'config','logs') {
                $dir = Get-Item -LiteralPath (Join-Path $OwnedHome $name) -Force -ErrorAction SilentlyContinue
                if ($dir -and $dir.PSIsContainer -and -not $dir.LinkType -and
                    (Test-PathInside $dir.FullName $OwnedHome) -and (Test-OrdinaryFile (Join-Path $dir.FullName $OwnerMarker))) {
                    $marked[$name] = $dir.CreationTimeUtc
                }
            }
            # An earlier removal that kept the data did not finish: what is asked for now is what an installation after
            # this one goes by, however far this one gets.
            if (Test-OrdinaryFile (Join-Path $OwnedHome $RemovalNote)) { $null = Write-RemovalFile $RemovalNote 'purge' -Replace }
        }
        # The exit code matters. That step fails closed when the watcher is still
        # running or its state cannot be verified, and throwing the code away meant
        # deleting the engine and the interpreter out from under a live watcher and
        # then printing "Removed." over the top of its refusal.
        # The engine is asked to leave the entry in Add or remove programs for the end of this branch.
        $env:CODEX_AUTO_RESUME_KEEP_ENTRY = '1'
        try {
            # A cut-off move can leave both installed trees under aside names.
            # Then the core that answered above is asked: the archive's, or the one that was moved.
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
            if ($script:SetupLines -contains 'The installed runtime was kept so this uninstall can be retried.') { exit 1 }
            Fail 'The watcher could not be stopped, so nothing was removed.'
            Write-Host '       Close the ChatGPT/Codex app, wait a moment, and run this again.'
            exit 1
        }
        if ($Purge) {
            foreach ($name in $marked.Keys) {
                $dir = Get-Item -LiteralPath (Join-Path $OwnedHome $name) -Force -ErrorAction SilentlyContinue
                if (-not $dir) { continue }
                if (-not $dir.PSIsContainer -or $dir.LinkType -or $dir.CreationTimeUtc -ne $marked[$name] -or
                    -not (Test-PathInside $dir.FullName $OwnedHome) -or
                    -not (Write-RemovalFile (Join-Path $name $OwnerMarker) 'Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.')) {
                    Fail 'Some settings or recovery history could not be removed:'
                    Write-Host ('       ' + $dir.FullName)
                    exit 1
                }
            }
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
    if (-not (Write-RemovalFile $RemovalNote $removal -Replace:$Purge)) {
        Fail 'The uninstall could not be recorded. Run this uninstaller again.'
        exit 1
    }
    # What an installation that was cut off had still to do is not to be gone on with: the note above says what happens now.
    foreach ($file in @($DeployRecord, ($DeployRecord + '.writing'))) {
        if (Test-OrdinaryFile (Join-Path $OwnedHome $file)) { $null = Remove-OwnedItem (Join-Path $OwnedHome $file) }
    }
    if (-not $Purge) {
        try { Restore-PickedState -Root $OwnedHome -Installed (Get-AppVersion -Root $AppDir) }
        catch { Fail $_.Exception.Message; exit 1 }
    }
    $unfinished = Join-Path $OwnedHome '.codex-auto-resume-installing'
    if (Test-OrdinaryFile $unfinished) { [IO.File]::Delete($unfinished) }
    try { [IO.File]::Delete($unfinished + '.choice') } catch { }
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
            # What v0.6.26 would leave alone on timeout may belong to another installation.
            Warn ('Codex did not answer within ' + [int]($CodexListSeconds / 60) + ' minutes, so setup could not check the plugin.')
            Write-Host '       When Codex answers again, check both sources. Only if the plugin shown belongs to this installation, run:'
            Write-Host ('       codex plugin remove ' + $PluginName + '@' + $MarketplaceName)
            Write-Host '       Only if the marketplace also belongs to this installation, run:'
            Write-Host ('       codex plugin marketplace remove ' + $MarketplaceName)
        } elseif ($null -eq $pluginSource) {
            Fail 'Could not tell where the installed Codex plugin came from; leaving it alone.'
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

        if ($script:Failed -and -not $script:CodexTimedOut) {
            Write-Host 'The installed runtime was kept so this uninstall can be retried.'
            exit 1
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
            if (-not (Remove-PurgeRemainder $item)) { $kept += $dir }
        }
        # An interrupted account change can leave the sealed sign-ins under
        # their transaction name, with an approval file beside them.
        foreach ($item in @(Get-ChildItem -LiteralPath $OwnedHome -Force -ErrorAction Stop)) {
            if ($item.Name -cmatch '\A\.accounts-[0-9a-f]{32}\z') {
                if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                    $kept += $item.FullName
                    $linkedKept = $true
                } elseif ($item.PSIsContainer -and -not (Remove-PurgeRemainder $item -Staged)) {
                    $kept += $item.FullName
                }
            } elseif ($item.Name -cmatch '\A\.accounts-[0-9a-f]{32}\.approved\z' -and
                      -not $item.PSIsContainer -and -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                if (-not (Remove-PurgeRemainder $item -Staged)) { $kept += $item.FullName }
            }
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
        if ($stale.Name -notmatch '^(app|runtime|CodexAutoResumeSettings\.exe|codex-auto-resume\.ico)\.old-[0-9]{14}(-new)?\z' -and
            -not ($stale.PSIsContainer -and $stale.Name -match '^(app|runtime)\.old-[0-9]{14}\.sweep\z')) { continue }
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
