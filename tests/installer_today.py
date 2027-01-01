"""The last script transaction. Use the installer proofs' PC and the bootstrap tests' tiny archive."""
from __future__ import annotations

import json
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
DATA = HERE / "data/installer_today.json"
# The script whose transaction this is: the last one that installed by itself. The setup program is compared with it.
SCRIPT = HERE / "data/last_script_installer.ps1"


# The answers used by install_double.py, in-process as in test_setup_hunt.
# Nothing in the tiny payload is executable. The only registry is Scratch.registry.
ANSWERS = r"""
function Test-Core {
    $root = $env:CODEX_AUTO_RESUME_PLUGIN_HOME
    $global:LASTEXITCODE = 0
    $words = @($args)
    Observe engine ($words -join ' ')
    [IO.File]::AppendAllText($env:CAR_DOUBLE_LOG, (ConvertTo-Json -Compress @{words=$words}) + [Environment]::NewLine)
    $config = Join-Path $root 'config'
    $entry = if ($words[0] -eq 'setup' -and $edition -eq 'advanced') { 'CodexAutoResumeAdvanced' } else { 'CodexAutoResume' }
    switch ($words[0]) {
        'claim-home' {
            if ($env:ANSWER -eq 'second') {
                $global:LASTEXITCODE = 1
                'second-installation'
                $env:CONFLICT
                '  ' + (Join-Path $env:USERPROFILE 'other')
            } elseif ($env:ANSWER -eq 'unreadable') {
                # claim.rs, occupied returned None. No children can be named.
                $global:LASTEXITCODE = 1
                'not-owned'
                $root
            } else {
                $null = [IO.Directory]::CreateDirectory($root)
                $marker = Join-Path $root '.owned-by-codex-auto-resume'
                if (Test-Path -LiteralPath $marker) { 'owned' }
                else {
                    [IO.File]::WriteAllText($marker, $env:OWNER)
                    Observe write $marker
                    'claimed'
                }
                $root
            }
        }
        'verify-home' { 'owned'; $root }
        'setup' {
            foreach ($dir in @($config, (Join-Path $root 'logs'))) {
                $null = [IO.Directory]::CreateDirectory($dir)
                $marker = Join-Path $dir '.owned-by-codex-auto-resume'
                if (-not (Test-Path -LiteralPath $marker)) {
                    [IO.File]::WriteAllText($marker, $env:OWNER)
                    Observe write $marker
                }
            }
            $entries = @{}
            $entries[$entry] = @{InstallLocation=$root; UninstallString=('"'+$root+'\CodexAutoResumeSettings.exe" "--uninstall" "'+$root+'\uninstall\install.ps1"')}
            [IO.File]::WriteAllText($env:CAR_DOUBLE_REGISTRY, (ConvertTo-Json -Depth 4 @{entries=$entries}))
            'watcher: running'
            'state: ' + $root
        }
        'doctor' { 'health check     : ok' }
        'uninstall' {
            if ($words -notcontains '--purge') {
                $left = Join-Path $config 'edition-left.txt'
                [IO.File]::WriteAllLines($left, [string[]]@((Get-Edition -Src (Join-Path $root 'app\src'))))
                Observe write $left
            }
            'removed: login autostart value'
            'uninstalled'
        }
        default { throw "unexpected engine command $words" }
    }
}
"""


def once(source, old, new):
    if source.count(old) != 1:
        raise AssertionError(f"expected one {old!r}")
    return source.replace(old, new)


# Observe completed operations in the copy, including writes that disappear before exit.
# No polling. Keep the record bytes (including CRLF), never the staged script text.
OBSERVE = r"""
function Observe($action, $path, $to = '') {
    $text = ''
    if ($action -eq 'write') { $text = [IO.File]::ReadAllText($path) }
    $row = ConvertTo-Json -Compress -InputObject @($action, $path, $to, $text)
    [IO.File]::AppendAllText($env:TRACE, $row + [Environment]::NewLine)
}
function Get-CimInstance { }
"""


