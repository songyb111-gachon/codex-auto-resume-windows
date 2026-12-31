"""The two ends of the older-version claims the v0.6.27 final's notes make, run whole in scratch (seat oldproof).

tests/test_rust_oldup.py runs every earlier version's own update to the Rust core, but from v0.5.x only a put-back after a
failed Rust setup, and tests/test_rust_updown.py goes down only to v0.6.26 (and converts the state for v0.6.14 and v0.6.10
without installing them). These two run what was left:

* v0.5.7 -> Rust, succeeding. v0.5.x has no update check, so a person runs the new Setup exe, which runs the archive's
  install\\install.ps1 over the home. v0.5.7 is installed first by the v0.5.7 tag's own install\\install.ps1, and filled by
  the tag's own code (settings off their defaults, one recovery in each of its store's states, one conversation off), so
  the home is v0.5.7's: schema 2, its settings file. After the update, the Rust core reads the home as v0.6.26 reads a
  copy of it taken before (its bridge's settings, pending-all and history, and `pending --all --json`), and every byte
  of config\\, logs\\ and accounts\\ is as it was.
* Rust -> v0.6.15, Install another version... The Dashboard runs the installed bootstrap (<home>\\app\\scripts\\
  bootstrap.ps1, src/gui/DashboardVersions.cs) with `-Versions`, then `-Pick 0.6.15 -Edition Standard -Force`. The
  bootstrap converts the state to schema 4 through the installed core (Convert-StateForOlder), stops the Rust watcher,
  removes the Apps entry v0.6.15 does not have, and runs v0.6.15's own installer (the tag's src\\setup\\python\\install.ps1).
  v0.6.15's own store then reads the state as it reads v0.6.26's own conversion of the same home: every record, the
  waiting ones still waiting; the settings file is byte for byte the one the person had.

Each runs on tests/test_rust_install.py's Scratch, with its double and its stand-ins (the registry a JSON file,
test-only lock and object names, Codex and the outside gate stood in), and tests/test_rust_oldup.py's network (a
function named Invoke-WebRequest answering from a folder). Three things stand in beyond those, each said where it is:
the older versions' archives hold the tag's installer and manifest but the double's engine (as python_stage's v0.6.26
does); the installed release.json loses v0.6.15's pinned digest, as this archive is not the published one (the
published sidecar beside it is checked instead); and the double's `downgrade-state` hands the words to the built Rust
core (CAR_DOUBLE_DOWNGRADE_CORE), which really converts the state - the double's own converts nothing, and the real core
in app\\bin would also answer the pick's `remove-entry`, which writes HKCU.

Nothing here shows a window, reaches the network, or touches the real install.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _folder in (ROOT / "scripts" / "build", ROOT / "tests"):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

import install_double  # noqa: E402
import make_release  # noqa: E402
import released  # noqa: E402
from rustdiff import rust_settings  # noqa: E402
import test_rust_install as base  # noqa: E402
import test_rust_oldup as oldup  # noqa: E402
import test_rust_updown as updown  # noqa: E402

V057, V0615 = "v0.5.7", "v0.6.15"
# Where each tag keeps its installer.
INSTALLER = {V057: "install/install.ps1", V0615: "build/install/install.ps1"}
NO_CODEX = updown.NO_CODEX
GUARDS = {"CAR_NO_REAL_" + name: "1" for name in ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK",
                                                  "REGISTRY", "TOAST", "IPC")}
SETTINGS_057 = {"max_recovery_attempts": 7, "retry_timing": "conservative", "detection_lookback_hours": 12.0,
                "notifications": False}

# v0.5.7's own code, filling its home: settings off their defaults, one record in each state its store knows (the
# waiting ones are the waiting recoveries, the rest the history), a conversation switched off.
FILL_057 = r'''
import json, sqlite3, sys
from pathlib import Path
from codex_auto_resume import config, store as stores
from codex_auto_resume.store import Store
home, settings, thread, other = Path(sys.argv[1]), json.loads(sys.argv[2]), sys.argv[3], sys.argv[4]
paths = config.Paths(home)
paths.ensure()
config.update_settings(paths, settings)
turn = lambda index: "0a1b2c3d-0002-7000-8000-%012d" % index
key = lambda index: ("%02x" % (index + 1)) * 32
states = sorted(stores.STATES)
with Store(paths.state_dir) as store:
    store.set_enabled(True, 100.0)
    for index, state in enumerate(states):
        store.register({"thread_id": thread, "turn_id": turn(index), "completed_at": 110.0 + index,
                        "started_at": 105.0, "ordinal": index, "interruption_id": key(index),
                        "reset_at": 4102444800.0, "limit_type": "x", "uncertain": index % 2 == 1,
                        "category": "usage_limit"}, 100.0 + index)
    store.set_thread_enabled(other, False)
db = sqlite3.connect(paths.state_dir / "state.sqlite")
for index, state in enumerate(states):
    db.execute("UPDATE interruptions SET state=?, submitted_at=?, cancel_requested=? WHERE interruption_id=?",
               (state, None if state in stores.WAITING else 101.0, 1 if state == "cancelled" else 0, key(index)))
db.commit()
db.close()
with Store(paths.state_dir) as store:
    rows = store.all_records()
loaded = config.load_settings(paths)
print(json.dumps({"records": len(rows), "waiting": sorted(stores.WAITING), "states": sorted(row["state"] for row in rows),
                  "settings": {name: loaded[name] for name in settings}}))
'''


def compose_older(text: str, lock: str) -> str:
    """An earlier tag's installer with test_rust_install's stand-ins in place of those of its functions it has (an
    earlier one has fewer: no outside gate, no Apps entry), and its install lock renamed."""
    text = text.replace("\r\n", "\n")
    for name, body in base.STAND_INS.items():
        pattern = re.compile(r"^function %s \{\n.*?^\}\n" % re.escape(name), re.M | re.S)
        text = pattern.sub(lambda _: body, text, count=1)
    if text.count(base.INSTALL_LOCK) != 1:
        raise AssertionError("the installer names the install lock %d times" % text.count(base.INSTALL_LOCK))
    for reach in ("Get-CodexCli", "Invoke-Codex"):
        if base.STAND_INS[reach] not in text:
            raise AssertionError("the installer's %s is not stood in" % reach)
    return text.replace(base.INSTALL_LOCK, "'" + lock + "'").replace("\n", "\r\n")


def older_stage(folder: Path, tag: str, lock: str) -> Path:
    """`tag`'s standard archive as its release laid it out, as far as its installer and every bootstrap's Test-Archive
    look: the tag's own installer and manifest, a real Python as its runtime, and the double as its engine (as
    test_rust_install.python_stage's v0.6.26)."""
    stage = folder / ("python-" + tag)
    app = stage / "payload" / "app"
    (app / ".codex-plugin").mkdir(parents=True)
    (app / ".codex-plugin" / "plugin.json").write_bytes(oldup.tag_file(tag, ".codex-plugin/plugin.json"))
    (app / "src" / "codex_auto_resume").mkdir(parents=True)
    (app / "src" / "codex_auto_resume" / "__init__.py").write_text("# %s\n" % tag, encoding="utf-8")
    (app / "src" / "codex_auto_resume" / "mcpserver.py").write_text("# %s\n" % tag, encoding="utf-8")
    (app / "mcp").mkdir()
    (app / "mcp" / "codex-auto-resume-mcp.exe").write_bytes(base.window(b"mcp " + tag.encode()))
    (app / ".mcp.json").write_text("{}", encoding="utf-8")
    install_double.shim(app / "scripts" / "plugin_setup.py", "engine")
    base.copy_python(stage / "payload" / "runtime")
    (stage / "payload" / "CodexAutoResumeSettings.exe").write_bytes(base.window(tag.encode()))
    (stage / "payload" / "codex-auto-resume.ico").write_bytes(tag.encode() + b" icon")
    (stage / "install").mkdir()
    installer = oldup.tag_file(tag, INSTALLER[tag]).decode("utf-8-sig")
    (stage / "install" / "install.ps1").write_bytes(b"\xef\xbb\xbf" + compose_older(installer, lock).encode("utf-8"))
    (stage / "Install.cmd").write_bytes(oldup.tag_file(tag, INSTALLER[tag].replace("install.ps1", "Install.cmd")))
    return stage


