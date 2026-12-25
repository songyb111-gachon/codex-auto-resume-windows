<#
    Compile the settings window the product ships.

    .NET Framework 4.8 ships with every supported version of Windows, so the release
    carries no extra runtime for it and there is nothing to install to build it. csc.exe
    lives beside the framework itself.

    Every compiler argument is built as a complete string before the call. In argument
    mode PowerShell does not evaluate a parenthesised expression that is glued to a
    literal prefix - `/win32icon:(Join-Path ...)` is passed through verbatim, and csc
    then reports "Illegal characters in path".

    -Edition advanced builds the advanced edition's settings window instead, into
    build\advanced\ beside the standard one: the same sources, then the ones
    src\advanced\gui\window.sources lists. The standard build never reads that file.

    v0.6.27: the C# MCP launcher this script also built is car-bin's Rust one now, built
    by cargo with the core it starts (D18). This script compiles no launcher: the standard run
    places cargo's, from the standard workspace's release build (the file the archive ships,
    built first as scripts/build/rust_release.py --build builds it when the workspace has none yet),
    beside the window as v0.6.26's build left its own. -RustWorkspace names the workspace;
    by default it is the tree's rust\ folder, or, for a scratch root that holds only what the
    window is built from (the build tests copy one), the rust\ folder of the tree the build is
    started from. With no workspace at all no launcher is placed, and the archive builds,
    which require one, say so.
#>
[CmdletBinding()]
param(
    [string]$Root,
    [string]$Out,
    [ValidateSet('standard', 'advanced')]
    [string]$Edition = 'standard',
    [string]$RustWorkspace
)

$ErrorActionPreference = 'Stop'

# Resolved here rather than as parameter defaults. $PSScriptRoot is empty while defaults
# are bound and only populated once the body starts, so `Split-Path -Parent $PSScriptRoot`
# as a default throws under `powershell -File scripts/build/make_gui.ps1` - which is exactly how
# CONTRIBUTING.md tells a contributor to run this. Invoked as a command it happened to
# work, and the release workflow invokes it as a command, so the only broken route was
# the documented one.
if (-not $Root) { $Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot) }
if (-not $Out) {
    $Out = Join-Path $Root 'build'
    # Each edition's window has a directory of its own, so building one never replaces the
    # other (scripts/build/make_release.py takes each from its own).
    if ($Edition -eq 'advanced') { $Out = Join-Path $Out 'advanced' }
}

$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path -LiteralPath $csc)) { throw 'The in-box C# compiler was not found.' }
# Recorded because reproducing a release needs the same compiler build: two builds of
# the in-box csc can emit different IL for the same source.
$cscVersion = (Get-Item -LiteralPath $csc).VersionInfo.FileVersion
Write-Host ('compiler ' + $csc + ' ' + $cscVersion)

# The release build needs Python anyway (make_release.py); this needs it to make the
# executables reproducible.
$python = (Get-Command python -ErrorAction SilentlyContinue).Source
if (-not $python) { throw 'Python is needed to make the build reproducible (scripts/build/normalize_pe.py).' }
$normalizer = Join-Path $Root 'scripts\build\normalize_pe.py'
# Every executable is stamped beside itself with the version and a digest of what it was built from
# (scripts/build/gui_stamp.py), and scripts/build/make_release.py refuses to pack one whose stamp is not this tree's.
$stamper = Join-Path $Root 'scripts\build\gui_stamp.py'

# A version resource, generated from the manifest. Without one the executables said
# 0.0.0.0 with no product or publisher in Explorer's Properties and in SmartScreen and
# Smart App Control prompts - the places a person looks to decide whether to trust a file.
# The in-box compiler builds the Win32 version resource from these attributes, and the
# text is a pure function of the manifest, so the build stays reproducible.
$pluginManifest = Get-Content -LiteralPath (Join-Path $Root '.codex-plugin\plugin.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$pluginManifest.version
# The rule every check of this product's version applies (tests/test_version_rule.py): ASCII
# digits, one of the two words in lower case, a number from 2 to 999 after it if any, and nothing
# after that - \z, because .NET's $ also matches before a final line break.
if ($version -cnotmatch '^([0-9]+\.[0-9]+\.[0-9]+)(-(alpha|beta)(\.([2-9]|[1-9][0-9]{1,2}))?)?\z') { throw ('plugin.json version is not MAJOR.MINOR.PATCH, optionally -alpha or -beta, optionally .2 to .999: ' + $version) }
# A version resource holds numbers only - MAJOR.MINOR.PATCH.0 for every build of a version; a
# pre-release keeps its full name, number and all, in the informational version.
$numericVersion = $Matches[1]
$publisher = [string]$pluginManifest.author.name
$product = [string]$pluginManifest.interface.displayName
function Get-VersionInfoSource([string]$Description) {
    # Values are escaped for a C# string literal; the manifest is ours, but a quote in a
    # display name must not become a compile error, let alone code.
    function Lit([string]$s) { '"' + ($s -replace '\\', '\\' -replace '"', '\"') + '"' }
    @(
        '// Generated by scripts/build/make_gui.ps1 from .codex-plugin/plugin.json. Do not edit.',
        'using System.Reflection;',
        ('[assembly: AssemblyTitle(' + (Lit $Description) + ')]'),
        ('[assembly: AssemblyDescription(' + (Lit $Description) + ')]'),
        ('[assembly: AssemblyProduct(' + (Lit $product) + ')]'),
        ('[assembly: AssemblyCompany(' + (Lit $publisher) + ')]'),
        ('[assembly: AssemblyCopyright(' + (Lit ('Copyright (c) ' + $publisher + '. MIT License.')) + ')]'),
        ('[assembly: AssemblyVersion("' + $numericVersion + '.0")]'),
        ('[assembly: AssemblyFileVersion("' + $numericVersion + '.0")]'),
        ('[assembly: AssemblyInformationalVersion("' + $version + '")]')
    ) -join "`r`n"
}

New-Item -ItemType Directory -Force $Out | Out-Null

$icon     = Join-Path $Root 'assets\codex-auto-resume.ico'
$manifest = Join-Path $Root 'src\gui\app.manifest'
# Both are fixed files of the repository. Without the icon every executable compiles with none, and
# without the manifest the window is not per-monitor DPI aware (blurry at 150%), and either one would
# still build, normalise and reproduce: so a missing one stops the build here.
foreach ($required in @($icon, $manifest)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw ($required + ' is missing; the executables are not built without it.')
    }
}