def instrument(source):
    """Each anchor must still exist exactly once. Insertions follow the operation they describe."""
    source = once(source, "function Invoke-Setup {", OBSERVE + ANSWERS + "\nfunction Invoke-Setup {")
    for command in ("$PayloadCore 'claim-home'", "$verifier 'verify-home'", "$Core @Arguments"):
        source = once(source, "& " + command,
                      "Test-Core " + command.split(" ", 1)[1])
    for anchor, event in (
        ("$stream.Flush($true)\n    } finally { $stream.Dispose() }", "write $temp"),
        ("else { [IO.File]::Move($temp, $pendingPath) }", "publish $temp $pendingPath"),
        ("$stream.Flush($true) } finally { $stream.Dispose() }", "write $side"),
        ("[IO.File]::Open($installTag, 'CreateNew').Dispose()", "create $installTag"),
        ("[IO.File]::Delete($pendingPath)", "remove $pendingPath"),
        ("-Value (ConvertTo-Json $record -Depth 4) -Encoding UTF8 -ErrorAction Stop", "write $temp"),
        ("Move-Item -LiteralPath $temp -Destination $Path -Force -ErrorAction Stop", "move $temp $Path"),
        ("Move-Item -LiteralPath $pair.dst -Destination $aside -ErrorAction Stop", "move $pair.dst $aside"),
        ("Copy-Item -LiteralPath $Path -Destination ($copy + '.writing') -Force -ErrorAction Stop",
         "copy $Path ($copy + '.writing')"),
        ("Move-Item -LiteralPath ($copy + '.writing') -Destination $copy -Force -ErrorAction Stop",
         "move ($copy + '.writing') $copy"),
        ("Copy-Item -LiteralPath $Source -Destination $temp -Force -ErrorAction Stop", "copy $Source $temp"),
        ("Move-Item -LiteralPath $temp -Destination $target -Force -ErrorAction Stop", "move $temp $target"),
        ("$stream.Flush($true)\n        } finally { $stream.Dispose() }", "write $path"),
        ("Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue", "remove $Path"),
        ("Remove-OwnUninstallEntry $OwnedHome", "unregister $OwnedHome"),
    ):
        source = once(source, anchor, anchor + "; Observe " + event)
    for path in ("$side", "$pendingPath + '.choice'"):
        op = f"[IO.File]::Delete({path})"
        source = once(source, op, f"if ([IO.File]::Exists({path})) {{ {op}; Observe remove ({path}) }}")
    op = '[IO.File]::WriteAllText((Join-Path $folder.FullName $SignInLeftName), ($word + "\x60r\x60n"))'
    return once(source, op, op + "; Observe write (Join-Path $folder.FullName $SignInLeftName)")


def stage(pc, edition, version):
    import test_edition_bootstrap as archive
    import test_rust_install as proofs

    source = SCRIPT.read_text("utf-8")
    script = instrument(proofs.compose(source, pc.lock).replace("\r\n", "\n"))
    extra = ["payload/app/bin/" + name for name in ("codex-auto-resume.exe", "car_core.dll", "CodexAutoResume.exe")]
    extra.append("payload/runtime/pythonw.exe")
    if edition == "advanced":
        extra.append(f"payload/app/src/{archive.PACKAGE}/__init__.py")
    folder = pc.folder / (edition + version)
    with zipfile.ZipFile(archive.archive(folder.parent / (folder.name + ".zip"), version, extra, script)) as z:
        z.extractall(folder)
    return folder


def snapshot(pc, scripts):
    files = {}
    for path in sorted([pc.home, *pc.home.rglob("*"), pc.registry]):
        if not path.exists():
            continue
        key = "registry" if path == pc.registry else path.relative_to(pc.home).as_posix()
        if path.is_dir():
            files[key + "/"] = ""
        elif path == pc.registry:
            files[key] = json.dumps(json.loads(path.read_text("utf-8-sig")), sort_keys=True).replace("\\\\", "\\")
        else:
            data = path.read_bytes()
            files[key] = "<installer>" if data in scripts else data.decode("utf-8")
    return files


