"""The published Rust programs and this tree's, each on what the other wrote (the door of v0.6.31, both ways).

test_published_updown goes through the installers: every published final installed, updated to this tree, taken back.
Its home is always first written by the published program. Here the same programs, out of the same pinned archives,
start on the same scratch home in both orders, so what only this tree writes is read by v0.6.27 and later as well:

* both editions: settings with an extra Codex home, a recovery in every state, one postponed, a one-time message, the
  files the watcher host writes (its status file among them);
* the advanced edition: a capability armed and kept on, a scheduled message with the home it belongs to, one that
  waits for its next try after a send that never left, a saved account, a row of the Cloud recovery ledger.

Each program answers status, pending, history and doctor; the second changes a setting and cancels one recovery; the
first reads that; then each one's watcher runs on the home. Nothing is lost, nothing is sent, no form is raised. What
one of the two cannot know stands in DIFFERENCES with its reason; any other difference fails.

The setup program of each archive is asked before each change of version, as "Install another version" asks it, with a
stand-in install.ps1 and a stand-in Codex; the one-file Setup exes are only read: each carries the pinned archive.

Every program runs in rust_smoke_archive's environment: scratch folders, every guard, no engine. No command that writes
a registration (install, uninstall, setup, activate) is ever started, and none that opens a window.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile
import time
import unittest
import zipfile

import published_updown as pub
import rust_smoke_archive as smoke  # noqa: E402  (published_updown puts scripts/build on the path)

STATE = "config/state.sqlite"
ADVANCED = "config/advanced/advanced.sqlite"
FORMS = {"standard": {STATE: 5}, "advanced": {STATE: 5, ADVANCED: 9}}
MESSAGE = "Please continue after the break."
WORDS = ("Look at the results at nine.", "Try this one again.")
THREADS = ("0a1b2c3d-0004-7000-8000-000000000001", "0a1b2c3d-0004-7000-8000-000000000002")
CLOUD_THREAD = "0a1b2c3d-0004-7000-8000-000000000003"
RETURNED = "5e" * 32
CLOUD = "c1" * 32
ARMED = {"compat_report": True, "prompt_queue": False}  # and whether it is kept on through a new Codex
QUIET = dict(show_tray=False, notifications=False, notification_card=False, status_file=True)
EDITION_REFUSED = 14
CLAIM = ".setup-claim"
OWNED = ".owned-by-codex-auto-resume"
CSC = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"

# What a published program before `since` cannot know: the answer it is in, the field (as `flat` names it), the reason.
# This tree knows all of it, whatever number it still carries.
DIFFERENCES = (
    ("settings", r"settings\.allow_agent_created_threads", "0.6.30",
     "the setting is new; an older version keeps the file without it and asks the turn's trigger as it always did"),
    ("status", r"status\.settings\.allow_agent_created_threads", "0.6.30", "the same setting, in the status answer"),
    ("status", r"status\.advanced\.prompt_revision", "0.6.29",
     "the mark by which a window sees that the message list changed; an older one reads the list again without it"),
    ("status", r"status\.advanced\.prompt_revision", "0.6.31",
     "the mark counts the time of the next try too, and each version compares it only with its own"),
    ("status", r"status\.advanced\.due_prompts", "0.6.31", "the number of messages that are due is new"),
    ("advanced-prompts", r"prompts\[2\]\.retry_at", "0.6.31",
     "a send that never left waits a minute or more for its next try; an older version reads the row as one that waits "
     "to be sent, tries it at its next look with the same guards, and leaves the time as it stands"),
)

# install.ps1, for these tests: what it was started with. Nothing of an installation is in it.
INSTALLER = r"""$said = foreach ($name in 'CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME', 'CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE', 'CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN') {
    $value = [Environment]::GetEnvironmentVariable($name)
    if ($null -eq $value) { '-' } else { $value }
}
[IO.File]::WriteAllLines((Join-Path (Split-Path -Parent $PSScriptRoot) 'handed.txt'), [string[]]$said)
exit 0
"""
CODEX = "static class Codex { static int Main() { return 0; } }"


def flat(value, path=""):
    """{path: leaf}: a row of a list goes by its own id where it has one, so one missing row is one difference."""
    if isinstance(value, dict):
        items = [("." + name if path else name, each) for name, each in value.items()]
    elif isinstance(value, list):
        def name(index, each):
            found = [each[key] for key in ("interruption_id", "prompt_id", "id", "key") if key in each] \
                if isinstance(each, dict) else []
            return found[0] if found else index
        items = [("[%s]" % name(index, each), each) for index, each in enumerate(value)]
    else:
        return {path: value}
    found = {path: type(value).__name__}
    for name, each in items:
        found.update(flat(each, path + name))
    return found


class Program:
    """One archive, unpacked: its version, and what of it stands in an installation's root."""
    def __init__(self, folder, archive, edition, version):
        self.version, self.root, self.newest = version, folder, False
        with zipfile.ZipFile(archive) as bundle:
            marker = json.loads(bundle.read(smoke.MARKER))
            if (marker["version"], marker["edition"]) != (version, edition):
                raise AssertionError(f"wrong handover in {archive}: {marker}")
            bundle.extractall(folder)
        (folder / "install/install.ps1").write_text(INSTALLER, encoding="utf-8")
        self.names = [entry.name for entry in (folder / "payload").iterdir()]

    def __str__(self):
        return "this tree" if self.newest else "v" + self.version

    def knows(self, since):
        return self.newest or pub.legacy.order(self.version) >= pub.legacy.order(since)


