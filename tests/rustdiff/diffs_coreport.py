"""Seat coreport: the command line's engine calls, its watcher run and its cancel's notice on the Rust core.

Each case runs one command line through the reference (v0.6.26's `cli.main`, on the tag's package) and through
car-core-stub's `cli` entry (car-bin's `SystemOutside`, whose engine calls are car-watcher `cliengine` now), in one
scratch profile with one planted engine: a copy of car-fake-codex in `<profile>\\OpenAI\\Codex\\bin\\<hex>\\codex.exe`
(the official location of a profile whose LOCALAPPDATA it is), named with `--codex-exe`. The reference's real-engine
guard stays on (refguard.py: CODEX_AUTO_RESUME_CODEX_EXE at a missing path; the process list the tag's own with every
row outside the scratch profile left out, seat coreport2); the stub's
too (CAR_NO_REAL_ENGINE, a private registry, CAR_NO_REAL_TOAST, CAR_NO_REAL_IPC, CAR_NO_POWER_ACTION). Discovery
without a named engine is advcodex.py's subject alone (refguard DISCOVERY_SUBJECTS), so it is not run here.

Compared: the lines the engine calls write (`status`' engine and compatibility lines, `doctor`'s lines up to the Codex
home, `compat --live` whole, as text and as JSON with its clock read out), the lines `app.backend()` logs, the exit
codes where nothing unported decides them, `run --once`'s exit code and log with no engine, and the toast a notice's
Cancel raises (the reference's `notify.show_content` is a recorder; the stub's toast is refused and counted).
The pairing with the app, the Restart Manager, the history and the notification action are not ported in the stub's
Outside (GROUNDWORK "Seat coreport"): `doctor`'s lines after the Codex home are left out.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import unittest

from rustdiff import core, diffs, reference

HELP_OK = "Usage: codex queue [OPTIONS] --thread <THREAD> --message <TEXT>\n"
HELP_CHANGED = "Usage: codex queue [OPTIONS] --session <SESSION>\n"
VERSION = "codex-cli 0.155.0"
KEY = "a" * 64
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"
# The compatibility data the Rust side carries: the stub reads this checkout's, so the reference is handed the same file.
DATA = core.ROOT / "src" / "codex_auto_resume" / "data" / "codex_compat.json"

# The reference's command line, with Windows' toast a recorder (no toast reaches this PC from a reference run).
CLI = r'''
import sys
from codex_auto_resume import config
if config.installed_home() is not None:
    raise SystemExit("the reference must run from a source tree, never an installed one")
# The compatibility data both sides read is this checkout's (argv[1], taken out again): it is published between releases
# (sequence 15 after v0.6.26's 14), so what is compared is what each side says of the same data, whichever it is.
from pathlib import Path
from codex_auto_resume.compat import files
files.load_bundled.__defaults__ = (Path(sys.argv.pop(1)),)
# Seat coreport2: the process list is the tag's own with every row outside the scratch profile left out (refguard's
# documented way), as the stub's CAR_NO_REAL_ENGINE leaves this PC's Codex out of its list: both read the app closed.
import os
from codex_auto_resume.codex import pairing
_PROFILE = os.path.normcase(os.path.realpath(os.environ["LOCALAPPDATA"]))
_named = pairing.processes_named.__car_refguard_original__
pairing.processes_named = lambda names, families: [
    row for row in _named(names, families) if isinstance(row.get("path"), str)
    and os.path.normcase(os.path.realpath(row["path"])).startswith(_PROFILE + os.sep)]
pairing.package_roots = lambda family: []
from codex_auto_resume import notify
shown = []
def _show(content, silent=False):
    shown.append(dict(content).get("title"))
    return True
notify.show_content = _show
from codex_auto_resume import cli
code = cli.main(sys.argv[1:])
sys.stderr.write("TOASTS %d\n" % len(shown))
sys.exit(code)
'''

# One waiting interruption in a home, written by the tag's own store (tests/test_stale_cancel.py's).
WAITING = r'''
import sys
from codex_auto_resume import config
from codex_auto_resume.store import Store
paths = config.Paths(sys.argv[1])
paths.ensure()
with Store(paths.state_dir) as store:
    store.set_enabled(True, 90.0)
    store.register({"thread_id": %r, "turn_id": "0a1b2c3d-0002-7000-8000-000000000002", "completed_at": 110.0,
                    "started_at": 105.0, "ordinal": 2, "interruption_id": %r, "reset_at": 150.0,
                    "limit_type": "codex.primary", "uncertain": False, "category": "usage_limit"}, 100.0)
''' % (THREAD, KEY)

STAMP = re.compile(r"^\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] (\([a-z_-]+, pid \d+\) )?")


def fake_binary() -> Path:
    return core.target_dir() / "release" / "car-fake-codex.exe"


class CliEngineBase(diffs.Base):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        if not fake_binary().is_file():
            raise AssertionError("not built: car-fake-codex (run.py --build)")

    def setUp(self):
        super().setUp()
        self.place = self.profile("profile")
        self.engine = self.plant({"version": {"stdout": VERSION + "\n"}, "help": {"stdout": HELP_OK}})

    def plant(self, script: dict, hexname: str = "abcdef0123456789") -> Path:
        folder = self.place / "OpenAI" / "Codex" / "bin" / hexname
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copy2(fake_binary(), folder / "codex.exe")
        (folder / "fake.json").write_text(json.dumps(script), encoding="utf-8")
        return (folder / "codex.exe").resolve()

    def homes(self):
        return self.place / "home-reference", self.place / "home-rust"

    def environment(self) -> dict:
        found = reference.scratch_environment(self.place)
        found.update({"CAR_NO_REAL_ENGINE": "1", "CAR_NO_REAL_IPC": "1", "CAR_NO_POWER_ACTION": "1",
                      "CAR_NO_REAL_TOAST": str(self.place / "toasts.txt"),
                      "CAR_NO_REAL_REGISTRY": str(self.place / "registry"),
                      "CODEX_HOME": str(self.place / "codex")})
        return found

    def both(self, *argv, named=True):
        """(reference, rust): each a dict of code, stdout lines, log lines and toasts, each side on a home of its own."""
        (self.place / "codex").mkdir(exist_ok=True)
        out = []
        for side, home in zip(("reference", "rust"), self.homes()):
            words = ["--home", str(home), "--quiet", "--codex-home", str(self.place / "codex")]
            if named:
                words += ["--codex-exe", str(self.engine)]
            words += list(argv)
            if side == "reference":
                done = reference.run(CLI, str(DATA), *words, profile=self.place)
                found = re.findall(rb"TOASTS (\d+)", done.stderr)
                toasts = int(found[-1]) if found else None
            else:
                record = self.place / "toasts.txt"
                record.unlink(missing_ok=True)
                done = core.stub("cli", *words, environment=self.environment(), cwd=self.place)
                toasts = len(record.read_text(encoding="utf-8").splitlines()) if record.exists() else 0
            out.append({"code": done.returncode, "out": self.lines(done.stdout, home), "toasts": toasts,
                        "log": self.log(home), "err": done.stderr[-3000:]})
        return out

    def lines(self, data: bytes, home: Path) -> list:
        text = data.decode("utf-8", "replace").replace("\r\n", "\n")
        # each folder in both its spellings (diffs.spellings): as handed, and as resolved where TEMP is 8.3
        named = [(path, "<home>") for path in diffs.spellings(home)]
        named += [(path, "<profile>") for path in diffs.spellings(self.place)]
        for path, word in named:
            text = text.replace(path, word).replace(json.dumps(path)[1:-1], word)
        return text.splitlines()

    def log(self, home: Path) -> list:
        path = home / "logs" / "auto-resume.log"
        if not path.exists():
            return []
        return [STAMP.sub("", line) for line in self.lines(path.read_bytes(), home)]

    @staticmethod
    def starting(lines, *prefixes):
        return [line for line in lines if line.startswith(prefixes)]

    @staticmethod
    def engine_log(lines):
        return [line for line in lines if line.startswith(("engine ", "the ChatGPT app was asked"))]


class StatusDiff(CliEngineBase):
    def test_a_named_engine_that_passes(self):
        theirs, mine = self.both("status")
        for key in ("code",):
            self.assertEqual(mine[key], theirs[key], mine["err"])
        lines = ("codex engine", "engine version", "compatibility")
        self.assertEqual(self.starting(mine["out"], *lines), self.starting(theirs["out"], *lines))
        self.assertTrue(self.starting(theirs["out"], "codex engine     : <profile>"), theirs["out"])
        self.assertEqual(self.engine_log(mine["log"]), self.engine_log(theirs["log"]))
        self.assertEqual(len(self.engine_log(theirs["log"])), 1, theirs["log"])

    def test_engines_that_fail_their_checks_and_none_at_all(self):
        cases = {"version_fails": {"version": {"stdout": "", "code": 1}, "help": {"stdout": HELP_OK}},
                 "version_odd": {"version": {"stdout": "something else\n"}, "help": {"stdout": HELP_OK}},
                 "queue_changed": {"version": {"stdout": VERSION + "\n"}, "help": {"stdout": HELP_CHANGED}},
                 "help_fails": {"version": {"stdout": VERSION + "\n"}, "help": {"stdout": "", "code": 2}},
                 "unicode": {"version": {"stdout": "codex-cli 0.155.0 \u2014 \u00e9\n"}, "help": {"stdout": HELP_OK}}}
        for name, script in cases.items():
            with self.subTest(name):
                shutil.rmtree(self.place / "home-reference", ignore_errors=True)
                shutil.rmtree(self.place / "home-rust", ignore_errors=True)
                self.engine = self.plant(script, hexname="f" * 16 if name == "unicode" else "abcdef0123456789")
                theirs, mine = self.both("status")
                lines = ("codex engine", "engine version")
                self.assertEqual(self.starting(mine["out"], *lines), self.starting(theirs["out"], *lines))
                self.assertEqual(self.engine_log(mine["log"]), self.engine_log(theirs["log"]))
                self.assertEqual(mine["code"], theirs["code"])
        with self.subTest("none"):
            theirs, mine = self.both("status", named=False)
            self.assertEqual(self.starting(mine["out"], "codex engine"), self.starting(theirs["out"], "codex engine"))
            self.assertIn("unavailable (Configured codex.exe does not exist)", "\n".join(theirs["out"]))
        with self.subTest("named_but_missing"):
            self.engine = self.place / "OpenAI" / "Codex" / "bin" / "0000" / "codex.exe"
            theirs, mine = self.both("status")
            self.assertEqual(self.starting(mine["out"], "codex engine"), self.starting(theirs["out"], "codex engine"))


class DoctorDiff(CliEngineBase):
    def head(self, lines):
        """The lines up to the Codex home's: what the engine, its live check and the report decide."""
        found = []
        for line in lines:
            if line.startswith(("codex home", "ChatGPT app", "watcher mutex")):
                break
            found.append(line)
        return found

    def test_a_named_engine_that_passes(self):
        theirs, mine = self.both("doctor")
        self.assertEqual(self.head(mine["out"]), self.head(theirs["out"]), mine["err"])
        self.assertIn("compatibility    : structurally_compatible (checked now)", theirs["out"])
        self.assertEqual(self.engine_log(mine["log"]), self.engine_log(theirs["log"]))

    def test_an_engine_that_fails_ends_the_check_the_same_way(self):
        self.engine = self.plant({"version": {"stdout": "", "code": 1}, "help": {"stdout": HELP_OK}})
        theirs, mine = self.both("doctor")
        # The app is looked for once the engine failed: both read it closed (this PC's left out on both).
        self.assertEqual(self.head(mine["out"])[:1], self.head(theirs["out"])[:1])