def environment(pc):
    import install_double

    trace = pc.folder / "trace"
    for path in (trace, pc.log, pc.codex_log):
        path.write_bytes(b"")
    en = ROOT / "src/rust/crates/car-words/locales/en.json"
    return dict(OS="Windows_NT", OWNER=install_double.OWNER_TEXT.replace("\n", "\r\n"),
                CONFLICT=json.loads(en.read_text("utf-8"))["msg.conflict"].partition(".")[2].strip(),
                TRACE=str(trace), CODEX_AUTO_RESUME_CODEX_EXE="D:/car-no-codex/codex.exe")


def run(pc, folder, flags=(), counted=False, bootstrap=None):
    before = snapshot(pc, [(folder / "install/install.ps1").read_bytes()])
    env = dict(environment(pc), CODEX_AUTO_RESUME_PROGRESS_LINES=str(int(counted)), ANSWER="")
    if bootstrap:
        done = pc.powershell(bootstrap[0], **env, **bootstrap[1])
    else:
        done = pc.install(folder, *flags, **env)
    return result_of(pc, folder, before, done)


def result_of(pc, folder, before, done):
    after = snapshot(pc, [(folder / "install/install.ps1").read_bytes()])
    trace = pc.folder / "trace"

    roots = []
    for path, name in ((pc.home, "<home>"), (folder, "<archive>"), (pc.folder, "<scratch>")):
        # The shell expands short profile names even when the leaf has already been removed.
        for spelling in (path, path.resolve()):
            roots.append((re.compile(re.escape(str(spelling)), re.I), name))

    def clean(value):
        for pattern, name in roots:
            value = pattern.sub(name, value)
        return re.sub(r"\.old-\d{14}", ".old-<stamp>", value)

    events = []
    for line in trace.read_text("utf-8").splitlines():
        action, path, to, body = json.loads(line)
        event = clean(f"{action} {path}" + (f" -> {to}" if to else ""))
        if action == "write" and path.endswith("journal.json.writing"):
            record = json.loads(body)
            record["written"] = re.sub(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$", "<time>", record["written"])
            body = json.dumps(record, sort_keys=True).replace("\\\\", "\\")
        if path.endswith(".choice"):
            body = re.sub(r"^(new|keep|set) \d{18}$", r"\1 <filetime>", body)
        events.append(event + (" = " + clean(body) if body else ""))
    return dict(exit=done.returncode, stdout=clean(done.stdout).splitlines(), stderr=clean(done.stderr).splitlines(),
                written={k: clean(v) for k, v in after.items() if before.get(k) != v},
                removed=sorted(before.keys() - after.keys()), trace=events,
                engine=[r["words"] for r in pc.records() if r["words"] != ["setup:watcher"]],
                codex=clean(pc.codex_log.read_text("utf-8-sig")).splitlines())


def refusals(root):
    """Share a PowerShell startup, never a home, log or lock. Split both streams at the call boundaries."""
    import test_rust_install as proofs

    cases = {}
    command = ["Set-StrictMode -Version 2.0", "$ErrorActionPreference = 'Stop'",
               "[Threading.Thread]::CurrentThread.CurrentUICulture = 'en-US'",
               "[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false"]
    for name, flag in (("quiet", "-Quiet"), ("force", "-Force"), ("second", ""), ("unreadable", "")):
        pc = proofs.Scratch(root / name)
        folder = stage(pc, "standard", "0.6.28")
        cases[name] = pc, folder
        env = pc.env(**environment(pc), SCRIPT=str(folder / "install/install.ps1"), ANSWER=name)
        for key in ("USERPROFILE", "CODEX_AUTO_RESUME_PLUGIN_HOME", "TRACE", "CAR_DOUBLE_LOG",
                    "CAR_DOUBLE_CODEX_LOG", "CAR_DOUBLE_REGISTRY", "SCRIPT", "ANSWER"):
            command.append("$env:" + key + " = '" + env[key].replace("'", "''") + "'")
        command.extend(("$global:LASTEXITCODE = 0",
                        "try { & $env:SCRIPT " + flag + " } catch [Management.Automation.ParameterBindingException] {",
                        "[Console]::Error.WriteLine($_.Exception.Message)",
                        "[Console]::Error.WriteLine($_.FullyQualifiedErrorId)",
                        "$global:LASTEXITCODE = 1 }",
                        '[Console]::Out.WriteLine("=== $LASTEXITCODE ===")',
                        "[Console]::Error.WriteLine('=== end ===')"))
    done = pc.powershell("\n".join(command), OS=env["OS"], CONFLICT=env["CONFLICT"], OWNER=env["OWNER"],
                         CODEX_AUTO_RESUME_CODEX_EXE=env["CODEX_AUTO_RESUME_CODEX_EXE"])
    out = re.split(r"(?m)^=== (-?\d+) ===\n", done.stdout)
    err = done.stderr.split("=== end ===\n")
    if done.returncode or len(out) != 9 or len(err) != 5 or out[-1] or err[-1]:
        raise AssertionError((done.stdout, done.stderr))
    return {name: result_of(pc, folder, {}, subprocess.CompletedProcess(
        name, int(out[2 * n + 1]), out[2 * n], err[n])) for n, (name, (pc, folder)) in enumerate(cases.items())}


def forced(pc):
    """Exercise -Force at its public entry with the archive and argument recorder from WholeScriptTests."""
    import test_edition_bootstrap as archive

    case = archive.WholeScriptTests()
    case.setUp()
    try:
        case.home = pc.home
        case.installation("0.6.29", "standard")
        script = case.plugin / "scripts/bootstrap.ps1"
        source = script.read_text("utf-8").replace(r"Local\CodexAutoResume.Install", pc.lock)
        script.write_text(source, encoding="utf-8")
        args = dict(ArchivePath=str(case.archive("advanced")), Edition="Advanced", Force=True)
        env = dict(CAR_SCRIPT=str(script), CAR_ARGUMENTS=json.dumps(args), CAR_REQUESTS=str(case.requests),
                   CAR_INSTALLED=str(case.installed), CODEX_AUTO_RESUME_OUTSIDE="1")
        command = "function global:Get-CimInstance { }\n" + archive.RUN
        result = run(pc, stage(pc, "standard", "0.6.29"), bootstrap=(command, env))
        import hashlib
        digest = hashlib.sha256(Path(args["ArchivePath"]).read_bytes()).hexdigest()[:16]
        result["stdout"] = [line.replace(str(case.root), "<bootstrap>").replace(digest, "<digest>")
                            for line in result["stdout"]]
        if not case.installed.exists():
            raise AssertionError(result)
        result["bound"] = case.bound()
        return result
    finally:
        case.doCleanups()


def sequence(lane):
    import test_rust_install as proofs

    with tempfile.TemporaryDirectory() as tmp:
        if lane == "refusals":
            return refusals(Path(tmp))
        # No tagged interpreter runs. Avoid extracting the Python package once per lane.
        pc = proofs.Scratch(Path(tmp))
        if lane == "bootstrap":
            return {"bootstrap -Force": forced(pc)}
        base = stage(pc, "standard", "0.6.28")
        if lane == "standard":
            first = run(pc, base)
            repair = run(pc, base)
            update = run(pc, stage(pc, "standard", "0.6.29"), counted=True)
            keep = run(pc, base, ("-Uninstall",))
            return dict(first=first, repair=repair, update=update, keep=keep)
        if lane == "change":
            advanced = stage(pc, "advanced", "0.6.29")
            return dict(silent=run(pc, base, ("-Silent",)), refused=run(pc, advanced),
                        change=run(pc, advanced, ("-AllowEditionChange",)),
                        purge=run(pc, advanced, ("-Uninstall", "-Purge"), counted=True))
        raise ValueError(lane)


def corpus():
    import test_rust_install  # load the shared modules before starting the two PowerShell lanes

    with patch.object(test_rust_install.released, "package", return_value=HERE), ThreadPoolExecutor(max_workers=2) as pool:
        groups = pool.map(sequence, ("standard", "change", "refusals", "bootstrap"))
        return {key: value for group in groups for key, value in group.items()}


# Read all published sources by tag:path (Git's batch equivalent of git show).
# Blob identity avoids re-parsing a shared file at each successive release.
def git(*args, data=None):
    return subprocess.run(["git", *args], cwd=ROOT, input=data, stdout=subprocess.PIPE, check=True,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0), timeout=180).stdout