SKIP = updown.SKIP


@unittest.skipIf(SKIP, SKIP or "")
class OlderEnds(unittest.TestCase):
    said = base.InstallerProofs.said
    assert_rust_installed = base.InstallerProofs.assert_rust_installed
    # updown's v0.6.26, installed by its own installer and filled through its own code.
    install = updown.UpAndDown.install
    v0626 = updown.UpAndDown.v0626

    def setUp(self):
        self.work = tempfile.TemporaryDirectory(prefix="car-rust-oldproof-")
        self.scratch = base.Scratch(Path(self.work.name))
        self.addCleanup(self.work.cleanup)
        self.addCleanup(self.scratch.stop)

    def env(self, **extra) -> dict:
        return dict(GUARDS, CODEX_AUTO_RESUME_CODEX_EXE=NO_CODEX, **extra)

    # ------------------------------------------------------------------------------------- v0.5.7 -> Rust
    def test_v057_updates_to_the_rust_core_by_its_setup_keeping_settings_and_state(self):
        """G1: v0.5.7, installed by its own installer and filled by its own code, then the Rust archive's installer as
        the Setup exe runs it. It ends 0 with the Rust core installed and its watcher running; config\\, logs\\ and
        accounts\\ are the bytes v0.5.7 left; and the Rust core reads them as v0.6.26 reads them."""
        words = self.env(CAR_DOUBLE_ENGINE_SETUP_WORDS=oldup.V05_SETUP_WORDS)
        done = self.scratch.install(older_stage(self.scratch.folder, V057, self.scratch.lock), **words)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Installed and running.", done.stdout)
        self.assertEqual(self.scratch.calls("engine")[-2:], ["setup", "doctor"], "v0.5.7's own setup words")
        self.assertEqual(self.scratch.running_as(), "python", self.said(done))
        home = self.scratch.home
        filled = released.run(V057, FILL_057, home, json.dumps(SETTINGS_057), updown.THREAD, updown.OTHER)
        self.assertGreaterEqual(filled["records"], 15)
        self.assertEqual(filled["settings"], SETTINGS_057)
        self.assertEqual(oldup.tag_file(V057, ".codex-plugin/plugin.json"),
                         (home / "app" / ".codex-plugin" / "plugin.json").read_bytes())
        (home / updown.LOG).write_text(updown.log_of(home) + updown.LOG_LINE, encoding="utf-8")
        kept = self.scratch.snapshot()
        self.assertIn("config/settings.json", kept)
        self.assertEqual(updown_schema(home), 2)
        copy = updown.copy_home(home, self.scratch.folder / "read-before")
        expected = updown.reading(self.scratch, "standard", "python", copy)
        self.assert_filled(expected, filled)

        stage = base.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(stage, "-Silent", **words)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Updated. Your settings and pending recoveries were kept.", done.stdout)
        self.assertIn("[ok] The previous watcher stopped", done.stdout)
        self.assertIn("stop", self.scratch.calls("engine"), "v0.5.7's own engine stops its watcher")
        self.assertIn("setup --keep-state", self.scratch.calls("core"))
        self.assert_rust_installed("standard", stage)
        self.assertEqual(list(self.scratch.registered()["entries"]), [base.ENTRY["standard"]],
                         "one entry in Add or remove programs, which v0.5.7 never had")
        self.assertEqual(self.scratch.snapshot(), kept, "settings, state and logs carried unchanged")
        found = updown.reading(self.scratch, "standard", "rust", home)
        for name in expected:
            # The settings v0.6.26 has not are there, off, and nothing else is read otherwise (rust_settings.ADDITIONS).
            read = rust_settings.project(found[name]) if name == "settings" else found[name]
            self.assertEqual(read, expected[name], "the Rust core reads %s otherwise than v0.6.26" % name)

    def assert_filled(self, reading: dict, filled: dict) -> None:
        """v0.6.26's reading of the v0.5.7 home holds what v0.5.7's code put there - so that two equal readings are
        equal in something."""
        settings = reading["settings"]["settings"]
        for name, value in SETTINGS_057.items():
            self.assertEqual(settings[name], value, name)
        rows = reading["pending-all"]["pending"]
        self.assertEqual(len(rows), filled["records"])
        self.assertTrue(any(row["state"] in filled["waiting"] and not row["terminal"] for row in rows),
                        "a waiting recovery")
        self.assertTrue(any(row["terminal"] for row in rows), "a final one")
        self.assertTrue(reading["history"]["history"])
        self.assertEqual(len(reading["cli pending --all --json"]), len(rows))

    # ------------------------------------------------------------------------------------- Rust -> v0.6.15
    def test_install_another_version_takes_the_rust_core_down_to_v0615_keeping_everything(self):
        """From the Rust installation, its own bootstrap as Install another version... runs it: `-Versions` offers
        v0.6.15 (older, its state converted first), `-Pick 0.6.15 -Edition Standard -Force` installs it. v0.6.15's
        store reads every record, the waiting ones waiting, exactly as it reads v0.6.26's own conversion of the same
        home; its watcher runs on it; the settings file is the person's, byte for byte; the Apps entry is gone."""
        self.v0626("standard")
        home = self.scratch.home
        before = updown.copy_home(home, self.scratch.folder / "before-update")
        rust = base.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.scratch.install(rust, "-Silent", **self.env())
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.scratch.running_as(), "rust", self.said(done))
        kept = updown.files(home)

        # GitHub: the list (v0.6.27-alpha is what the Rust stage says it is) and v0.6.15's archive with its sidecar.
        files = self.scratch.folder / "github"
        files.mkdir()
        name = oldup.rust_release.archive_name("standard", "0.6.15")
        make_release.write_archive(older_stage(self.scratch.folder, V0615, self.scratch.lock), files / name)
        make_release.write_sidecar(files / name)
        oldup.release_list(self.scratch.folder / "releases.json",
                           [("v0.6.27-alpha", True), ("v0.6.26", False), ("v0.6.16", False), ("v0.6.15", False)])
        self.installed_bootstrap()

        listed = self.bootstrap("-Versions")
        self.assertEqual(listed.returncode, 0, self.said(listed))
        self.assertIn("version: 0.6.15 standard offered older,release,convert3", listed.stdout)

        picked = self.bootstrap("-Pick 0.6.15 -Edition Standard -Force", CAR_DOUBLE_WATCHER_SCHEMA="4",
                                CAR_DOUBLE_DOWNGRADE_CORE=str(updown.CORE["standard"]))
        self.assertEqual(picked.returncode, 0, self.said(picked))
        self.assertIn("pick: offered older,release,convert3", picked.stdout)
        self.assertRegex(picked.stdout, r"pick: state converted \d+ ")
        self.assertIn("Archive contents verified as Codex Auto Resume v0.6.15", picked.stdout)
        self.assertIn("pick: installed 0.6.15 standard", picked.stdout)
        self.assertIn("downgrade-state --to 4 --stop-watcher", self.scratch.calls("core"))
        self.assertEqual(json.loads((home / "app" / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8")),
                         json.loads(oldup.tag_file(V0615, ".codex-plugin/plugin.json")))
        self.assertFalse((home / "app" / "bin").exists())
        self.assertEqual(self.scratch.registered()["entries"], {}, "v0.6.15 has no entry, and none is left behind")
        self.assertFalse((home / "uninstall").exists(), "nor the uninstaller kept for it")
        self.assertIn("watcher-launcher.py", self.scratch.registered()["run"])
        self.assertEqual(self.scratch.running_as(), "python", "v0.6.15's watcher runs on the converted state")

        now = updown.files(home)
        self.assertEqual(now["config/settings.json"], kept["config/settings.json"], "the person's settings")
        # The conversion keeps the state as it was beside it (Convert-StateForOlder: "A copy of it as it is now is kept
        # beside it"), and makes nothing else.
        self.assertEqual(updown.made(kept, now), ["config/state.v5-backup-<stamp>.sqlite"])
        self.assertEqual({name: data for name, data in updown.unopened(now).items() if name in kept},
                         updown.unopened(kept), "every file nothing of the product rewrites")
        self.assertTrue(now[updown.LOG].startswith(kept[updown.LOG]), "the log's lines")
        theirs = updown.copy_home(before, self.scratch.folder / "python-to-4")
        updown.ok(updown.reference(self.scratch, "standard", updown.CLI, "--home", theirs, "--quiet", "downgrade-state",
                                   "--to", 4, "--stop-watcher", home=theirs), "v0.6.26's downgrade-state")
        ours = released.run(V0615, released._READ_STATE, home / "config", 4102444800.0, "")
        expected = released.run(V0615, released._READ_STATE, theirs / "config", 4102444800.0, "")
        self.assertEqual(ours.get("version"), 4, ours)
        self.assertEqual(ours, expected)
        self.assertGreaterEqual(len(ours["records"]), 20)
        waiting = {key for key, row in ours["records"].items() if row["state"].startswith("waiting")}
        self.assertTrue(waiting, "waiting recoveries are still waiting")
        self.assertEqual(ours["disabled"], [updown.OTHER])

    def installed_bootstrap(self) -> None:
        """The installation's own bootstrap and release.json with the network's reach stood in (test_rust_oldup's
        BOOTSTRAP_STAND_INS and lock); v0.6.15's pinned digest is the published archive's, not this one's, so it
        goes, and the sidecar published beside the archive checks it."""
        scripts = self.scratch.home / "app" / "scripts"
        text = (scripts / "bootstrap.ps1").read_bytes().decode("utf-8-sig")
        self.assertEqual(text.replace("\r\n", "\n"),
                         (ROOT / "scripts" / "bootstrap.ps1").read_bytes().decode("utf-8-sig").replace("\r\n", "\n"),
                         "the Rust archive installs this checkout's bootstrap")
        (scripts / "bootstrap.ps1").write_bytes(b"\xef\xbb\xbf" + oldup.compose_bootstrap(text, self.scratch.lock)
                                                .encode("utf-8"))
        release = json.loads((scripts / "release.json").read_text(encoding="utf-8"))
        self.assertIn("0.6.15", release["sha256"])
        del release["sha256"]["0.6.15"]
        (scripts / "release.json").write_text(json.dumps(release, indent=2), encoding="utf-8")

    def bootstrap(self, words: str, **extra) -> subprocess.CompletedProcess:
        """The installed bootstrap with `words`, as the Dashboard runs it, the network standing in."""
        script = str(self.scratch.home / "app" / "scripts" / "bootstrap.ps1").replace("'", "''")
        runner = self.scratch.folder / "run-bootstrap.ps1"
        runner.write_bytes(b"\xef\xbb\xbf" + (oldup.NETWORK + "\n& '%s' %s\nexit $LASTEXITCODE\n" % (script, words))
                           .replace("\n", "\r\n").encode("utf-8"))
        return subprocess.run([str(base.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                               "Bypass", "-File", str(runner)], cwd=str(self.scratch.folder),
                              env=self.scratch.env(CAR_OLDUP_CALLS=str(self.scratch.folder / "requests.log"),
                                                   CAR_OLDUP_LATEST="0.6.26",
                                                   CAR_OLDUP_LIST=str(self.scratch.folder / "releases.json"),
                                                   CAR_OLDUP_FILES=str(self.scratch.folder / "github"),
                                                   **self.env(**extra)),
                              stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8", errors="replace",
                              timeout=900, creationflags=base.NO_WINDOW)


def updown_schema(home: Path) -> int:
    import sqlite3
    store = sqlite3.connect("file:%s?mode=ro" % (home / "config" / "state.sqlite").as_posix(), uri=True)
    try:
        return store.execute("PRAGMA user_version").fetchone()[0]
    finally:
        store.close()


if __name__ == "__main__":
    unittest.main()