function Build {
    param(
        [string]$Name,
        [string[]]$Sources,
        [string]$Target,
        [string[]]$References,
        [string]$Description,
        [string]$Kind,
        [switch]$WithManifest,
        [string]$ManifestPath
    )
    $exe = Join-Path $Out $Name
    # A stamp from an earlier build never stands beside an executable that is being replaced: if
    # this build stops half way, the executable has no stamp and is not packed.
    Remove-Item -LiteralPath ($exe + '.stamp') -Force -ErrorAction SilentlyContinue
    $versionInfo = Join-Path $Out ($Name + '.VersionInfo.cs')
    [IO.File]::WriteAllText($versionInfo, (Get-VersionInfoSource $Description), (New-Object Text.UTF8Encoding $false))
    $Sources = @($Sources) + @($versionInfo)
    $arguments = @('/nologo', ('/target:' + $Target), '/platform:x64', '/optimize+',
                   ('/out:' + $exe))
    foreach ($reference in $References) { $arguments += ('/reference:' + $reference) }
    $arguments += ('/win32icon:' + $icon)
    # Only the window declares per-monitor DPI awareness; the host has its own manifest, which declares none.
    if ($WithManifest) {
        $chosen = $manifest
        if ($ManifestPath) { $chosen = $ManifestPath }
        $arguments += ('/win32manifest:' + $chosen)
    }
    $arguments += $Sources
    & $csc @arguments
    if ($LASTEXITCODE -ne 0) { throw ($Name + ' failed to compile.') }
    # The in-box compiler has no /deterministic: every build stamps the wall-clock second
    # into the PE header and a fresh random GUID into the module's metadata, and nothing
    # else varies. normalize_pe.py fixes both after the fact, so the same source always
    # produces the same bytes and anyone can rebuild a release and compare digests.
    & $python $normalizer $exe | Out-Null
    if ($LASTEXITCODE -ne 0) { throw ($Name + ' could not be made reproducible.') }
    & $python -B $stamper write --root $Root --edition $Edition --kind $Kind $exe
    if ($LASTEXITCODE -ne 0) { throw ($Name + ' could not be stamped.') }
    # .NET rather than Get-FileHash. This script is run three ways - by a contributor in
    # an ordinary Windows PowerShell session, by the release workflow under pwsh 7, and by
    # `tests/test_reproducible.py` - and in the third the runner's own PSModulePath leaves
    # Windows PowerShell without Get-FileHash while every other cmdlet here still resolves.
    # The digest is a line of output; it is not worth a dependency on module autoloading.
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $stream = [IO.File]::OpenRead((Resolve-Path -LiteralPath $exe))
        try { $digest = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '').ToLower() }
        finally { $stream.Dispose() }
    } finally { $sha.Dispose() }
    Write-Host ('built ' + $exe + ' (' + (Get-Item -LiteralPath $exe).Length + ' bytes, sha256 ' + $digest + ')')
}