def tags():
    found = git("tag", "-l", "v0.6.*").decode().splitlines()
    return sorted((t for t in found if 8 <= int(t.split(".")[2].split("-")[0]) <= 29),
                  key=lambda t: (int(t.split(".")[2].split("-")[0]), "-" not in t, t))


GLOBS = ("*.cmd", "*.ps1", "*.cs", "*.rs", "*.py", "*.bat", "*.psm1", "*.vbs", "*.js",
         ":!tests/*", ":!*/tests/*", ":!scripts/build/*", ":!build/*.py", ":!*/examples/*")
HINT = r"""install[.](ps1|cmd)|-uninstall|['"]uninstall['"]|install_cmd[(]|installer_argv|Run::File|& [$]installer|SettingsRemove[.]|[.]switches[(]"""


def historical(versions):
    import io

    refs = git("grep", "--threads=2", "-ilE", HINT, *versions, "--", *GLOBS).decode().splitlines()
    keys = git("cat-file", "--batch-check=%(objectname)", data=("\n".join(refs) + "\n").encode()).decode().splitlines()
    unique = dict(zip(keys, refs, strict=True))
    stream = io.BytesIO(git("cat-file", "--batch", data=("\n".join(unique.values()) + "\n").encode()))
    blobs = {}
    for key in unique:
        oid, kind, size = stream.readline().split()
        assert oid.decode() == key and kind == b"blob"
        blobs[key] = stream.read(int(size)).decode("utf-8-sig")
        if stream.read(1) != b"\n":
            raise AssertionError("short blob")
    for ref, key in zip(refs, keys):
        tag, path = ref.split(":", 1)
        yield tag, path, blobs[key]


