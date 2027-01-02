"""Published Rust finals to this package, back, and up again on Windows scratch installations.

The package job supplies verified ZIPs. Like test_rust_updown, use the installer double only for setup
and its watcher (no HKCU or real sign-in). The readers, writers, watcher host and DLL come from the ZIPs.
No command imports arbitrary recovery states. As in test_downgrade, seed those rows with SQLite in the
store the old program created. Schedule, cancel, edit settings and arm through the actual bridge.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import time
import unittest
from unittest import mock

import published_updown as pub
from rustdiff.rust_settings import ADDITIONS

MESSAGE = "Please continue after the break."
CORE = "app/bin/codex-auto-resume.exe"
STATE = "config/state.sqlite"
ADVANCED = "config/advanced/advanced.sqlite"
SETTINGS = "config/settings.json"


def seed(path, version):
    states, waiting = pub.recovery_states(version)
    records = {}
    with closing(sqlite3.connect(path)) as db:
        for index, state in enumerate(states, 1):
            key = f"{index:02x}" * 32
            thread = f"0a1b2c3d-0001-7000-8000-{index:012d}"
            records[state] = dict(interruption_id=key, thread_id=thread)
            db.execute("""INSERT INTO interruptions
                (interruption_id, thread_id, turn_id, completed_at, started_at, ordinal, detected_at,
                 reset_at, limit_type, uncertain, state, retry_count, next_retry_at, marker, submitted_at,
                 attempt_count, cancel_requested, recovery_turn_id, withdraw_reason, withdrawn_at,
                 chain_origin_id, chain_first_detected_at)
                VALUES (?,?,?,?,?,?,?,?,?,?,?,0,?,?,?,0,?,?,?,?,?,?)""",
                       (key, thread, f"0a1b2c3d-0002-7000-8000-{index:012d}", 110 + index, 105, index, 120 + index,
                        4102444800 if state in waiting else None, "x", index % 2, state, 120 + index,
                        f"[codex-auto-resume:{key[:16]}]", None if state in waiting else 150, state == "cancelled",
                        None if state in waiting else f"0a1b2c3d-0003-7000-8000-{index:012d}",
                        "cancel" if state == "withdrawn_unconfirmed" else None,
                        151 if state == "withdrawn_unconfirmed" else None, key, 120 + index))
        db.commit()
    return records


@contextmanager
def scratch(seconds=30.0):
    """A folder of its own. Windows can hold a program for a moment after it ended (`put_back` in
    test_rust_updown met the same WinError 5); a hold longer than `seconds` is raised as before."""
    made = tempfile.TemporaryDirectory(prefix="car-pub-")
    try:
        yield made.name
    finally:
        deadline = time.monotonic() + seconds
        while True:
            try:
                made.cleanup()
                break
            except PermissionError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(0.25)


class Round(unittest.TestCase):
    """One edition and release, its own scratch PC, object names, archive extractions and processes."""
    def run_pair(self, edition, version, archive, dist):
        import test_rust_updown as up

        self.up = up
        self.edition = edition
        self.label = f"{edition} {version}"
        started = time.monotonic()
        with scratch() as folder:
            self.pc = up.proofs.Scratch(Path(folder))
            self.home = self.pc.home
            self.old = pub.Stage(self.pc, archive, edition, version)
            current = pub.release.version()
            self.new = pub.Stage(self.pc, dist / pub.release.archive_name(edition, current), edition, current)
            try:
                self.trip()
                self.interruptions()
            finally:
                self.pc.stop()
                print(f"{self.label}: {time.monotonic() - started:.1f}s", flush=True)

    def install(self, stage, message=None, cut="", may_refuse=False):
        before = self.pc.snapshot()
        if cut:
            self.pc.cut(stage.path, cut, "-Silent", **pub.GUARDS)
        else:
            done = self.pc.install(stage.path, "-Silent", **pub.GUARDS)
        if before:
            self.assertEqual(before, self.pc.snapshot(), f"{stage.version} {cut} changed the person's files")
        if cut:
            return
        if may_refuse and done.returncode:
            self.assertIn(done.returncode, (1, 14), done.stdout + done.stderr)
            self.assertIn("[x]", done.stdout, done.stdout + done.stderr)
            print(f"{self.label} refused: {done.stdout[-500:]}", flush=True)
            return False
        out = self.up.ok(done, f"{self.label} installing {stage.version}")
        if message:
            self.assertIn(message, out)
        self.assertEqual(json.loads((self.home / "app/.codex-plugin/plugin.json").read_bytes())["version"], stage.version)
        self.assertEqual((self.home / CORE).read_bytes(), (stage.path / "payload" / CORE).read_bytes())
        return True

    @contextmanager
    def real(self, stage):
        self.stage = stage
        program = self.home / CORE
        stub = program.with_suffix(".stub")
        program.replace(stub)
        try:
            shutil.copyfile(stage.core, program)
            yield
        finally:
            self.up.put_back(stub, program)

    def core(self, *args, bridge=False, stdin=None, home=None):
        home = home or self.home
        command = [str(home / CORE), *(["bridge"] if bridge else []), "--home", str(home), *args]
        done = subprocess.run(command, cwd=self.pc.folder, capture_output=True, input=stdin, encoding="utf-8",
                              env=self.up.machine_env(self.pc, CODEX_AUTO_RESUME_PLUGIN_HOME=str(home), **pub.GUARDS),
                              creationflags=self.up.NO_WINDOW, timeout=120)
        return self.up.ok(done, str(args))

    def ask(self, *requests):
        out = self.core("serve", bridge=True, stdin=self.up.serve_lines(requests))
        found = self.up.replies(out, requests)
        self.assertEqual(list(found), [name for name, _ in requests])
        for name, reply in found.items():
            self.assertTrue(reply["ok"], (name, reply))
        return found

    def fill(self):
        extra = self.pc.folder / "extra"
        extra.mkdir()
        (extra / "state_5.sqlite").touch()
        self.settings = dict(self.up.SETTINGS, codex_homes=[dict(path=str(extra), alias="Work")])
        self.ask(("update", self.settings))
        self.core("enable")
        self.rows = seed(self.home / STATE, self.old.version)
        self.wait = self.rows["waiting_for_app"]
        scheduled = self.ask(("postpone", dict(self.wait, minutes=120)), ("once-words", dict(self.wait, text=MESSAGE)))
        self.assertTrue(scheduled["once-words"]["result"]["set"])
        self.until = scheduled["postpone"]["result"]["not_before"]
        if self.edition == "advanced":
            listing = self.ask(("advanced-list", {}))["advanced-list"]["result"]
            row = next(c for c in listing["capabilities"] if c["id"] == "compat_report")
            args = dict(capability=row["id"], state="armed", keep_on=True, revision=row["revision"],
                        generation=listing["generation"], warnings=row["warnings"], engine_version=None)
            self.assertTrue(self.ask(("advanced-arm", args))["advanced-arm"]["result"]["done"])
            (self.home / "accounts").mkdir(exist_ok=True)
            (self.home / "accounts/example.sealed").write_bytes(b"scratch account")
        (self.home / self.up.LOG).write_bytes(b"before the update\n")

    def read(self):
        before = self.pc.snapshot()
        for path, form in [(STATE, 5)] + ([(ADVANCED, 9)] if self.edition == "advanced" else []):
            self.assertEqual(int.from_bytes(before[path][60:64], "big"), form, path)
        found = self.ask(*self.up.reads(self.edition), ("once-words", self.wait))
        found["cli"] = json.loads(self.core("--quiet", "pending", "--all", "--json"))
        self.assertEqual(found["once-words"]["result"]["text"], MESSAGE)
        rows = found["pending-all"]["pending"]
        self.assertEqual(len(rows), len(self.rows))
        self.assertEqual(len(found["cli"]), len(rows))
        self.assertTrue(found["history"]["history"])
        self.assertEqual(next(r for r in rows if r["interruption_id"] == self.wait["interruption_id"])["not_before"],
                         self.until)
        if self.edition == "advanced":
            listed = found["advanced-list"]["result"]["capabilities"]
            row = next(c for c in listed if c["id"] == "compat_report")
            self.assertEqual((row["stored"], row["keep_on"]), ("armed", True))
        values = found["settings"]["settings"]
        if self.added is None:
            # What the published program does not know yet. The new one answers each at its default, beside equal answers.
            self.added = {name: default for name, default, *_ in ADDITIONS if name not in values}
        elif self.stage is self.new:
            for name, default in self.added.items():
                self.assertIs(values.pop(name), default, name)
        self.assertFalse(self.added.keys() & values.keys())
        now = self.pc.snapshot()
        self.assertEqual(self.up.unopened(before), self.up.unopened(now))
        self.assertTrue(now[self.up.LOG].startswith(before[self.up.LOG]))
        return found

    def write(self, expected, state, attempts):
        key = self.rows[state]["interruption_id"]
        before = self.pc.snapshot()
        changed = self.ask(("update", {"max_recovery_attempts": attempts}), ("cancel", {"interruption_id": key}))
        self.assertTrue(changed["cancel"]["result"]["changed"])
        after = self.pc.snapshot()
        for path, data in self.up.unopened(before).items():
            if path != SETTINGS:
                self.assertEqual(after[path], data, path)
        self.assertTrue(after[self.up.LOG].startswith(before[self.up.LOG]))
        stored = json.loads(before[SETTINGS])
        # The new program writes its added settings, an older one writes the file without them.
        kept = {name: value for name, value in stored.items() if name not in self.added}
        kept.update(self.added if self.stage is self.new else {}, max_recovery_attempts=attempts)
        self.assertEqual(json.loads(after[SETTINGS]), kept)
        found = self.read()
        self.assertEqual(found["settings"]["settings"], dict(expected["settings"]["settings"], max_recovery_attempts=attempts))
        self.assertEqual(found.get("advanced-list"), expected.get("advanced-list"))
        for name, field in (("pending-all", "pending"), ("history", "history"), ("cli", None)):
            def rows(answer):
                return answer[name][field] if field else answer[name]

            self.assertEqual([r["state"] for r in rows(found) if r["interruption_id"] == key], ["cancelled"])
            self.assertEqual([r for r in rows(found) if r["interruption_id"] != key],
                             [r for r in rows(expected) if r["interruption_id"] != key])
        return found

    def trip(self):
        self.added = None
        self.install(self.old, "Installed and running.")
        with self.real(self.old):
            self.fill()
            expected = self.read()
            self.assertCountEqual([row["state"] for row in expected["pending-all"]["pending"]], self.rows.keys())
            for name, value in self.settings.items():
                self.assertEqual(expected["settings"]["settings"][name], value)
        for action in ("Updated.", "Repaired."):
            self.install(self.new, action)
            with self.real(self.new):
                self.assertEqual(self.read(), expected)
        with self.real(self.new):
            expected = self.write(expected, "waiting_backoff", 8)
            (self.home / "config/newer-only.dat").write_bytes(b"keep this file")
            self.watcher()
        pub.way_back(self.pc, self.old, self.edition)
        self.install(self.old, "Updated.")
        with self.real(self.old):
            self.assertEqual(self.read(), expected)
            expected = self.write(expected, "waiting_retry", 9)
        self.install(self.new, "Updated.")
        with self.real(self.new):
            self.assertEqual(self.read(), expected)
        self.expected = expected

    def watcher(self):
        copy = self.up.copy_home(self.home, self.pc.folder / "watch")
        # Scratch's Rust setup double never writes the launcher's runtime.json.
        runtime = dict(mode="local", home=str(copy), plugin_name="codex-auto-resume", plugin_root=str(copy / "app"))
        (copy / "runtime.json").write_text(json.dumps(runtime), encoding="utf-8")
        host = copy / "app/bin" / pub.release.HOST_EXE
        shutil.copyfile(self.new.host, host)
        dll = host.with_name("car_core.dll")
        self.assertEqual(dll.read_bytes(), (self.new.path / "payload/app/bin/car_core.dll").read_bytes())
        mark = len(self.up.log_of(copy))
        process = subprocess.Popen([str(host), "--home", str(copy), "run"], cwd=self.pc.folder,
                                   env=self.up.machine_env(self.pc, CODEX_AUTO_RESUME_PLUGIN_HOME=str(copy), **pub.GUARDS),
                                   creationflags=self.up.NO_WINDOW, stdin=subprocess.DEVNULL,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            self.up.wait_started(process, copy, mark, "the packaged host")
            self.core("stop", home=copy)
            self.assertEqual(self.up.ended(process), 0)
            self.assertIn("stop requested; watcher exiting", self.up.log_of(copy)[mark:])
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=30)

    def interruptions(self):
        self.install(self.old)
        self.pc.stop()
        saved = shutil.copytree(self.home, self.pc.folder / "saved")
        registry = self.pc.registry.read_bytes()
        for name in pub.CUTS:
            print(f"{self.label} cutting at {name}", flush=True)
            self.install(self.new, cut=name)
            if self.install(self.old, may_refuse=True):
                with self.real(self.old):
                    self.assertEqual(self.read(), self.expected)
            self.install(self.new)
            with self.real(self.new):
                self.assertEqual(self.read(), self.expected)
            self.pc.stop()
            shutil.rmtree(self.home)
            shutil.copytree(saved, self.home)
            self.pc.registry.write_bytes(registry)


class PublishedUpDown(unittest.TestCase):
    def test_a_bad_digest_stops_the_batch_before_the_first_installer(self):
        with tempfile.TemporaryDirectory() as folder:
            assets = []
            for edition in pub.EDITIONS:
                data = edition.encode()
                name = edition + ".zip"
                (Path(folder) / name).write_bytes(data)
                assets.append(dict(edition=edition, name=name, version="fixture", digest=hashlib.sha256(data).hexdigest()))
            self.assertEqual(len(pub.verified(Path(folder), assets)), 2)
            (Path(folder) / assets[-1]["name"]).write_bytes(b"changed")
            with mock.patch.object(pub, "plan", return_value=assets), mock.patch.object(Round, "run_pair") as run:
                with self.assertRaisesRegex(AssertionError, "wrong SHA-256"):
                    self.check_archives(Path(folder))
                run.assert_not_called()

    def test_package_checks_all_archives_without_passing_the_token_to_the_tests(self):
        source = (pub.ROOT / ".github/workflows/rust.yml").read_text(encoding="utf-8")
        package = source.split("\n  package:\n", 1)[1].split("\n  rust-build:", 1)[0]
        steps = package.split("\n      - name: ")
        holders = [step for step in steps if "gh release download" in step]
        self.assertEqual(len(holders), 1)
        fetch = holders[0]
        self.assertIn("GH_TOKEN: ${{ github.token }}", fetch)
        self.assertNotIn("python ", fetch)
        self.assertIn("--repo songyb111-gachon/codex-auto-resume-windows", fetch)
        self.assertEqual(package.count("github.token"), 1)
        order = [package.index(text) for text in ("published_updown.py --plan", "gh release download",
                                                 "published_updown.py --verify", "unittest test_published_updown")]
        self.assertEqual(order, sorted(order))
        self.assertIn("fetch-depth: 0", package)
        self.assertIn("timeout-minutes: 90", package)

    def test_every_published_final(self):
        directory = os.environ.get(pub.ARCHIVES)
        if not directory:
            # Other jobs discover all test modules, but have neither package archives nor the installer build.
            if os.environ.get("GITHUB_ACTIONS") and os.environ.get("GITHUB_JOB", "package") == "package":
                self.fail(f"the package job did not supply {pub.ARCHIVES}")
            self.skipTest(f"set {pub.ARCHIVES} to the folder of pinned Rust release ZIPs (package job)")
        self.check_archives(Path(directory))

    def check_archives(self, directory):
        # Nothing goes up or down between two builds of the tree's own number: test_published_programs asks that one.
        assets = [asset for asset in pub.plan() if asset["version"] != pub.release.version()]
        pairs = pub.verified(directory, assets)
        import test_rust_updown as up
        self.assertIsNone(up.SKIP, up.SKIP)
        up.released.package(up.REFERENCE)  # populate the shared, read-only reference before starting workers
        # Four independent PCs on the package runner cover four finals in two waves.
        with ThreadPoolExecutor(max_workers=4 if os.environ.get("GITHUB_ACTIONS") else 2) as pool:
            work = [pool.submit(Round().run_pair, *pair, pub.release.OUT) for pair in pairs]
            for pair, task in zip(pairs, work):
                with self.subTest(edition=pair[0], version=pair[1]):
                    task.result()


if __name__ == "__main__":
    unittest.main()
