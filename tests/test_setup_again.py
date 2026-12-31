"""Checks at the boundary between a published bootstrap and a replacement setup.

What the installation itself makes of these records is run in car-deploy, on the same bytes: the expectation
(`the_expectations_a_bootstrap_writes_hold_the_home_to_what_it_saw`), an interrupted installation's answers (answers.rs,
inspection.rs, publication.rs), and a start that is still owed (watcher.rs, recover.rs).
"""
import json
import re
import subprocess

import test_setup_hunt as h


RECORD = ".codex-auto-resume-installing"
# The installation writes these records with the bytes of the last script that wrote them, which car-deploy compares; so a
# published reader is shown that script's.
WRITER = h._TESTS / "data" / "last_script_installer.ps1"
WRITING = """
$pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
$installTag = Join-Path $AppDir '.codex-auto-resume-installing'
"""


class CopyRetry(h.Scratch):
    def prepare(self, engine):
        (self.home / RECORD).write_text("standard stopped on 0.6.28", encoding="ascii")
        app = self.home / "app"
        (app / RECORD).touch()
        (app / ".codex-plugin/plugin.json").unlink()
        if not engine:
            (self.home / "runtime/python.exe").unlink()
        aside = self.home / "app.old-1"
        aside.mkdir()
        (aside / RECORD).touch()
        (aside / "original").touch()
        journal = dict(copied=False, moved=[dict(name="app", target=str(app), movedAside=str(aside))])
        (self.home / ".codex-auto-resume-install-journal.json").write_text(json.dumps(journal), encoding="ascii")

    def hand(self, target):
        start = h.region(h.bootstrap, "$pending = Get-PendingInstall $installHome", "# ---")
        compare = h.region(h.bootstrap, "    $check = ''", "    if ($check -and -not (Confirm-OlderReader")
        hand = h.region(h.bootstrap, "        $mode = 'install'", "        Step ('Handing over")
        self.run_body(h.BOOT, """
$ErrorActionPreference = 'Stop'
$target = $env:TARGET
$unpacked = $OwnedHome
$targetEdition = 'standard'
$Force = $Pick = $NoStartup = $DeleteSavedAccounts = $Update = $Version = $false
$plan = @{ Verdict='same' }
""" + start + compare + hand, TARGET=target)

        said = json.loads((self.home / ".codex-auto-resume-expected.json").read_text(encoding="utf-8-sig"))
        return {name: value or "" for name, value in said.items()}

    def test_no_manifest_or_engine_before_numeric_comparison(self):
        self.prepare(False)
        self.assertEqual(self.hand("0.6.29-beta.4"),
                         {"version": "", "edition": "standard", "pending": "standard stopped on 0.6.28", "manifest": ""})

    def test_executable_before_manifest_and_journal_restore(self):
        self.prepare(True)
        self.assertEqual(self.hand("0.6.29"),
                         {"version": "", "edition": "standard", "pending": "standard stopped on 0.6.28"})


class PendingChoice(h.Scratch):
    def test_released_installers_and_bootstraps_read_both_choices(self):
        readers = []
        for beta in ("beta", "beta.2", "beta.3", "beta.4"):
            path = "build/rust_install/install.ps1" if beta in ("beta", "beta.2") else "src/setup/rust/install.ps1"
            for script in ("scripts/bootstrap.ps1", path):
                name = f"v0.6.29-{beta}:{script}"
                result = subprocess.run(["git", "--no-lazy-fetch", "show", name], cwd=h.BOOT.parents[1],
                                        capture_output=True, timeout=20, creationflags=subprocess.CREATE_NO_WINDOW)
                if result.returncode:
                    self.skipTest(f"{name} is not in this checkout")
                reader = re.search(r"(?ms)^function Get-PendingInstall .*?^}", result.stdout.decode("utf-8"))
                self.assertIsNotNone(reader, name)
                readers.append(reader.group() + f"""
$p = Get-PendingInstall $OwnedHome
if ($p.From -cne 'first' -or $p.Running -or -not $p.Skip -or $p.Version) {{ throw '{name}' }}
'{name}'
""")
        got = self.run_body(WRITER, WRITING + """
$SkipStartup = $true
foreach ($fresh in $true,$false) {
    Save-PendingInstall -From first -Version '' -Running $false -Fresh:$fresh -Keep:(-not $fresh)
    & {
""" + "\n".join(readers) + """
    }
}
""")
        self.assertEqual(len(got.splitlines()), 16, got)


