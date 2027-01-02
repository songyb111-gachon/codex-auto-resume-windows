"""Updates to the Rust core from versions older than v0.6.26.

tests/test_rust_install.py proves v0.6.26 -> Rust and back; scripts/build/rust_legacy_bootstraps.py proves that every published
bootstrap from v0.5.2 finds the Rust archive under the name it builds, accepts its layout, and reaches the core through
car-legacy. This module runs what an earlier version's own update runs, whole, against the Rust archive:

* the earlier bootstraps (each tag's own scripts/bootstrap.ps1, release.json and plugin.json, from git), started as their
  Dashboards start them - v0.6.10's `-Update` (finals only, the installer's switches as a list), v0.6.11's `-Version`
  (the pre-release its check offered), v0.6.15's `-Pick ... -Edition` (Install another version...), v0.6.25's
  `-Update -AskFirst` (the installer window, its answer on stdin) - over an installation that says it is that version;
* a migration from v0.5.7 that has to put the Python version back (its setup fails, or the payload is found incomplete
  after the watcher was stopped): v0.5.x's plugin_setup.py has no `--keep-state` (argparse refuses it with 2).

Everything the earlier code would reach outside the scratch is stood in, as tests/test_rust_install.py stands in the
installers' (its Scratch, its double, its registry file, its test-only lock and object names): the network is a
function named Invoke-WebRequest (the bootstraps' own testing seam: a function of that name stands in for the cmdlet,
and Invoke-BoundedWebRequest carries it into its runspace) answering from a local folder, the streamed download's
.NET request is made unavailable so the download takes the cmdlet path, the outside gate answers "run here", the policy
read answers "none", and the install lock's name is the scratch's. The earlier code knows none of the CAR_NO_REAL_*
guards, so nothing here lets it reach the real HKCU, the real home, the real CODEX_HOME or the real watcher: every path
it is given is the scratch's, and every registry write it would make goes through the double's file.

Nothing here shows a window, reaches the network, or touches the real install.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _folder in (ROOT / "scripts" / "build", ROOT / "tests"):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

import make_release  # noqa: E402
import rust_release  # noqa: E402
import test_rust_install as base  # noqa: E402

OWNER_REPO = "songyb111-gachon/codex-auto-resume-windows"
LOCK = "'Local\\CodexAutoResume.Install'"
# v0.5.x's plugin_setup.py `setup`: these two options and no other (scripts/plugin_setup.py at v0.5.0..v0.5.7).
V05_SETUP_WORDS = "--no-startup,--replace-existing"

# The earlier bootstraps' reach outside the scratch, stood in where a tag has the function.
BOOTSTRAP_STAND_INS = {
    "Resolve-OutsideRun": "function Resolve-OutsideRun { return $null }\n",
    "Find-PackagedAncestor": "function Find-PackagedAncestor { return $null }\n",
    "Invoke-Outside": "function Invoke-Outside { throw 'the outside gate is not here' }\n",
    "New-DownloadRequest": "function New-DownloadRequest { throw 'no .NET request here' }\n",
    "Get-PolicyInForce": "function Get-PolicyInForce { return $false }\n",
}

# The network: GitHub's answers, from the scratch's folder. A HEAD to releases/latest ends on the tag CAR_OLDUP_LATEST
# names; the list of releases is CAR_OLDUP_LIST; a download is the file of that name in CAR_OLDUP_FILES; anything else
# is no network at all. Every request is a line in CAR_OLDUP_CALLS.
NETWORK = r"""
function global:Invoke-WebRequest {
    param([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing, [switch]$PassThru,
          [int]$MaximumRedirection, [int]$TimeoutSec, [string]$Method)
    Add-Content -LiteralPath $env:CAR_OLDUP_CALLS -Value (([string]$Method) + ' ' + $Uri) -Encoding UTF8
    $site = 'https://github.com/__REPO__/'
    $base = New-Object psobject
    $response = New-Object psobject
    if ($Method -eq 'Head' -and $Uri -ceq ($site + 'releases/latest')) {
        $final = [Uri]($site + 'releases/tag/v' + $env:CAR_OLDUP_LATEST)
    } elseif ($Uri.StartsWith('https://api.github.com/repos/__REPO__/releases?', [StringComparison]::Ordinal)) {
        $final = [Uri]$Uri
        $response | Add-Member -MemberType NoteProperty -Name Content -Value ([IO.File]::ReadAllText($env:CAR_OLDUP_LIST))
    } elseif ($OutFile -and $Uri.StartsWith($site + 'releases/download/', [StringComparison]::Ordinal)) {
        $file = Join-Path $env:CAR_OLDUP_FILES $Uri.Substring($Uri.LastIndexOf('/') + 1)
        if (-not (Test-Path -LiteralPath $file)) { throw ('404 Not Found: ' + $Uri) }
        Copy-Item -LiteralPath $file -Destination $OutFile
        $final = [Uri]'https://release-assets.githubusercontent.com/github-production-release-asset/1'
    } else {
        throw 'the network is not there'
    }
    $base | Add-Member -MemberType NoteProperty -Name ResponseUri -Value $final
    $response | Add-Member -MemberType NoteProperty -Name BaseResponse -Value $base
    return $response
}
""".replace("__REPO__", OWNER_REPO)


def compose_bootstrap(text: str, lock: str) -> str:
    """A tag's bootstrap with BOOTSTRAP_STAND_INS in place of those of its functions it has and its install lock renamed."""
    text = text.replace("\r\n", "\n")
    for name, body in BOOTSTRAP_STAND_INS.items():
        pattern = re.compile(r"^function %s \{\n.*?^\}\n" % re.escape(name), re.M | re.S)
        text = pattern.sub(lambda _: body, text, count=1)
    if "Invoke-WebRequest" not in text:
        raise AssertionError("the bootstrap asks no Invoke-WebRequest: nothing stands in for its network")
    return text.replace(LOCK, "'" + lock + "'").replace("\n", "\r\n")


def tag_file(tag: str, path: str) -> bytes:
    return subprocess.run(["git", "-C", str(ROOT), "show", "%s:%s" % (tag, path)], capture_output=True, check=True,
                          creationflags=base.NO_WINDOW).stdout


def plugin_tree(folder: Path, tag: str, edition: str, lock: str) -> Path:
    """The plugin Codex holds at `tag`: its scripts/bootstrap.ps1 (composed), release.json and manifest, and for the
    advanced edition its package's folder (how a bootstrap tells the tree's edition)."""
    tree = folder / ("plugin-" + tag)
    (tree / "scripts").mkdir(parents=True)
    (tree / ".codex-plugin").mkdir()
    bootstrap = tag_file(tag, "scripts/bootstrap.ps1").decode("utf-8-sig")
    (tree / "scripts" / "bootstrap.ps1").write_bytes(b"\xef\xbb\xbf" + compose_bootstrap(bootstrap, lock).encode("utf-8"))
    (tree / "scripts" / "release.json").write_bytes(tag_file(tag, "scripts/release.json"))
    (tree / ".codex-plugin" / "plugin.json").write_bytes(tag_file(tag, ".codex-plugin/plugin.json"))
    if edition == "advanced":
        (tree / "src" / "codex_auto_resume_advanced").mkdir(parents=True)
        (tree / "src" / "codex_auto_resume_advanced" / "__init__.py").write_text("# ADVANCED-EDITION-CODE\n",
                                                                                 encoding="utf-8")
    return tree


def rust_archive_stage(folder: Path, edition: str, release: str, lock: str) -> Path:
    """tests/test_rust_install.py's rust_stage at `release`: the Rust archive staged by rust_release.py from the cargo
    build, the stub core in the core's place, P6's host stand-in, the installer's reach outside the home stood in."""
    work = folder / ("rust-in-%s-%s" % (edition, release))
    work.mkdir(parents=True, exist_ok=True)
    (work / "window.exe").write_bytes(base.window(b"rust " + edition.encode()))
    shutil.copyfile(base.RELEASE["standard"] / "python.exe", work / "launcher.exe")
    stage = rust_release.stage_edition(folder / ("rust-%s-%s" % (edition, release)), edition, release,
                                       bins=base.RELEASE[edition], legacy=base.RELEASE["standard"],
                                       window=work / "window.exe", launcher=work / "launcher.exe",
                                       host=base.RELEASE["standard"] / "pythonw.exe")
    base.copy_python(stage / "payload" / "app" / "bin", host=True)
    shutil.copyfile(base.RELEASE["standard"] / base.PROOF_CORE, stage / "payload" / "app" / "bin" / "codex-auto-resume.exe")
    shutil.copyfile(base.RELEASE["standard"] / base.PROOF_SETUP,
                    stage / "payload" / "app" / "bin" / "codex-auto-resume-setup.exe")
    installer = stage / "install" / "install.ps1"
    installer.write_bytes(base.compose(installer.read_bytes().decode("utf-8"), lock).encode("utf-8"))
    return stage


def publish(files: Path, stage: Path, edition: str, release: str) -> str:
    """The stage as GitHub serves a release's assets: the archive under the name every bootstrap builds, and its
    sidecar. The archive's name."""
    name = rust_release.archive_name(edition, release)
    make_release.write_archive(stage, files / name)
    make_release.write_sidecar(files / name)
    return name


def release_list(path: Path, releases: list) -> None:
    """GitHub's list of releases, newest first, with each one's assets: both editions' archives and sidecars."""
    entries = []
    for tag, prerelease in releases:
        assets = []
        for edition in ("standard", "advanced"):
            name = rust_release.archive_name(edition, tag[1:])
            assets += [{"name": name}, {"name": name + ".sha256"}]
        entries.append({"tag_name": tag, "draft": False, "prerelease": prerelease, "assets": assets})
    path.write_text(json.dumps(entries), encoding="utf-8")


def set_schema(path: Path, schema: int) -> None:
    store = sqlite3.connect(path)
    try:
        store.execute("PRAGMA user_version = %d" % schema)
        store.commit()
    finally:
        store.close()


def before_entries(version: str) -> bool:
    """Whether `version` is older than v0.6.17, the first to keep an uninstaller and write an Apps entry."""
    numbers = tuple(int(part) for part in re.match(r"^(\d+)\.(\d+)\.(\d+)", version).groups())
    return numbers < (0, 6, 17) or version.startswith("0.6.17-")


SKIP = base.SKIP


@unittest.skipIf(SKIP, SKIP or "")
class OlderVersionProofs(unittest.TestCase):
    said = base.InstallerProofs.said
    v0626_installed = base.InstallerProofs.v0626_installed
    assert_rust_installed = base.InstallerProofs.assert_rust_installed

    def setUp(self):
        self.work = tempfile.TemporaryDirectory(prefix="car-rust-oldup-")
        self.scratch = base.Scratch(Path(self.work.name))
        self.addCleanup(self.work.cleanup)
        self.addCleanup(self.scratch.stop)
        self.files = self.scratch.folder / "github"
        self.files.mkdir()
        self.calls = self.scratch.folder / "requests.log"

    def older_installed(self, version: str, edition: str, state: int, advanced: int = 0) -> None:
        """An installation that is `version`: v0.6.26's files (its own installer, the double's engine and watcher) with
        that version's manifest and its schemas - and, below v0.6.17, which had neither, no uninstaller kept in the
        home and no entry in Add or remove programs."""
        self.v0626_installed(edition)
        home = self.scratch.home
        manifest = home / "app" / ".codex-plugin" / "plugin.json"
        manifest.write_text(json.dumps({"name": "codex-auto-resume", "version": version}), encoding="utf-8")
        set_schema(home / "config" / "state.sqlite", state)
        if advanced:
            set_schema(home / "config" / "advanced" / "advanced.sqlite", advanced)
        if before_entries(version):
            shutil.rmtree(home / "uninstall")
            registry = self.scratch.registered()
            registry["entries"] = {}
            self.scratch.registry.write_text(json.dumps(registry), encoding="utf-8")
        self.assertEqual(self.scratch.running_as(), "python")

    def bootstrap(self, tree: Path, words: str, latest: str, answer: str = "") -> subprocess.CompletedProcess:
        """The tree's bootstrap with `words`, as its Dashboard runs it, the network standing in; `answer` is the line
        the installer window writes to its stdin (-AskFirst)."""
        script = str(tree / "scripts" / "bootstrap.ps1").replace("'", "''")
        runner = self.scratch.folder / "run-bootstrap.ps1"
        runner.write_bytes(b"\xef\xbb\xbf" + (NETWORK + "\n& '%s' %s\nexit $LASTEXITCODE\n" % (script, words))
                           .replace("\n", "\r\n").encode("utf-8"))
        return subprocess.run([str(base.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                               "Bypass", "-File", str(runner)], cwd=str(self.scratch.folder),
                              env=self.scratch.env(CAR_OLDUP_CALLS=str(self.calls), CAR_OLDUP_LATEST=latest,
                                                   CAR_OLDUP_LIST=str(self.scratch.folder / "releases.json"),
                                                   CAR_OLDUP_FILES=str(self.files)),
                              input=answer + "\n", capture_output=True, encoding="utf-8", errors="replace",
                              timeout=900, creationflags=base.NO_WINDOW)

    def requests(self) -> list:
        return self.calls.read_text(encoding="utf-8-sig").splitlines() if self.calls.is_file() else []

    def update_from(self, tag: str, edition: str, release: str, words: str, latest: str, listed: list,
                    state: int, advanced: int = 0, answer: str = "") -> subprocess.CompletedProcess:
        """`tag` installed, the Rust `release` published, and `tag`'s own bootstrap run with `words`: it ends 0 with
        the Rust version installed and running from the new home, the person's files as they were, one entry."""
        self.older_installed(tag[1:], edition, state, advanced)
        kept = self.scratch.snapshot()
        stage = rust_archive_stage(self.scratch.folder, edition, release, self.scratch.lock)
        name = publish(self.files, stage, edition, release)
        release_list(self.scratch.folder / "releases.json", listed)
        tree = plugin_tree(self.scratch.folder, tag, edition, self.scratch.lock)
        done = self.bootstrap(tree, words, latest, answer)
        self.assertEqual(done.returncode, 0, self.said(done))
        downloads = [line for line in self.requests() if "/releases/download/" in line]
        self.assertEqual(sorted(downloads), sorted([
            " https://github.com/%s/releases/download/v%s/%s" % (OWNER_REPO, release, name),
            " https://github.com/%s/releases/download/v%s/%s.sha256" % (OWNER_REPO, release, name)]),
            "the archive this version builds the name of, and its sidecar: %s" % self.requests())
        self.assertIn("Archive contents verified as Codex Auto Resume v" + release, done.stdout)
        self.assertIn("Updated. Your settings and pending recoveries were kept.", done.stdout)
        self.assertIn("[ok] The previous watcher stopped", done.stdout)
        self.assertIn("stop", self.scratch.calls("engine"), "the earlier version's own engine stops its watcher")
        self.assertIn("setup --keep-state", self.scratch.calls("core"))
        self.assert_rust_installed(edition, stage)
        manifest = json.loads((self.scratch.home / "app" / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["version"], release)
        self.assertEqual(list(self.scratch.registered()["entries"]), [base.ENTRY[edition]],
                         "one entry in Add or remove programs, this edition's")
        self.assertEqual(self.scratch.snapshot(), kept, "settings, state, logs and accounts carried unchanged")
        return done

    def test_v0610s_update_installs_the_rust_final(self):
        """G2 (v0.6.0-v0.6.10): HEAD releases/latest, finals only, the installer's switches as a list, no Apps entry,
        state schema 3."""
        done = self.update_from("v0.6.10", "standard", "0.6.27", "-Update", "0.6.27",
                                [("v0.6.27", False), ("v0.6.27-beta", True), ("v0.6.26", False)], state=3)
        self.assertIn("update: available 0.6.10 0.6.27", done.stdout)
        self.assertFalse([line for line in self.requests() if "api.github.com" in line], "v0.6.10 reads no list")

    def test_v0611s_version_installs_the_rust_beta_its_check_offered(self):
        """G4 (v0.6.11-beta.2-v0.6.12-alpha.2): -Version, the pre-release its check offered while v0.6.26 is the
        newest final, after asking latest and the list again."""
        self.update_from("v0.6.11", "standard", "0.6.27-beta", "-Version 0.6.27-beta", "0.6.26",
                         [("v0.6.27-beta", True), ("v0.6.27-alpha", True), ("v0.6.26", False)], state=4)

    def test_v0615s_pick_installs_the_rust_advanced_edition(self):
        """G5 (v0.6.12-v0.6.17): Install another version... -Pick with the row's edition, the advanced one; the list
        read page by page; advanced state schema 3."""
        done = self.update_from("v0.6.15", "advanced", "0.6.27", "-Pick 0.6.27 -Edition Advanced", "0.6.27",
                                [("v0.6.27", False), ("v0.6.27-beta", True), ("v0.6.26", False)], state=4,
                                advanced=3)
        self.assertIn("pick: installed 0.6.27 advanced", done.stdout)

    def test_v0625s_update_with_its_question_installs_the_rust_final(self):
        """G7 (v0.6.22-v0.6.26-beta.2): -Update -AskFirst as the installer window runs it, the yes on stdin; the
        streamed download's .NET request unavailable, so the cmdlet path; the outside gate standing in; an Apps entry
        before and after."""
        done = self.update_from("v0.6.25", "standard", "0.6.27", "-Update -AskFirst", "0.6.27",
                                [("v0.6.27", False), ("v0.6.27-beta", True), ("v0.6.26", False)], state=5,
                                answer="install")
        self.assertIn("update: available 0.6.25 0.6.27", done.stdout)
        self.assertIn("ask: install v0.6.27", done.stdout)

    def v057_migrating(self) -> dict:
        self.older_installed("0.5.7", "standard", 2)
        return self.scratch.snapshot()

    def test_a_failed_migration_from_v057_puts_it_back_with_the_setup_it_takes(self):
        """Undo-Migration: v0.5.x has no --keep-state, so its put-back runs plain `setup`, the line v0.5.x's own repair
        ran; `setup --keep-state` was refused with 2, read as done, and left the start at sign-in and the link handler
        on the removed Rust programs with no watcher running."""
        kept = self.v057_migrating()
        rust = base.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", CAR_DOUBLE_FAIL="core:setup",
                                    CAR_DOUBLE_ENGINE_SETUP_WORDS=V05_SETUP_WORDS)
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("[ok] The Python version that was installed here was put back as it was", done.stdout)
        self.assertIn("[ok] Its watcher was started again", done.stdout)
        self.assertEqual([said for said in self.scratch.calls("engine") if said.startswith("setup")][-1], "setup")
        self.assertEqual(self.scratch.running_as(), "python", self.said(done))
        registry = self.scratch.registered()
        self.assertIn("watcher-launcher.py", registry["run"])
        self.assertIn("watcher-launcher.py", registry["protocol"])
        self.assertEqual(registry["entries"], {}, "v0.5.7 had no entry, and none is left behind")
        self.assertFalse((self.scratch.home / "uninstall").exists())
        self.assertTrue((self.scratch.home / "app" / "src" / "codex_auto_resume" / "__init__.py").is_file())
        self.assertEqual(self.scratch.snapshot(), kept)

    def test_an_incomplete_payload_starts_v057s_watcher_again_with_the_setup_it_takes(self):
        """Start-StoppedWatcher: an update stopped after the watcher was (here: the payload has no icon) starts v0.5.7's
        watcher again with plain `setup`; `setup --keep-state` was refused, and recovery stayed off."""
        kept = self.v057_migrating()
        rust = base.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        (rust / "payload" / "codex-auto-resume.ico").unlink()
        done = self.scratch.install(rust, "-Silent", CAR_DOUBLE_ENGINE_SETUP_WORDS=V05_SETUP_WORDS)
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("Payload is incomplete: codex-auto-resume.ico", done.stdout)
        self.assertIn("[ok] The previous watcher stopped", done.stdout)
        self.assertIn("[ok] The watcher was started again", done.stdout)
        self.assertEqual(self.scratch.calls("engine")[-1], "setup")
        self.assertEqual(self.scratch.running_as(), "python", self.said(done))
        self.assertIn("watcher-launcher.py", self.scratch.registered()["run"])
        self.assertEqual(self.scratch.snapshot(), kept)


class SetupWordsTests(unittest.TestCase):
    """The double's stand-in for an older parser refuses as argparse does, so the proofs above can fail."""

    def test_the_double_refuses_a_word_the_older_engine_does_not_know(self):
        with tempfile.TemporaryDirectory(prefix="car-rust-oldup-words-") as folder:
            environment = base.Scratch(Path(folder)).env(CAR_DOUBLE_ENGINE_SETUP_WORDS=V05_SETUP_WORDS)
            done = subprocess.run([sys.executable, str(base.DOUBLE), "--role", "engine", "setup", "--keep-state"],
                                  env=environment, capture_output=True, encoding="utf-8", timeout=120,
                                  creationflags=base.NO_WINDOW, stdin=subprocess.DEVNULL)
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertIn("unrecognized arguments: --keep-state", done.stderr)


if __name__ == "__main__":
    unittest.main()