def current():
    for path in git("grep", "--untracked", "-ilE", HINT, "--", *GLOBS).decode().splitlines():
        if (ROOT / path).is_file():
            yield "tree", path, (ROOT / path).read_text("utf-8-sig")


# Keep expressions, including conditions and ordering, rather than a union of switch names.
# Separate the producers of a list from the sites that forward it.
EXPRESSIONS = {
    "bootstrap.ps1": r"[$]installer =|& [$]installer|[$]arguments(\[| \+=| = @)|[$]handed\b",
    "install.ps1": r"[$]setupArgs.*uninstall|[$]setupArgs.*--purge|Invoke-.*[$]setupArgs|"
                   r"Resolve-OutsideRun -|[$]outsideSwitches|^'DesktopShortcut'|^-Values |& [$](Python|Core) .*Arguments",
    "plugin_setup.py": r'_cli.*"uninstall"|flags = .*purge|flags\.append.*purge',
    "Setup.cs": r'Install\.cmd"|Install\(folder|InstallFrom\(|start.Arguments =|arguments.Count >|switches.Add',
    "InstallerFlow.cs": r'switches\.|answered in|"-Purge"|given\)',
    "SettingsRemove.cs": r'Asked =|Copied =|Arguments =|Copied,|Switches\(|-File|switches|GetCurrentProcess|"-Uninstall"',
    "DashboardMaintenance.cs": r'SettingsRemove|[Uu]ninstall|[Kk]eptScript',
    "SetupWindow.cs": r'Passed.Silent|\.Switches\(|install\(.*arguments|install\(.*switches',
    "addremove.py": r'WINDOW_SWITCH|argv =|argv.append|kept_script\(home\)|command\(home,|"-Uninstall"',
    "car-bin/src/lib.rs": r'installer_argv\(|installer_switches\(|let installer =|switches\.push|let mut switches|'
                           r'no_logo:|non_interactive:|pwsh::Run::File|"-No|"-ExecutionPolicy"|"-File"|^"Bypass"|if handover\.',
    "car-bin/src/setup.rs": r'let mut argv = .*uninstall|argv.push.*purge|cli::uninstall|--keep-logs',
    "car-installer/src/flow.rs": r'out\.push|has\(&answered|^"-|if self\.answers|if !self\.upgrade|if self\.edition_change|self\.offers_deletion\(',
    "car-platform/src/spawn/install.rs": r'/d|/v:off|for word in args|line\.push|chain\(args',
    "car-installer/src/install.rs": r'install_cmd\(|Install.cmd"|/d|/v:off|raw_arg|args\.join|args\.iter',
    "car-installer/src/remove.rs": r'--uninstall-from|no_logo:|non_interactive:|flow.switches|Run::File|'
                                   r'let words|home.to_string_lossy|pid.to_string|process::id',
    "car-platform/src/spawn/removal.rs": r'"--uninstall-from"|home\.to_str|process::id|image\.to_str|Spawn::new\(',
    "car-platform/src/addremove.rs": r'WINDOW_SWITCH|kept_script\(home\)|no_logo:|non_interactive:|'
                                     r'&\["-Uninstall"|Run::File|uninstall_command\(home,|"-No|"-ExecutionPolicy"|'
                                     r'"-File"|"-Silent"|^"Bypass"',
    "car-platform/src/pwsh.rs": r'push\(|extend\(|Run::File|"-No|"-ExecutionPolicy',
}
SITE = re.compile(r"""install[.](?:ps1|cmd)|-uninstall\b|['"]uninstall['"]|install_cmd\(|installer_argv\(|"""
                  r"""&\s+[$]installer\b|[-]UninstallFrom|SettingsRemove\.|\.switches\(""", re.I)