class ExistingLocation(h.Scratch):
    def test_removal_counts_a_synced_file_and_skips_links(self):
        check = h.region(h.script, "        $accounts = Join-Path $InstallHome", "        $current = @($rootStamp")
        self.run_body(h.INSTALL, r"""
$folder = [IO.Directory]::CreateDirectory((Join-Path $InstallHome 'accounts')).FullName
[IO.File]::WriteAllText((Join-Path $folder 'sample.DAT'), 'sample')
function Get-Item {
    [pscustomobject]@{ Attributes = 'ReparsePoint'; LinkType = $folderKind }
}
function Get-ChildItem {
    if ($folderKind) { throw 'followed a junction' }
    [pscustomobject]@{ Extension = '.DAT'; Attributes = 'ReparsePoint'; LinkType = $fileKind }
}
foreach ($folderKind in $null, 'Junction') {
    foreach ($fileKind in $null, 'SymbolicLink') {
""" + check + """
        if ($saved -ne (-not ($fileKind -or $folderKind))) { throw "wrong: $fileKind $folderKind" }
    }
}
""")

    def test_a_placeholder_is_its_own_file_but_a_link_is_not(self):
        self.run_body(h.INSTALL, r"""
$marker = Join-Path $OwnedHome $OwnerMarker
[IO.File]::WriteAllText($marker, 'existing')
function Get-Item {
    param($LiteralPath, [switch]$Force, $ErrorAction)
    [pscustomobject]@{ FullName = $LiteralPath; PSIsContainer = $false
        Attributes = [IO.FileAttributes]::ReparsePoint; LinkType = $script:kind }
}
foreach ($kind in 'SymbolicLink','Junction',$null) {
    if ((Test-OrdinaryFile $marker) -ne (-not $kind)) { throw "wrong answer for '$kind'" }
}
""")


class PickEvidence(h.Scratch):
    def test_both_header_fields_are_required_before_conversion(self):
        self.db.touch()
        body = h.Outgoing.reader(self).replace("$Pick = $true", """
$handover = $Pick = $true
$script:reads = 0
function Get-StateForm {
    param($Path, [switch]$Change)
    $script:reads++
    if ($script:reads -eq [int]$env:FAIL_READ) { return $null }
    if ($Change) { return 13 }
    return 6
}
function Convert-StateForOlder { Write-Host 'CONVERT'; return 'converted 1' }
""")
        for version, field in (("0.6.28", 1), ("0.6.28", 2), ("0.6.28", 3), ("0.6.29-beta.4", 1)):
            with self.subTest(version=version, read=field):
                route = body.replace("'0.6.28'", repr(version))
                out = self.run_body(h.BOOT, route, 15, WAS="off", CODE="0", FAIL_READ=str(field))
                self.assertIn("pick: refused state", out)
                self.assertNotIn("CONVERT", out)
                self.assertNotIn("REPLACE", out)
                self.assertFalse((self.home / h.pick.RECORD).exists())


