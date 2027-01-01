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

    def test_the_handover_names_the_manifest_of_an_installation_without_its_engine(self):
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
