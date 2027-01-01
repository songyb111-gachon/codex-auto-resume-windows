"""The shipped bootstrap and removal branch with only scratch homes and stand-ins."""
import test_setup_hunt as h


RECORD = ".codex-auto-resume-installing"


class Edition(h.Scratch):
    def select(self, before, after, expected):
        h.pick.installation(self.home, "1.2.0", after)
        (self.home / "app" / RECORD).touch()
        (self.home / RECORD).write_text(f"{before} running off 1.2.0", encoding="ascii")
        for name in ("codex-auto-resume.exe", "CodexAutoResume.exe", "car_core.dll"):
            path = self.home / "app/bin" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"stand-in")
        start = h.region(h.bootstrap, "$pending = Get-PendingInstall $installHome", "# ---")
        choose = h.region(h.bootstrap, "# ------------------------------------------------------ which edition", "# What gets installed.")
        return self.run_body(h.BOOT, """
$PluginRoot = $AppDir
$Update = $true
$CheckOnly = $Version = $Pick = $Force = $false
$Edition = ''
$ExitUnavailable = 12
function Step($Message) { Write-Host $Message }
""" + start + choose + "Write-Host $installed", expected=expected)

    def test_a_disagreement_is_not_permission_to_go_back(self):
        out = self.select("standard", "advanced", 12)
        self.assertIn("The previous installation did not finish.", out)
        self.assertNotIn("edition: standard", out)

    def test_a_change_back_to_standard_also_needs_confirmation_from_the_core(self):
        self.assertNotIn("edition: advanced", self.select("advanced", "standard", 12))

    def test_the_published_edition_and_version_are_used(self):
        out = self.select("advanced", "advanced", 0)
        self.assertIn("edition: advanced", out)
        self.assertIn("1.2.0", out)


class Purge(h.Scratch):
    staged = ".accounts-" + "ab12" * 8

    def setUp(self):
        super().setUp()
        for name in ("listed", "uninstall/install.ps1", ".owned-by-codex-auto-resume",
                     "app/bin/codex-auto-resume.exe"):
            path = self.home / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(b"fixture")

    def remove(self, code=0, purge=True):
        return self.run_body(h.INSTALL, h.Removal.prelude + h.Removal.tail,
                             expected=code, CASE="held" if purge else "missing")

    def test_purge_removes_staged_accounts_only_by_exact_name(self):
        for name in (self.staged, self.staged + "0", self.staged[:-1], ".accounts-" + "g" * 32):
            folder = self.home / name
            folder.mkdir()
            (folder / "saved.dat").touch()
        note = self.home / (self.staged + ".approved")
        note.touch()
        self.assertIn("Removed, including settings", self.remove())
        self.assertFalse((self.home / self.staged).exists())
        self.assertFalse(note.exists())
        self.assertEqual(len(list(self.home.glob(".accounts-*/saved.dat"))), 3)

    def test_a_held_sign_in_keeps_the_retry_and_blocks_success(self):
        path = self.home / self.staged / "nested/saved.dat"
        path.parent.mkdir(parents=True)
        path.touch()
        with path.open("rb"):
            out = self.remove(1)
        self.assertNotIn("Removed, including settings", out)
        self.assertIn(self.staged, out)
        self.assertTrue((self.home / "listed").exists())
        self.assertIn("Removed, including settings", self.remove())
        self.assertFalse(path.exists())

    def test_neither_the_folder_nor_its_children_can_redirect_a_purge(self):
        import _winapi
        outside = self.root / "elsewhere"
        outside.mkdir()
        saved = outside / "saved.dat"
        saved.write_bytes(b"keep")
        inner = self.home / (".accounts-" + "1" * 32)
        inner.mkdir()
        for junction in (self.home / self.staged, inner / "nested"):
            _winapi.CreateJunction(str(outside), str(junction))
        out = self.remove(1)
        self.assertNotIn("Removed, including settings", out)
        self.assertIn(self.staged, out)
        self.assertIn(inner.name, out)
        self.assertEqual(saved.read_bytes(), b"keep")

    def test_keep_data_keeps_the_sign_in(self):
        folder = self.home / self.staged
        folder.mkdir()
        (folder / "saved.dat").touch()
        self.remove(purge=False)
        self.assertTrue((folder / "saved.dat").exists())