def moved(source, target, seconds=20):
    """Windows holds a program that just ended for a moment."""
    deadline = time.monotonic() + seconds
    while True:
        try:
            source.replace(target)
            return
        except PermissionError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.25)


class World(unittest.TestCase):
    """One edition, one published version, one order: a scratch PC of its own."""
    def run_order(self, edition, published, down):
        self.edition = edition
        started = time.monotonic()
        with tempfile.TemporaryDirectory(prefix="car-pubprog-") as folder:
            self.folder = Path(folder)
            self.env = smoke.environment(self.folder, os.environ)
            for name in smoke.REDIRECTED:
                if name != smoke.CODEX_EXE:
                    Path(self.env[name]).mkdir(parents=True, exist_ok=True)
            self.home = self.folder / "home"
            self.home.mkdir()
            (self.home / OWNED).write_text("Created by codex-auto-resume.\n", encoding="utf-8")
            smoke.write_runtime_record(self.home)
            tree = pub.release.version()
            old = Program(self.folder / "published", published[1], edition, published[0])
            new = Program(self.folder / "tree", pub.release.OUT / pub.release.archive_name(edition, tree), edition, tree)
            new.newest = True
            # This tree's setup program installs in its own process. Its proof build runs the stand-in in its place.
            import test_rust_install as proofs
            shutil.copyfile(proofs.RELEASE["standard"] / proofs.PROOF_SETUP, new.root / "payload/app/bin/codex-auto-resume-setup.exe")
            self.tree, self.watching = new, None
            first, second = (new, old) if down else (old, new)
            self.label = f"{edition} v{old.version}: {first} writes, {second} goes on"
            self.used = set()
            try:
                self.trip(first, second)
            except AssertionError as problem:
                raise AssertionError(f"{self.label}: {problem}") from problem
            finally:
                if self.watching and self.watching.poll() is None:
                    self.watching.kill()
                    self.watching.wait(30)
                print(f"{self.label}: {time.monotonic() - started:.1f}s", flush=True)
        return self.used

    # ---------------------------------------------------------------- the programs
    @contextmanager
    def installed(self, program):
        """`program`'s files at the installation's root, as an install leaves them; the person's files stay."""
        for name in program.names:
            moved(program.root / "payload" / name, self.home / name)
        self.now = program
        try:
            yield
        finally:
            for name in program.names:
                moved(self.home / name, program.root / "payload" / name)

    def start(self, words, env=None, **options):
        env = env or self.env
        problems = smoke.environment_problems(dict(env, **{smoke.CODEX_EXE: self.env[smoke.CODEX_EXE]}), self.folder)
        self.assertEqual(problems, [], "refused to start a program")
        return subprocess.run([str(word) for word in words], cwd=self.folder, env=env, capture_output=True,
                              encoding="utf-8", errors="replace", creationflags=smoke.NO_WINDOW, timeout=180, **options)

    def core(self, *words, codes=(0,), **options):
        done = self.start([self.home / "app/bin/codex-auto-resume.exe", *words], **options)
        self.assertIn(done.returncode, codes, f"{self.now} {words}: {done.stdout[-2000:]}{done.stderr[-2000:]}")
        return done.stdout

    def ask(self, *requests):
        """The bridge as the Dashboard asks it: {command: its answer}, every one of them ok."""
        lines = "".join(json.dumps(dict(id=index, command=command, argument=argument)) + "\n"
                        for index, (command, argument) in enumerate(requests))
        found = {}
        for line in self.core("bridge", "--home", self.home, "serve", input=lines).splitlines():
            answer = json.loads(line)
            reply = answer["reply"]
            self.assertTrue(reply.pop("ok"), (self.now.version, requests[answer["id"]], reply))
            result = reply.get("result", reply)
            self.assertFalse(isinstance(result, dict) and result.get("refusal"), (self.now.version, requests[answer["id"]], result))
            found[requests[answer["id"]][0]] = result
        self.assertEqual(len(found), len(requests))
        return found

    def watch(self):
        """This version's own watcher host on the home, until its first look is over, ended by its own `stop`."""
        log = self.home / "logs/auto-resume.log"
        mark = log.stat().st_size if log.is_file() else 0
        status = self.home / "config/status.json"
        other = status.read_bytes() if status.is_file() else None
        self.assertEqual(smoke.environment_problems(self.env, self.folder), [])
        self.watching = process = subprocess.Popen(
            [str(self.home / "app/bin/CodexAutoResume.exe"), "--home", str(self.home), "run"], cwd=self.folder, env=self.env,
            creationflags=smoke.NO_WINDOW, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline and process.poll() is None:
            watcher = self.ask(("status", None))["status"]["status"]["watcher"]
            if watcher["running"] and watcher["last_tick_at"]:
                break
            time.sleep(0.5)
        else:
            self.fail(f"{self.now}'s watcher made no look (exit {process.poll()}): {self.log(mark)}")
        self.core("--home", self.home, "stop")
        self.assertEqual(process.wait(60), 0, self.log(mark))
        self.assertIn("stop requested; watcher exiting", self.log(mark))
        self.assertTrue(status.is_file(), f"{self.now}'s watcher keeps the status file")
        self.assertNotEqual(status.read_bytes(), other, f"{self.now}'s watcher writes over the other's status file")
        self.assertIsInstance(json.loads(status.read_bytes()), dict)

    def log(self, mark=0):
        path = self.home / "logs/auto-resume.log"
        return path.read_bytes()[mark:].decode("utf-8", "replace")[-3000:] if path.is_file() else "no log"

    # ---------------------------------------------------------------- what is on the disk
    def tables(self):
        """Every row of both stores, by table; their forms on the way."""
        found = {}
        for path, form in FORMS[self.edition].items():
            with closing(sqlite3.connect((self.home / path).as_uri() + "?mode=ro", uri=True)) as db:
                self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], form, path)
                self.assertEqual(db.execute("PRAGMA integrity_check").fetchone()[0], "ok", path)
                db.row_factory = sqlite3.Row
                for (name,) in db.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT GLOB 'sqlite_*'"
                                          " ORDER BY name").fetchall():
                    found[path, name] = [dict(row) for row in db.execute(f'SELECT * FROM "{name}" ORDER BY rowid')]
        return found

    def keep_sent(self, before, when):
        """No send happened: every recovery and message is there, and none was claimed, launched or counted."""
        now = self.tables()

        def sends(tables):
            rows = {row["interruption_id"]: {name: row[name] for name in ("submitted_at", "attempt_count", "retry_count")}
                    for row in tables[STATE, "interruptions"]}
            for name, key, fields in (("prompts", "prompt_id", ("words", "launching_at", "sent_at", "sent_count")),
                                      ("records", "record_id", ("claimed_at", "claims", "queue_id"))):
                rows.update({(name, row[key]): {field: row[field] for field in fields}
                             for row in tables.get((ADVANCED, name), ())})
            return rows, len(tables.get((ADVANCED, "spend"), ()))

        self.assertEqual(sends(now), sends(before), when)
        states, waiting = pub.recovery_states()
        self.assertEqual({row["interruption_id"]: row["state"] for row in now[STATE, "interruptions"] if row["state"] in waiting},
                         {row["interruption_id"]: row["state"] for row in before[STATE, "interruptions"] if row["state"] in waiting},
                         when)
        return now

    # ---------------------------------------------------------------- what a person's home holds
    def fill(self):
        """By this version's own bridge wherever a command writes it. Recoveries found in Codex, a send that came back
        and the Cloud ledger have no command: those rows are set as the writers named below leave them."""
        from test_published_updown import seed

        extra = self.folder / "extra"
        extra.mkdir()
        (extra / "state_5.sqlite").touch()
        self.ask(("update", dict(QUIET, codex_homes=[dict(path=str(extra), alias="Work")], max_recovery_attempts=7,
                                 theme="dark", interface_language="ko", custom_message="Please carry on.")))
        self.core("--home", self.home, "--quiet", "enable")
        self.watch()
        self.rows = seed(self.home / STATE, None if self.now is self.tree else self.now.version)
        self.wait = self.rows["waiting_for_app"]
        self.ask(("postpone", dict(self.wait, minutes=120)), ("once-words", dict(self.wait, text=MESSAGE)))
        if self.edition == "advanced":
            self.fill_advanced()

    def fill_advanced(self):
        for capability, keep_on in ARMED.items():
            listing = self.ask(("advanced-list", {}))["advanced-list"]
            row = next(each for each in listing["capabilities"] if each["id"] == capability)
            self.ask(("advanced-arm", dict(capability=capability, state="armed", keep_on=keep_on, revision=row["revision"],
                                           generation=listing["generation"], warnings=row["warnings"], engine_version=None)))
        generation = self.ask(("advanced-list", {}))["advanced-list"]["generation"]
        for index, (thread, words) in enumerate(zip(THREADS, WORDS)):
            request = dict(thread_id=thread, words=words, trigger="at_time", at=time.time() + 86400 * (3 + index),
                           generation=generation)
            if self.now.knows("0.6.29"):
                request["request_id"] = f"{index + 1:032x}"
            self.ask(("advanced-prompt-add", request))
        now = int(time.time())
        with closing(sqlite3.connect(self.home / ADVANCED)) as db, db:
            homes = db.execute("SELECT count(*) FROM options WHERE choice GLOB 'home:*'").fetchone()[0]
            self.assertEqual(homes, 2 if self.now.knows("0.6.30") else 0, "the messages' own home")
            # The second message has fallen due, was claimed, never left and came back. This tree waits a minute
            # (car-adv-store state/returns.rs `release`); before that the row only waits again.
            retry = now + 60 if self.now is self.tree else None
            db.execute("INSERT INTO records (record_id,capability,thread_id,state,created_at,claims,finished_at)"
                       " VALUES (?,'prompt_queue',?,'waiting',?,0,?)", (RETURNED, THREADS[1], now, retry))
            db.execute("UPDATE prompts SET state='ready', record_id=?, at=?, due_at=? WHERE thread_id=?",
                       (RETURNED, now - 5, now - 5, THREADS[1]))
            if self.now is self.tree:
                # state/cloud.rs `observe_cloud`. The product does not call it yet; the first version that does must
                # find that every older reader leaves its table alone.
                source = (pub.ROOT / "src/advanced/rust/crates/car-adv-store/src/state/cloud_schema.rs").read_text("utf-8")
                db.execute(re.search(r'const CREATE: &str = "(.*?)";', source, re.S)[1])
                db.execute("INSERT INTO records (record_id,capability,thread_id,state,created_at,claims)"
                           " VALUES (?,'cloud_continue',?,'waiting',?,0)", (CLOUD, CLOUD_THREAD, now))
                db.execute("INSERT INTO sqliteCloud_recoveries (record_id,scope,thread_id,turn_id,failed_at,blocked_at,"
                           "reset_at,revision,stage) VALUES (?,?,?,'turn-1',?,?,?,1,'reset_known')",
                           (CLOUD, "5c" * 32, CLOUD_THREAD, now - 60, now - 30, now + 86400))
        (self.home / "accounts").mkdir(exist_ok=True)
        (self.home / "accounts/example.sealed").write_bytes(b"scratch account")

    # ---------------------------------------------------------------- the answers
    def read(self):
        """Every answer of the installed version, flat; and that asking changed nothing."""
        before = self.tables()
        requests = [("status", None), ("settings", None), ("pending-all", None), ("history", None), ("once-words", self.wait)]
        if self.edition == "advanced":
            requests += [("advanced-list", {}), ("advanced-prompts", {})]
        found = self.ask(*requests)
        status = found["status"]["status"]
        self.assertEqual((status.pop("version"), status.pop("edition")), (self.now.version, self.edition))
        found["cli status"] = self.core("--home", self.home, "--quiet", "status").splitlines()
        found["cli pending"] = json.loads(self.core("--home", self.home, "--quiet", "pending", "--all", "--json"))
        # Doctor ends 1 here: no Codex is on this PC. Two of its lines read this machine's own registrations.
        doctor = self.core("--home", self.home, "doctor", codes=(0, 1))
        found["doctor"] = [line for line in doctor.splitlines()
                           if not re.match(r"(notification action|autostart|\s+re-run install)", line)]
        self.assertIn("watcher mutex", doctor)

        rows = found["pending-all"]["pending"]
        self.assertEqual({row["interruption_id"] for row in rows}, {row["interruption_id"] for row in self.rows.values()})
        self.assertEqual(len(found["cli pending"]), len(rows))
        self.assertTrue(found["history"]["history"])
        self.assertEqual(found["once-words"]["text"], MESSAGE)
        self.assertEqual(found["settings"]["settings"]["custom_message"], "Please carry on.")
        if self.edition == "advanced":
            listed = {each["id"]: each for each in found["advanced-list"]["capabilities"]}
            self.assertEqual({each: (listed[each]["stored"], listed[each]["keep_on"]) for each in ARMED},
                             {each: ("armed", keep_on) for each, keep_on in ARMED.items()})
            prompts = {each["thread_id"]: each for each in found["advanced-prompts"]["prompts"]}
            self.assertEqual([prompts[thread]["words"] for thread in THREADS], list(WORDS))
            self.assertEqual([prompts[thread]["state"] for thread in THREADS], ["waiting", "ready"])
            if self.now is self.tree and self.first is self.tree:
                self.assertIn("retry_at", prompts[THREADS[1]], "this tree's own mark of a try that came back")
        self.assertEqual(self.tables(), before, f"{self.now} changed the stores by reading them")
        return {name: flat(answer) for name, answer in found.items()}

    def same(self, one, other, found, expected, when):
        """`found` is what `other` answers where `one` answered `expected`: equal but for DIFFERENCES."""
        absent = object()
        wrong = []
        for name in sorted(found.keys() | expected.keys()):
            left, right = expected.get(name, {}), found.get(name, {})
            for path in sorted(left.keys() | right.keys()):
                values = left.get(path, absent), right.get(path, absent)
                if values[0] == values[1]:
                    continue
                known = [entry for entry in DIFFERENCES if entry[0] == name and re.fullmatch(entry[1], path) and
                         one.knows(entry[2]) != other.knows(entry[2])]
                self.used.update(known)
                if not known:
                    wrong.append("%s %s: %s says %r, %s says %r" % (
                        name, path, one, "<absent>" if values[0] is absent else values[0],
                        other, "<absent>" if values[1] is absent else values[1]))
        self.assertEqual(wrong, [], when)

    # ---------------------------------------------------------------- the setup program
    def setup_asks(self, target, *words, home=None):
        """`target`'s own setup program with `words`; (its code, its lines, what the stand-in installer was handed)."""
        handed = target.root / "handed.txt"
        handed.unlink(missing_ok=True)
        engines = self.folder / "engines"
        codex = engines / "OpenAI/Codex/bin/abc123/codex.exe"
        if not codex.is_file():
            codex.parent.mkdir(parents=True)
            (codex.parent / "codex.cs").write_text(CODEX, encoding="utf-8")
            subprocess.run([str(CSC), "/nologo", f"/out:{codex}", str(codex.parent / "codex.cs")], check=True,
                           capture_output=True, creationflags=smoke.NO_WINDOW, timeout=120)
        env = dict(self.env, LOCALAPPDATA=str(engines), CODEX_AUTO_RESUME_PLUGIN_HOME=str(home or self.home),
                   CAR_NO_REAL_LAUNCH=str(self.folder / "refused-starts.txt"), CAR_PROOF_EDITION=self.edition)
        del env[smoke.CODEX_EXE]  # setup looks for Codex where install.ps1 does, and finds the stand-in alone
        done = self.start([target.root / "payload/app/bin/codex-auto-resume-setup.exe", *words], env=env)
        return done.returncode, done.stdout.splitlines(), handed.read_text("utf-8-sig").splitlines() if handed.is_file() else None

    def another(self, target):
        """"Install another version" picked `target` over the installed one: what its setup program asks and hands on."""
        before = {path: path.read_bytes() for path in self.home.rglob("*") if path.is_file()}
        code, _, handed = self.setup_asks(target, "-Handover", "another", "-Edition", self.edition, "-Silent")
        self.assertEqual(code, 0, f"{target}'s setup program over {self.now}")
        claim = self.home / CLAIM
        if not target.knows("0.6.28"):
            self.assertEqual(handed, ["-"] * 3, "v0.6.27's setup program asks nothing: its install.ps1 does")
            self.assertFalse(claim.exists())
        else:
            self.assertTrue(os.path.samefile(handed[0], self.home), handed)
            self.assertTrue(os.path.samefile(handed[1], target.root / "payload/app/bin/codex-auto-resume.exe"), handed)
            self.assertEqual(claim.read_text("utf-8"), handed[2])
            claim.unlink()
        self.assertEqual({path: path.read_bytes() for path in self.home.rglob("*") if path.is_file()}, before,
                         f"{target}'s questions changed the installation of {self.now}")
        other = next(each for each in pub.EDITIONS if each != self.edition)
        code, _, handed = self.setup_asks(target, "-Handover", "another", "-Edition", other, "-Silent")
        self.assertEqual((code, handed), (EDITION_REFUSED, None), "an archive of the other edition")

    def fresh(self, first, second):
        """The one-file Setup's questions for a PC without an installation, and the next version's over that claim."""
        home = self.folder / "profile/fresh"
        if any(value for name, value in smoke.machine_state().items() if name.startswith("Apps entry")):
            # The person's own installation on this PC: no version claims a second one, so this starts at the claimed home.
            home.mkdir()
            (home / OWNED).write_text("Created by codex-auto-resume.\n", encoding="utf-8")
        for program in (first, second):
            code, said, handed = self.setup_asks(program, "-Answers", home=home)
            self.assertIsNone(handed, "nothing is installed by a question")
            if not program.knows("0.6.28"):
                self.assertEqual((code, said), (2, []), "v0.6.27 has no such question")
                continue
            self.assertEqual((code, said[:1]), (0, ["answers: home, core, token"]), said)
            self.assertTrue(os.path.samefile(said[1], home), said)
            self.assertEqual((home / CLAIM).read_text("utf-8"), said[3])
        self.assertLessEqual({path.name for path in home.rglob("*")} if home.exists() else set(),
                             {CLAIM, OWNED})

    # ---------------------------------------------------------------- the round
    def trip(self, first, second):
        self.first = first
        self.fresh(first, second)
        with self.installed(first):
            self.fill()
            written = self.tables()
            expected = self.read()
            self.another(second)
        with self.installed(second):
            self.assertEqual(self.tables(), written)
            found = self.read()
            self.same(first, second, found, expected, f"{second} reads what {first} wrote")
            key = self.rows["waiting_backoff"]["interruption_id"]
            settings = json.loads((self.home / "config/settings.json").read_bytes())
            self.ask(("update", {"max_recovery_attempts": 8}), ("cancel", {"interruption_id": key}))
            stored = json.loads((self.home / "config/settings.json").read_bytes())
            self.assertEqual({name: stored.get(name) for name in settings if name in stored},
                             dict({name: value for name, value in settings.items() if name in stored}, max_recovery_attempts=8))
            lost = settings.keys() - stored.keys()
            self.assertLessEqual({"settings." + name for name in lost},
                                 {re.sub(r"\\", "", entry[1]) for entry in DIFFERENCES
                                  if entry[0] == "settings" and not second.knows(entry[2])})
            changed = self.tables()
            for table in written:
                kept = [row for row in changed[table] if row.get("interruption_id") != key]
                old = [row for row in written[table] if row.get("interruption_id") != key]
                self.assertEqual(kept[:len(old)] if table[1] in ("events", "journal") else kept, old, table)
            found = self.read()
            self.assertEqual(found["pending-all"][f"pending[{key}].state"], "cancelled")
            self.assertEqual(found["settings"]["settings.max_recovery_attempts"], 8)
            self.another(first)
        with self.installed(first):
            self.same(second, first, self.read(), found, f"{first} reads what {second} left")
            self.watch()
            after = self.keep_sent(changed, f"{first}'s watcher")
        with self.installed(second):
            self.watch()
            self.keep_sent(after, f"{second}'s watcher")
            self.read()