class BootstrapStart(h.Scratch):
    def interrupted(self, timeout):
        with h.closing(h.sqlite3.connect(self.db)) as db:
            db.execute("PRAGMA user_version=5")
        body = h.Outgoing.reader(self).replace("$NoStartup = $false", "$NoStartup = $true")
        stop = h.region(h.bootstrap, "function Stop-WatcherBeforeConversion", "# Released beta.4")
        stop = stop.replace("$WaitSeconds = 60", "$WaitSeconds = 0")
        body = body.replace("function Stop-WatcherBeforeConversion { Write-Host 'STOP'; return $true }", stop + r"""
function Invoke-InstalledSetup {
    $path = Join-Path $OwnedHome '.codex-auto-resume-installing'
    if (Test-Path -LiteralPath $path) { Write-Host ('before stop: ' + [IO.File]::ReadAllText($path)) }
    if ($env:TIMEOUT -eq 'no') { $env:WAS = 'off' }
    return @{Printed=@('stop requested; watcher still finishing')}
}
""").replace("Write-Host 'START'", "return 'running'")
        if not timeout:
            # End this process after Stop without ever entering bootstrap's restart code.
            body = body[:body.index("    if ((Test-Path variable:ReaderLock)")] + "}\n"
        out = self.run_body(h.BOOT, body, 15 if timeout else 0, TIMEOUT="yes" if timeout else "no",
                            CODE="0", WAS="on")
        self.assertIn("before stop: standard running off 0.6.29", out)
        self.assertEqual("REPLACE" in out, not timeout)
        # The line of the installed version without the tag of a replacement: a start that is owed, and no installation under
        # way (car-deploy, records.rs).
        self.assertEqual((self.home / RECORD).read_text(encoding="utf-8").strip(), "standard running off 0.6.29")
        self.assertFalse((self.home / "app" / RECORD).exists())

    def test_reboot_after_stop_and_retry_with_sign_in_off(self):
        self.interrupted(False)
        body = h.Outgoing.reader(self).replace("Write-Host 'START'", "Write-Host 'START'; $env:WAS = 'on'; return 'started'")
        got = self.run_body(h.BOOT, body, CODE="0", WAS="off")
        self.assertIn("START", got)
        self.assertNotIn("STOP", got)
        self.assertFalse((self.home / ".codex-auto-resume-installing").exists())

    def test_timeout_cannot_confirm_the_outgoing_watcher(self):
        self.interrupted(True)


class ArchivePurge(h.Scratch):
    def test_close_names_survive_with_the_markers(self):
        requests = self.config / "usage-checks"
        requests.mkdir()
        personal = [self.config / name for name in (
            ".owned-by-codex-auto-resume", "state.v6-backup-20261131T235959Z.sqlite",
            "settings.unreadable-20251131T235959Z.json", "usage-answers.sqlite.bak",
            "dashboard-place.txt.bak", "dashboard-place.mine.tmp",
            "default-home.mine.tmp", ".state-mine.tmp", "once-words-mine.spent",
            "once-words-cafe.spent", "once-words-" + "a" * 63 + ".spent", "homes-lost.0.tmp",
            "homes-lost.4294967296.tmp", "default-home.001.tmp", ".state-1.tmp", ".state-4294967296-1.tmp",
            "compatibility.json.unavailable", "settings.mine.json.tmp", "selfcheck.01.json.tmp",
            "edition-left.4294967296.tmp", "compatibility.999999999999999999999999999999.json.tmp")]
        personal.extend(requests / name for name in ("notes", "notes.lock", "notes.tmp", ".tmp", "cafe", "cafe.lock", "1.tmp", "1-18446744073709551616.tmp", "a" * 65))
        for path in personal:
            path.write_bytes(b"mine")
        for path in (requests / "early.lock", self.config / "usage-answers.sqlite", self.config / "homes-lost.42.tmp",
                     self.config / "dashboard-place.txt", self.config / "dashboard-place.tmp",
                     requests / "123-456-0.tmp", requests / ("b" * 64), self.config / ("once-words-" + "b" * 64 + ".spent")):
            path.touch()
        self.run_body(h.INSTALL, """
if (-not (Remove-PurgeRemainder (Get-Item (Join-Path $OwnedHome 'config')))) { throw 'retry' }
""")
        self.assertCountEqual([path for path in self.config.rglob("*") if path.is_file()], personal)
        for path in personal:
            self.assertEqual(path.read_bytes(), b"mine")