class CompatLiveDiff(CliEngineBase):
    CLOCK = ("checked_at", "fetched_at", "age_seconds", "expires_in")

    def stripped(self, value):
        if isinstance(value, dict):
            return {key: self.stripped(item) for key, item in value.items() if key not in self.CLOCK}
        if isinstance(value, list):
            return [self.stripped(item) for item in value]
        return value

    def test_the_live_view_as_json_and_as_text(self):
        theirs, mine = self.both("compat", "--live", "--json")
        self.assertEqual(mine["code"], theirs["code"], mine["err"])
        view = json.loads("\n".join(theirs["out"]))
        self.assertEqual((view["overall"], view["live"]), ("structurally_compatible", True))
        self.assertEqual(view["data"]["bundled_sequence"], json.loads(DATA.read_text(encoding="utf-8"))["sequence"])
        self.assertEqual(self.stripped(json.loads("\n".join(mine["out"]))), self.stripped(view))
        theirs, mine = self.both("compat", "--live")
        self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])

    def test_the_live_view_of_an_engine_that_fails(self):
        self.engine = self.plant({"version": {"stdout": VERSION + "\n"}, "help": {"stdout": HELP_CHANGED}})
        theirs, mine = self.both("compat", "--live", "--json")
        self.assertEqual(mine["code"], theirs["code"], mine["err"])
        self.assertEqual(self.stripped(json.loads("\n".join(mine["out"]))),
                         self.stripped(json.loads("\n".join(theirs["out"]))))
        theirs, mine = self.both("compat", "--live", named=False)
        self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])