def calls(path, source):
    if re.search(r"/(?:contracts|live|ledger_tests|car-harness)/|/(?:contracts|stand_in|sign_in|frames|parsers_gen|"
                 r"\w*tests|ownership)\.rs$|^scripts/live_evidence.py$", path):
        return []
    source = source.replace("\r\n", "\n")
    if path.endswith(".rs"):
        source = re.split(r"(?m)^#\[cfg\(test\)\]\n(?:pub\(crate\) )?mod \w+ \{", source)[0]
    if path.endswith(".py"):
        source = re.sub('""".*?"""', "", source, flags=re.S)
    if path.endswith(".ps1"):
        source = re.sub(r"<#.*?#>", "", source, flags=re.S)
    extra = next((re.compile(pattern) for suffix, pattern in EXPRESSIONS.items()
                  if path.endswith("/" + suffix)), None)
    result = []
    for raw in source.splitlines():
        line = raw.strip()
        if not line or line.startswith(("#", "//", "rem ", "*")):
            continue
        if line.startswith(("assert", "std::fs::", "fs::", "S(", "p = sub.add_parser", '"install":', '"disable":')):
            continue
        if (extra and extra.search(line)) or SITE.search(line):
            if path.endswith(".ps1") and not (extra and extra.search(line)) and not re.search(
                    r"""(?i)&\s+|powershell|start-process|[.]cmd\s|[.]ps1['"]?\s+-""", line):
                continue
            result.append(line)
    return result


def inventory(sources):
    """Identical argument builders share a row. Revision lists are inclusive ranges in tag order."""
    from collections import defaultdict
    from functools import lru_cache

    positions = {}
    rows = defaultdict(list)
    read = lru_cache(maxsize=256)(calls)
    for tag, path, source in sources:
        positions.setdefault(tag, len(positions))
        lines = read(path, source)
        if lines:
            rows[path, tuple(lines)].append(tag)
    result = []
    for (path, lines), versions in sorted(rows.items()):
        spans = []
        for tag in versions:
            if spans and positions[spans[-1][-1]] + 1 == positions[tag]:
                spans[-1] = [spans[-1][0], tag]
            else:
                spans.append([tag])
        result.append(dict(path=path, versions=["..".join(pair) for pair in spans], source=list(lines)))
    return result


def revisions():
    raw = git("for-each-ref", "--format=%(refname:short) %(objectname)", "refs/tags/v0.6.*")
    return {tag: oid for tag, oid in (line.split() for line in raw.decode().splitlines())
            if re.match(r"v0\.6\.(?:[89]|[12]\d)(?:-|$)", tag)}