# The compile list is src/gui/window.sources, and only there. It used to be written out here and
# in sixteen tests, so a file added to the window was a file added seventeen times - and a
# test that missed the edit went on compiling a window that was not the one being shipped,
# while passing. The order is in that file too, because csc takes its sources in the order
# given and the release is reproducible byte for byte.
#
# Brand.cs is generated by scripts/build/make_brand.py from the Python palette, so the window
# and the Codex panel cannot end up different colours.
#
# The [group] lines in that file divide it for the tests - the window's own code, the controls
# it is drawn with, the generated palette - and mean nothing to the compiler, which is handed
# every source in the order they are written.
function Read-SourceList([string]$List) {
    @(
        Get-Content -LiteralPath (Join-Path $Root $List) |
            ForEach-Object { ($_ -split '#', 2)[0].Trim() } |
            Where-Object { $_ -and -not $_.StartsWith('[') } |
            ForEach-Object { Join-Path $Root ($_ -replace '/', '\') }
    )
}
$WindowSources = @(Read-SourceList 'src\gui\window.sources')
if ($WindowSources.Count -lt 1) { throw 'src/gui/window.sources names no source' }

# The advanced window is the standard one with the overlay's sources compiled after it. They
# give bodies to the `partial void` methods the standard sources declare on SettingsForm
# (src/gui/Dashboard.cs); a declaration with no body is removed by the compiler, calls and all, so
# the standard window carries nothing of these - not even a call that does nothing. The overlay
# may list no source at all, and then the two windows differ only in their version resource.
if ($Edition -eq 'advanced') {
    $WindowSources += @(Read-SourceList 'src\advanced\gui\window.sources')
}

# The window says which edition it is in its version resource, where Explorer's Properties and
# the SmartScreen prompt read what a file is; the Dashboard says it where it shows the version.
$EditionWord = @{ standard = 'Standard'; advanced = 'Advanced' }[$Edition]
Build -Name 'CodexAutoResumeSettings.exe' -Target 'winexe' -Kind 'window' -WithManifest `
      -Description ('Codex Auto Resume settings (' + $EditionWord + ' edition)') `
      -Sources $WindowSources `
      -References @('System.dll', 'System.Drawing.dll', 'System.Windows.Forms.dll')

# v0.6.27 (P6-DESIGN 1.7, Q3): the watcher host, CodexAutoResume.exe - one file for both editions (what differs is each
# edition's car_core.dll), so only the standard run builds it. A GUI-subsystem program
# (/target:winexe) with its own manifest, which declares no DPI awareness (src/gui/host.manifest); its sources are
# src/gui/host.sources; System.dll and System.Drawing.dll only. Normalised and stamped like every executable here.
if ($Edition -eq 'standard') {
    $hostManifest = Join-Path $Root 'src\gui\host.manifest'
    if (-not (Test-Path -LiteralPath $hostManifest -PathType Leaf)) { throw ($hostManifest + ' is missing; the host is not built without it.') }
    $HostSources = @(Read-SourceList 'src\gui\host.sources')
    if ($HostSources.Count -lt 1) { throw 'src/gui/host.sources names no source' }
    Build -Name 'CodexAutoResume.exe' -Target 'winexe' -Kind 'host' -WithManifest -ManifestPath $hostManifest `
          -Description 'Codex Auto Resume watcher host' `
          -Sources $HostSources `
          -References @('System.dll', 'System.Drawing.dll')
}

# v0.6.27 (D18): the MCP launcher is car-bin's codex-auto-resume-mcp.exe, built by cargo in the standard workspace with
# the core it starts - one file in both editions, so only the standard run places it, where v0.6.26's standard run
# compiled its C# one (the advanced archive took it from build/ like the standard one). It is placed, never compiled
# here: the bytes are the release build's, the ones scripts/build/rust_release.py and scripts/build/make_release.py pack.
if ($Edition -eq 'standard') {
    $workspace = $RustWorkspace
    if (-not $workspace) {
        foreach ($candidate in @((Join-Path $Root 'src/rust'), (Join-Path (Get-Location).Path 'src/rust'))) {
            if (Test-Path -LiteralPath (Join-Path $candidate 'crates\car-bin\Cargo.toml') -PathType Leaf) {
                $workspace = $candidate
                break
            }
        }
    }
    if (-not $workspace) {
        Write-Host 'no Rust workspace here or in the current folder: the MCP launcher is not placed'
    } else {
        $launcher = Join-Path $workspace 'target\release\codex-auto-resume-mcp.exe'
        if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
            # Built as every checked build is (scripts/build/rust_release.py build): the release flags, --locked, two jobs
            # unless the caller chose. Git's bash, never Windows' own bash.exe (WSL's) under the Windows folder.
            $bash = Get-Command bash -All -ErrorAction SilentlyContinue |
                Where-Object { $_.Source -and -not $_.Source.StartsWith($env:WINDIR, [StringComparison]::OrdinalIgnoreCase) } |
                Select-Object -First 1
            if (-not $bash) { throw 'bash is needed to source tools/rustflags.sh for the MCP launcher''s build.' }
            if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '2' }
            Write-Host ('building the standard Rust workspace for the MCP launcher: ' + $workspace)
            Push-Location -LiteralPath $workspace
            try {
                & $bash.Source -c '. tools/rustflags.sh release && cargo build --release --locked'
                if ($LASTEXITCODE -ne 0) { throw 'cargo build of the standard Rust workspace failed.' }
            } finally { Pop-Location }
            if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) { throw ($launcher + ' was not built.') }
        }
        $placed = Join-Path $Out 'codex-auto-resume-mcp.exe'
        [IO.File]::WriteAllBytes($placed, [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $launcher)))
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $digest = [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($placed))).Replace('-', '').ToLower() }
        finally { $sha.Dispose() }
        Write-Host ('placed ' + $placed + ' from ' + $launcher + ' (' + (Get-Item -LiteralPath $placed).Length + ' bytes, sha256 ' + $digest + ')')
    }
}