class ImportDiff(CliEngineBase):
    """`compat --import FILE` (car-control SystemHost::compat_import): what it says, its exit code and the cache it
    writes (read without its clock), for a document that passes, one that is refused, one that is not there and one
    that is not JSON; and the next status's engine line, which reads that cache."""

    def document(self, **extra):
        bundled = json.loads(DATA.read_text(encoding="utf-8"))
        value = {"format": bundled["format"], "sequence": bundled["sequence"] + 5,
                 "published_at": "2026-09-18T00:00:00Z", "expires_at": "2099-06-01T00:00:00Z", "min_product": "0.6.4",
                 "requires_signature": False, "engines": [], "advisories": []}
        value.update(extra)
        return value

    def cache(self, home):
        path = home / "config" / "compat-cache.json"
        if not path.exists():
            return None
        found = json.loads(path.read_text(encoding="utf-8"))
        found.pop("fetched_at", None)
        return found

    def test_documents_that_pass_and_that_are_refused(self):
        claim = {"state": "VERIFIED", "evidence": ["docs/evidence/loaded-thread-delivery.json"]}
        cases = {"verified": json.dumps(self.document(engines=[{"version": VERSION, "capabilities": {
                     "engine_present": claim, "exact_thread_recovery": claim}}])),
                 "advisory": json.dumps(self.document(advisories=[{
                     "id": "CAR-2026-0100", "match": {"version_gte": "0.0.0"}, "state": "INCOMPATIBLE",
                     "capabilities": ["exact_thread_recovery"], "reason": "queue_interface_changed"}])),
                 "unknown_format": "{}", "not_json": "{not json", "unicode": json.dumps(self.document(
                     advisories=[], engines=[], published_at="2026-09-18T00:00:00Z", min_product="0.6.4é"))}
        for name, text in cases.items():
            with self.subTest(name):
                for home in self.homes():
                    shutil.rmtree(home, ignore_errors=True)
                download = self.place / ("%s.json" % name)
                download.write_text(text, encoding="utf-8")
                theirs, mine = self.both("compat", "--import", str(download), named=False)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(self.cache(self.homes()[1]), self.cache(self.homes()[0]))
                if name == "verified":
                    self.assertTrue([line for line in theirs["out"] if line.startswith("imported registry data")],
                                    theirs["out"])
                theirs, mine = self.both("status")
                lines = ("codex engine", "engine version", "compatibility")
                self.assertEqual(self.starting(mine["out"], *lines), self.starting(theirs["out"], *lines))
        with self.subTest("missing"):
            theirs, mine = self.both("compat", "--import", str(self.place / "nothing.json"), named=False)
            self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])


