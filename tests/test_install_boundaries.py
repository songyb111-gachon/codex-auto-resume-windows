"""Installation and version selection at interruption boundaries, in scratch homes only."""
import test_setup_hunt as h


class Boundaries(h.Scratch):
    def test_stop_before_conversion_calls_the_core_without_interpreter_options(self):
        core = self.home / "stand-in.ps1"
        core.write_text("""if (($args -join ' ') -ceq 'stop') {
    Set-Content -LiteralPath $env:STOPPED -Value 'stopped'
}
""", encoding="utf-8")
        stopped = self.home / "stopped"
        self.run_body(h.BOOT, r"""
function Join-Path($Path, $ChildPath) {
    if ($ChildPath -eq 'app\bin\codex-auto-resume.exe') { return $env:CORE }
    Microsoft.PowerShell.Management\Join-Path $Path $ChildPath
}
function Test-CurrentWatcherStopped { return Test-Path -LiteralPath $env:STOPPED }
if ((Stop-WatcherBeforeConversion -Home_ $OwnedHome -WaitSeconds 0) -ne $true) { throw 'still running' }
""", CORE=str(core), STOPPED=str(stopped))
        self.assertTrue(stopped.exists())

    def test_new_install_retries_still_know_they_created_the_database(self):
        got = self.run_body(h.INSTALL, h.Install.prelude + r"""
Remove-Item -LiteralPath $AppDir -Recurse
""" + h.Install.decision + r"""
[IO.File]::WriteAllText((Join-Path $OwnedHome 'config\state.sqlite'), 'partial')
""" + h.Install.decision + r"""
Write-Output ([IO.File]::ReadAllText($pendingPath))
$again = Get-PendingInstall $OwnedHome
Write-Output "$($again.Fresh) $($again.Keep)"
""")
        self.assertEqual(got.splitlines(), ["first stopped on ", "True False"])

    def test_saved_accounts_are_removed_before_the_change_is_retired(self):
        step = h.region(h.script, "        # A watcher stopped for this update", "    Set-DesktopShortcut\n")
        step = step.split("        exit 1\n    }\n", 1)[1]
        got = self.run_body(h.INSTALL, h.Install.prelude + """
$upgrade = $editionChange = $DeleteSavedAccounts = $true
$watcherWasRunning = $false
$claimedAside = @()
$PickUninstaller = 'unused'
$firstHere = $true
Save-PendingInstall -From advanced -Running $false -Version '1'
function Remove-SavedAccounts {
    param($Asked, $EditionChange, $Edition)
    if ($Asked -and $EditionChange -and $Edition -eq 'standard') { throw 'cut' }
}
try {
""" + step + """
    throw 'account removal was not reached'
} catch { if ($_.Exception.Message -ne 'cut') { throw } }
(Get-PendingInstall $OwnedHome).From
""")
        self.assertEqual(got.strip(), "advanced")

    def test_manifest_alone_is_the_same_installation_at_handover(self):
        (self.home / "runtime/python.exe").unlink()
        (self.home / ".codex-auto-resume-installing").write_text("first stopped on ", encoding="utf-8")
        (self.home / "app/.codex-auto-resume-installing").touch()
        import json
        # The bootstrap reads the manifest even without an engine. Exercise its actual
        # handover, including the empty version older installers still expect.
        hand = h.region(h.bootstrap, "        $mode = 'install'", "        Step ('Handing over")
        self.run_body(h.BOOT, h.Install.prelude + """
$unpacked = $OwnedHome
$foundVersion = [string](Get-InstalledVersion $OwnedHome)
$targetEdition = $foundEdition = 'standard'
$Force = $Pick = $NoStartup = $DeleteSavedAccounts = $false
$Update = $true
$plan = @{ Verdict='same' }
""" + hand)
        gate = json.loads((self.home / ".codex-auto-resume-expected.json").read_text(encoding="utf-8"))
        self.assertEqual(gate, dict(version="", edition="standard", manifest="0.6.29"))
        check = h.region(h.script, "$edition = Get-Edition -Src (Join-Path $Payload",
                         "$script:SetupClaim = Get-SetupClaim")
        body = h.Install.prelude + "$Payload = Join-Path $OwnedHome 'payload'\n$env:CODEX_AR_HANDOVER_UPDATE = 'update'\n" + check + "'passed'"
        self.assertIn("passed", self.run_body(h.INSTALL, body))
        # The same gated repair also works for a caller without a handover mode.
        self.assertIn("passed", self.run_body(h.INSTALL, body.replace("'update'", "'install'", 1)))
        manifest = self.home / "app/.codex-plugin/plugin.json"
        original = manifest.read_bytes()
        manifest.write_text('{"version":"0.6.28"}', encoding="ascii")
        self.run_body(h.INSTALL, body, expected=1)
        manifest.write_bytes(original)
        (self.home / "app/bin").mkdir()
        (self.home / "app/bin/codex-auto-resume.exe").touch()
        self.run_body(h.INSTALL, body, expected=1)
        self.run_body(h.INSTALL, body.replace("'update'", "'install'", 1), expected=1)

    def test_purge_includes_interrupted_sweeps(self):
        for name in ("app.old-20261227091500.sweep", "runtime.old-20261227091500.sweep",
                     "config.old-20261227091500.sweep"):
            path = self.home / name
            path.mkdir()
            (path / "file").touch()
        for name in ("listed", "uninstall/install.ps1", ".owned-by-codex-auto-resume",
                     "CodexAutoResumeSettings.exe", "app/bin/codex-auto-resume.exe",
                     "config/.owned-by-codex-auto-resume"):
            path = self.home / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
        self.run_body(h.INSTALL, h.Removal.prelude + h.Removal.tail, CASE="held")
        self.assertFalse((self.home / ".owned-by-codex-auto-resume").exists())
        self.assertEqual([p.name for p in self.home.glob("*.sweep")], ["config.old-20261227091500.sweep"])

    def test_install_stops_if_removal_note_cannot_be_retired(self):
        (self.home / ".codex-auto-resume-removing").write_text("unfinished", encoding="utf-8")
        got = self.run_body(h.INSTALL, h.Install.prelude + """
function Remove-OwnedItem { return $false }
try {
""" + h.Install.decision + """
'continued'
} catch { 'stopped' }
""")
        self.assertIn("stopped", got)

    def test_conversion_refusal_preserves_a_stopped_watcher(self):
        refuse = h.region(h.bootstrap, "            if ($converted -cnotlike 'converted *'",
                          "            if ($converted -clike 'converted *')")
        calls = self.home / "calls.txt"
        for stopped in ("true", "false"):
            self.run_body(h.BOOT, h.Pick.VOICE + """
function Step {}
function Remove-PickRecord {}
$ExitPickRefused = 15
$NoStartup = $false
$converted = 'failed'
$pickWatcherStopped = $%s
""" % stopped + refuse, expected=15)
            # A keep-state repair can itself start the watcher when Run is on.
            if stopped == "true":
                self.assertFalse(calls.exists())
        self.assertEqual(calls.read_text(encoding="utf-8").splitlines(), ["setup --keep-state"])

    def test_unconfirmed_update_retries_a_previously_running_watcher(self):
        success = h.region(h.script, "    # The new setup has run:", "    foreach ($name in @($PickRecord,")
        finish = h.region(h.script, "    Write-Host 'or use Start Menu > Codex Auto Resume.'", "    exit 0\n} finally")
        got = self.run_body(h.INSTALL, h.Install.prelude + """
$upgrade = $watcherWasRunning = $watcherUnconfirmed = $true
$SkipStartup = $true
Save-PendingInstall -Version '1' -From standard -Running $true
""" + success + finish + """
Write-Output "pending=$([bool](Get-PendingInstall $OwnedHome))"
""" + h.Install.decision + h.Install.args + """
Write-Output ($setupArgs -join ' ')
$watcherUnconfirmed = $false
""" + success + finish)
        # The version is in place: nothing is unfinished, and another version may be picked.
        self.assertIn("pending=False", got)
        self.assertIn("setup --keep-state --no-startup", got)
        self.assertNotIn("--watcher-was-stopped", got)
        self.assertFalse((self.home / ".codex-auto-resume-installing").exists())