class PublishedPrograms(unittest.TestCase):
    def test_a_difference_passes_only_where_the_table_names_it_between_those_versions(self):
        class Side(Program):
            def __init__(self, version, newest=False):
                self.version, self.newest = version, newest

        world, field = World(), "settings.allow_agent_created_threads"
        world.used = set()
        old, later, tree = Side("0.6.29"), Side("0.6.30"), Side("0.6.30", True)
        world.same(old, tree, {"settings": {field: False}}, {"settings": {}}, "new since v0.6.30")
        self.assertEqual({entry[0] for entry in world.used}, {"settings"})
        prompt = {"advanced-prompts": flat({"prompts": [dict(prompt_id=2, retry_at=5.0)]})}
        world.same(tree, later, {"advanced-prompts": flat({"prompts": [dict(prompt_id=2)]})}, prompt, "the tree's own")
        for one, other, found, expected in ((later, tree, {"settings": {field: False}}, {"settings": {}}),
                                            (old, tree, {"settings": {"settings.theme": "dark"}}, {"settings": {}}),
                                            (old, later, {}, prompt)):
            with self.subTest(found=found), self.assertRaisesRegex(AssertionError, "<absent>"):
                world.same(one, other, found, expected, "not in the table")

    def test_the_package_job_fetches_the_setup_programs_and_runs_this_module(self):
        source = (pub.ROOT / ".github/workflows/rust.yml").read_text(encoding="utf-8")
        package = source.split("\n  package:\n", 1)[1].split("\n  rust-build:", 1)[0]
        self.assertIn("--pattern $asset.name --pattern $asset.setup --dir $folder", package)
        self.assertRegex(package, r"run: python -m unittest .*\btest_published_programs\b")
        for asset in pub.plan():
            self.assertRegex(asset["setup"], r"^CodexAutoResume-(Advanced-)?Setup-v\d+\.\d+\.\d+\.exe$")

    def test_every_published_program_and_this_tree_go_on_with_what_the_other_wrote(self):
        directory = os.environ.get(pub.ARCHIVES)
        needed = os.environ.get("GITHUB_ACTIONS") and os.environ.get("GITHUB_JOB", "package") == "package"
        if not directory:
            if needed:
                self.fail(f"the package job did not supply {pub.ARCHIVES}")
            self.skipTest(f"set {pub.ARCHIVES} to the folder of pinned Rust release ZIPs (package job)")
        directory = Path(directory)
        plan = pub.plan()
        missing = [asset for asset in plan if not (directory / asset["name"]).is_file()]
        if needed:
            self.assertEqual(missing, [])
        assets = [asset for asset in plan if asset not in missing]
        pairs = pub.verified(directory, assets)
        for asset in assets:
            with self.subTest(setup=asset["setup"]):
                self.carries(directory / asset["setup"], directory / asset["name"], needed)
        machine = smoke.machine_state()
        used = set()
        with ThreadPoolExecutor(max_workers=4 if needed else 2) as pool:
            work = [((edition, version, down), pool.submit(World().run_order, edition, (version, archive), down))
                    for edition, version, archive in pairs for down in (True, False)]
            for (edition, version, down), task in work:
                with self.subTest(edition=edition, version=version, order="down" if down else "up"):
                    used |= task.result()
        self.assertEqual(smoke.machine_state(), machine, "a registration of this PC changed while this ran")
        if missing:
            self.skipTest("not in %s, so not asked: %s" % (pub.ARCHIVES, ", ".join(asset["name"] for asset in missing)))
        if all(task.exception() is None for _, task in work):
            self.assertEqual([entry for entry in DIFFERENCES if entry not in used], [], "a difference nothing shows any more")

    def carries(self, setup, archive, needed):
        """The one-file Setup holds the pinned archive whole and once (a .NET resource up to v0.6.28, a Windows one from
        v0.6.29). It is read, never started: it would install."""
        if not setup.is_file() and not needed:
            self.skipTest(f"{setup.name} is not in {pub.ARCHIVES}")
        self.assertEqual(setup.read_bytes().count(archive.read_bytes()), 1, setup.name)


if __name__ == "__main__":
    unittest.main()