class RunOnceDiff(CliEngineBase):
    def test_run_once_with_no_engine_fails_closed(self):
        theirs, mine = self.both("run", "--once", named=False)
        self.assertEqual(theirs["code"], 1, theirs["err"])
        self.assertEqual(mine["code"], theirs["code"], mine["err"])
        for line in ("initialising Codex adapter failed", "no submission was made"):
            self.assertTrue([each for each in theirs["log"] if line in each], theirs["log"])
            self.assertEqual([each for each in mine["log"] if line in each],
                             [each for each in theirs["log"] if line in each])
        for home in self.homes():
            self.assertTrue((home / "logs" / "errors.log").is_file(), home)
        self.assertEqual((mine["toasts"], theirs["toasts"]), (0, 0))


class CancelDiff(CliEngineBase):
    def state_of(self, home: Path):
        connection = sqlite3.connect(home / "config" / "state.sqlite")
        try:
            return connection.execute("SELECT state FROM interruptions WHERE interruption_id = ?", (KEY,)).fetchone()
        finally:
            connection.close()

    def test_a_notices_cancel_raises_one_toast(self):
        for home in self.homes():
            done = reference.run(WAITING, str(home), profile=self.place)
            self.assertEqual(done.returncode, 0, done.stderr[-2000:])
        uri = "codex-auto-resume:cancel?i=%s" % KEY
        theirs, mine = self.both("activate", uri, named=False)
        self.assertEqual(theirs["code"], 0, theirs["err"])
        self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
        self.assertEqual(theirs["toasts"], 1)
        self.assertEqual(mine["toasts"], theirs["toasts"], "the cancelled notice is raised as Windows' toast")
        self.assertEqual(self.state_of(self.homes()[1]), self.state_of(self.homes()[0]))
        theirs, mine = self.both("activate", uri, named=False)
        self.assertEqual((mine["code"], mine["out"], mine["toasts"]), (theirs["code"], theirs["out"], theirs["toasts"]))


if __name__ == "__main__":
    unittest.main()
