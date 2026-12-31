"""The core proxy's ledger: every CORE-LEDGER row is checked against the tree, and the
proxy's table against both sides it joins - the reference's classes and car-harness's Rust.

tests/rustdiff/coreproxy/CORE-LEDGER says, per test file, how many of its test ids passed on the reference lane and on the
Rust lane through the core proxy (ledger.py --run). Rows only grow: FLOOR_ROWS and FLOOR_HELD are raised with each row
and never lowered, as tests/test_surface_ledger.py holds its ceiling. A row leaves only with the forward that made it.

Reads files and imports the reference's store module. GuardPipeTests and RegistryFolderTests alone start a program: a
bare `car-harness serve` where one is built (every CAR_NO_REAL_* guard set, its homes in a temporary folder), to hold the
guard and the asked-back ledger to their protocol and the proxy's TEMP clean; skipped where none is built.
"""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROXY = ROOT / "tests" / "rustdiff" / "coreproxy"
HARNESS = ROOT / "src" / "rust" / "crates" / "car-harness" / "src"
# Raised with each verified row; never lowered (a row leaves only with its forward).
FLOOR_ROWS = 139
FLOOR_HELD = 3375


def _load(name: str, path: Path):
    found = sys.modules.get(name)
    if found is None:
        spec = importlib.util.spec_from_file_location(name, path)
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


def _package():
    """coreproxy/ as the shim loads it (`rustdiff_coreproxy`): importing it starts nothing."""
    found = sys.modules.get("rustdiff_coreproxy")
    if found is None:
        spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", PROXY / "__init__.py",
                                                      submodule_search_locations=[str(PROXY)])
        found = importlib.util.module_from_spec(spec)
        sys.modules["rustdiff_coreproxy"] = found
        spec.loader.exec_module(found)
    return found


class LedgerRowTests(unittest.TestCase):
    def setUp(self):
        self.ledger = _load("rustdiff_coreproxy_ledger", PROXY / "ledger.py")
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")
        self.rows = self.ledger.read_ledger()

    def test_every_row_names_a_test_file_of_the_tree_once_per_edition(self):
        seen = set()
        for row in self.rows:
            self.assertTrue((ROOT / "tests" / row["file"]).is_file(), row["file"])
            self.assertIn(row["edition"], ("standard", "advanced"), row)
            self.assertNotIn((row["file"], row["edition"]), seen, row)
            seen.add((row["file"], row["edition"]))

    def test_every_row_names_a_seat_and_forwards_the_table_has(self):
        seats = {each.seat for each in self.table.MODULES.values()}
        forwarded = {"%s.%s" % (module, name) for module, each in self.table.MODULES.items() for name in each.forwards}
        for row in self.rows:
            # A file two areas' forwards reach is one row naming both (comma-separated, the first prover first)
            for seat in row["seat"].split(","):
                self.assertIn(seat, seats, row)
            for name in row["forwards"].split(","):
                self.assertIn(name.strip(), forwarded, row)

    def test_counts_are_held_tests_and_every_differ_is_explained(self):
        for row in self.rows:
            self.assertGreater(row["held"], 0, row)
            explained = [key for key in self.ledger.DIFFERS if key.startswith("tests/%s::" % row["file"])
                         or key.startswith(row["file"][:-3] + ".")]
            self.assertEqual(row["differ"], len(explained), row)

    def test_rows_only_grow(self):
        self.assertGreaterEqual(len(self.rows), FLOOR_ROWS)
        self.assertGreaterEqual(sum(row["held"] for row in self.rows), FLOOR_HELD)

    def test_every_kill_names_a_forward_and_a_test_of_a_ledger_file(self):
        """The mutation kills (ledger.py --faults): a forward counts as held only with a test its fault killed."""
        _package()
        store = importlib.import_module("rustdiff_coreproxy.store")
        files = {row["file"][:-3] for row in self.rows}
        # the store's switches (coreproxy_store.rs `faulted`: its methods, guards, LegacyStore's and the downgrade),
        # another area's named by its own module (`FAULTS`: codex.py, classify.py, compat.py), and the platform's and the
        # toasts' named module.function (platform.py, surface.py `FORWARDED`); the settings area's are SETTINGS_KILLS
        # (test_core_ledger_settings.py)
        platform = importlib.import_module("rustdiff_coreproxy.platform")
        surface = importlib.import_module("rustdiff_coreproxy.surface")
        switches = {*store.FORWARDED, *store.GUARDS, "open", "downgrade_state",
                    *("LegacyStore." + name for name in store.LEGACY), *platform.FORWARDED, *surface.FORWARDED}
        for row in self.table.MODULES.values():
            for target in row.forwards.values():
                area = importlib.import_module("rustdiff_coreproxy." + target.rpartition(".")[0])
                switches.update(getattr(area, "FAULTS", ()))
        self.assertTrue(self.ledger.KILLS)
        for method, killed in self.ledger.KILLS.items():
            self.assertIn(method, switches)
            self.assertTrue(killed, method)
            for test in killed:
                self.assertIn(test.split(".")[0], files, (method, test))


class TableTests(unittest.TestCase):
    def setUp(self):
        self.table = _load("rustdiff_coreproxy_table", PROXY / "table.py")

    def test_every_forward_names_a_forwarder_of_the_package(self):
        package = _package()
        import importlib
        for module, row in self.table.MODULES.items():
            for name, target in row.forwards.items():
                where, _, attribute = target.rpartition(".")
                found = importlib.import_module(package.__name__ + "." + where)
                self.assertTrue(hasattr(found, attribute), "%s.%s -> %s" % (module, name, target))

    def test_every_forwarded_store_method_is_the_reference_s_and_answered_by_car_store(self):
        """A method forwarded with no arm in car-harness store.rs `operate` would answer AttributeError on Rust alone;
        one the reference's Store does not have would forward nothing."""
        _package()
        store = importlib.import_module("rustdiff_coreproxy.store")
        reference = importlib.import_module("codex_auto_resume.store").Store
        # store.rs `operate`, and the claims coreproxy_store.rs answers itself (`call`: reserve_record's ledger)
        rust = "".join((HARNESS / name).read_text(encoding="utf-8") for name in ("store.rs", "coreproxy_store.rs"))
        arms = set(re.findall(r'^\s*"([a-z_]+)"(?:\s*\|\s*"[a-z_]+")*\s*=>', rust, re.M))
        arms |= set(re.findall(r'\|\s*"([a-z_]+)"\s*=>', rust))
        for method in store.FORWARDED:
            self.assertTrue(callable(getattr(reference, method, None)), method)
            self.assertIn(method, arms, method)
        for name in store.TUPLES | store.SETS:
            self.assertIn(name, store.FORWARDED)
        for name in store.GUARDS:
            self.assertTrue(callable(getattr(reference, name, None)), name)
            self.assertIn('"%s" =>' % store.GUARDS[name], rust, name)

    def test_every_area_is_served_and_registered_in_lib_rs(self):
        lib = (HARNESS / "lib.rs").read_text(encoding="utf-8")
        for area, file in self.table.AREAS.items():
            self.assertTrue((HARNESS / file).is_file(), file)
            self.assertIn("pub mod %s;" % file[:-3], lib)
            self.assertIn('Some(("%s", op))' % area, lib)
            self.assertIn("FAULT", (HARNESS / file).read_text(encoding="utf-8"), "%s has no fault switch" % file)

    def test_the_shim_hands_the_table_s_modules_to_the_proxy(self):
        shim = (ROOT / "tests" / "rustdiff" / "shim.py").read_text(encoding="utf-8")
        self.assertIn("core_proxy().patch(module)", shim)
        self.assertIn('"coreproxy" / "table.py"', shim)

    def test_waits_name_only_what_the_reference_has(self):
        for module, row in self.table.MODULES.items():
            reference = importlib.import_module(module)     # each row's own module
            for name in row.waits:
                head = name.split(".")[0]
                if head.endswith("*"):
                    continue
                self.assertTrue(hasattr(reference, head), "%s: %s" % (module, name))


THREAD = "0a1b2c3d-0001-7000-8000-000000000001"


class GuardPipeTests(unittest.TestCase):
    """coreproxy_store.rs over its pipe: a guard answers its enter from inside car-store's transaction, serves the body's
    requests until its exit, and rolls back a body that raised; a plug's own ledger is asked back, its statements run
    on the claim's connection while it answers."""

    def setUp(self):
        package = _package()
        exe = package.harness()
        if not exe.is_file():
            self.skipTest("car-harness is not built (%s)" % exe)
        folder = tempfile.TemporaryDirectory(prefix="car-coreproxy-guards-")
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        environment = dict(os.environ, **package.GUARDS)
        environment["CAR_NO_REAL_REGISTRY"] = str(self.root / "registry")
        environment.pop("CAR_COREPROXY_FAULT", None)
        self.process = subprocess.Popen([str(exe), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL, env=environment, cwd=str(self.root),
                                        creationflags=package.NO_WINDOW)
        self.addCleanup(self._end)
        self.next = 0
        self.request("coreproxy.store.open", session=1, home=str(self.root / "state"), migrate=True, check=True,
                     clock=False)
        self.call("set_enabled", True, 100.0)

    def _end(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.process.stdout.close()

    def send(self, call=None, **fields) -> int:
        message = dict(fields)
        if call is not None:
            self.next += 1
            message.update(id=self.next, call=call)
        self.process.stdin.write((json.dumps(message) + "\n").encode("utf-8"))
        self.process.stdin.flush()
        return self.next

    def read(self) -> dict:
        line = self.process.stdout.readline()
        self.assertTrue(line, "car-harness ended")
        return json.loads(line)

    def answered(self, sent: int):
        message = self.read()
        self.assertEqual(message.get("id"), sent, message)
        return message["reply"]["value"]

    def request(self, call, **fields):
        return self.answered(self.send(call, **fields))

    def call(self, method, *args, session=1, **extra):
        return self.request("coreproxy.store.call", session=session, method=method, args=list(args), kwargs={},
                            **extra)

    def test_the_body_s_requests_are_served_between_the_enter_and_the_exit_s_own_answer(self):
        self.assertIs(self.request("coreproxy.store.guard_enter", session=1, kind="errand", guard=7), True)
        self.request("coreproxy.store.open", session=2, home=str(self.root / "state"), migrate=False, check=True,
                     clock=False)
        self.assertEqual(self.call("settings", session=2)["enabled"], True)       # a read beside the write lock
        self.assertIsNone(self.request("coreproxy.store.guard_exit", guard=7, raised=False))
        self.assertEqual(self.call("settings")["enabled"], True)                  # the session is free again

    def test_a_write_of_the_guard_s_own_store_inside_it_fails_as_the_reference_s_nested_begin(self):
        self.request("coreproxy.store.guard_enter", session=1, kind="errand", guard=7)
        self.assertEqual(self.call("settings")["raised"], "StoreError")
        self.assertEqual(self.request("coreproxy.store.guard_exit", guard=7, raised=False)["raised"], "StoreError")

    def test_the_errand_s_held_is_asked_back(self):
        sent = self.send("coreproxy.store.guard_enter", session=1, kind="errand", guard=8, held=True)
        self.assertEqual(self.read(), {"ask": "coreproxy.errand_held", "args": [8]})
        self.send(value=True)
        self.assertIs(self.answered(sent), False)
        self.request("coreproxy.store.guard_exit", guard=8, raised=False)

    def ledger(self, sent: int, statements, answer, phase="claim"):
        """Answer the claim's ledger ask: run `statements` on its connection first, then answer `answer`."""
        rows = self.asked(statements, answer, phase)
        return rows, self.answered(sent)

    def asked(self, statements, answer, phase):
        asked = self.read()
        self.assertEqual(asked.get("ask"), "coreproxy.claim_ledger", asked)
        self.assertEqual(asked["args"][3], ["records"])
        self.assertEqual(asked["args"][1].get("phase"), phase)
        rows = [self.request("coreproxy.store.ledger_execute", statement=statement, parameters=[])
                for statement in statements]
        self.send(value=answer)
        return rows

    def test_a_plug_s_own_ledger_is_asked_and_its_hold_refuses_the_claim(self):
        record = {"thread_id": THREAD, "record_id": "r1"}
        sent = self.send("coreproxy.store.call", session=1, method="reserve_record", args=[record, 200.0], kwargs={},
                         plugged=True, ledger=3)
        rows, claimed = self.ledger(sent, ["SELECT count(*) FROM interruptions"], "hold")
        self.assertEqual(rows, [[[0]]])
        self.assertEqual(claimed[:2], [False, "submission_safe"])
        sent = self.send("coreproxy.store.call", session=1, method="reserve_record", args=[record, 201.0], kwargs={},
                         plugged=True, ledger=3)
        self.assertEqual(self.ledger(sent, [], "DEFER")[1], [True, None, None])

    def test_a_body_that_raised_takes_back_what_the_ledger_wrote_in_the_guard(self):
        """The guard asks twice: "launch" in a transaction that ends before the body, so that what it stamps outlives a body
        that fails, and "confirm" in the body's own, whose writes go with it."""
        spent = self.root / "spent.sqlite"

        def writes(table):
            return ["ATTACH DATABASE '%s' AS ledger" % str(spent).replace("'", "''"),
                    "CREATE TABLE IF NOT EXISTS ledger.%s (id TEXT)" % table, "INSERT INTO ledger.%s VALUES ('x')" % table]

        def count(connection, table):
            found = connection.execute("SELECT count(*) FROM sqlite_master WHERE name=?", (table,)).fetchone()[0]
            return connection.execute("SELECT count(*) FROM " + table).fetchone()[0] if found else 0

        record = {"thread_id": THREAD, "record_id": "r1"}
        for raised, launched, kept in ((True, 1, 0), (False, 2, 1)):
            with self.subTest(raised=raised):
                sent = self.send("coreproxy.store.guard_enter", session=1, kind="record", guard=9,
                                 args=[record, None, 300.0], plugged=True, ledger=4)
                self.asked(writes("launched"), "DEFER", "launch")
                self.assertIs(self.ledger(sent, writes("spent"), "DEFER", "confirm")[1], True)
                self.assertIsNone(self.request("coreproxy.store.guard_exit", guard=9, raised=raised))
                with sqlite3.connect(spent) as connection:
                    self.assertEqual((count(connection, "launched"), count(connection, "spent")), (launched, kept))
                connection.close()



# A proxied test process as the lanes run one: the package loaded by path, its pipe started (a harness ended and started
# again on the way), then the process ends; it prints each registry folder it was given while it ran.
_ONE_PROCESS = r"""
import importlib.util, sys, tempfile
from pathlib import Path
proxy = Path(sys.argv[1])
spec = importlib.util.spec_from_file_location("rustdiff_coreproxy", proxy / "__init__.py",
                                              submodule_search_locations=[str(proxy)])
package = importlib.util.module_from_spec(spec)
sys.modules["rustdiff_coreproxy"] = package
spec.loader.exec_module(package)
def there():
    print(" ".join(sorted(each.name for each in Path(tempfile.gettempdir()).glob("car-coreproxy-registry-*"))), flush=True)
first = package.PIPE.start()
there()
first.kill()
first.wait()
package.PIPE.start()
there()
"""


class RegistryFolderTests(unittest.TestCase):
    """Each harness the proxy starts gets a CAR_NO_REAL_REGISTRY folder in TEMP (`Pipe.start`); 3a2 found 672 left
    behind by its runs. The proxy removes its own: a harness's folder when that harness ended and another starts, and
    the last at the process's exit (`Pipe.end`). Starts a bare `car-harness serve` (every CAR_NO_REAL_* guard set, as
    GuardPipeTests); skipped where none is built."""

    def test_a_proxied_process_leaves_no_registry_folder_in_temp(self):
        package = _package()
        if not package.harness().is_file():
            self.skipTest("car-harness is not built (%s)" % package.harness())
        folder = tempfile.TemporaryDirectory(prefix="car-coreproxy-temp-")
        self.addCleanup(folder.cleanup)
        temp = Path(folder.name)
        environment = dict(os.environ, **package.GUARDS, TEMP=str(temp), TMP=str(temp))
        environment["CAR_NO_REAL_REGISTRY"] = str(temp / "registry-of-the-test")
        environment.pop("CAR_COREPROXY_FAULT", None)
        environment.pop("CODEX_AR_COREPROXY_COUNT", None)
        done = subprocess.run([sys.executable, "-X", "utf8", "-c", _ONE_PROCESS, str(PROXY)], cwd=str(temp),
                              env=environment, capture_output=True, text=True, encoding="utf-8", timeout=120,
                              creationflags=package.NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr)
        seen = done.stdout.splitlines()
        self.assertEqual(len(seen), 2, done.stdout)
        self.assertEqual(len(seen[0].split()), 1, seen)               # the first harness's folder, while it ran
        self.assertEqual(len(seen[1].split()), 1, seen)               # the second's alone: the ended one's is gone
        self.assertNotEqual(seen[0], seen[1], seen)
        self.assertEqual(sorted(each.name for each in temp.glob("car-coreproxy-registry-*")), [])  # none at exit


import importlib  # noqa: E402 - the reference's modules, loaded where the tests need them


if __name__ == "__main__":
    unittest.main()
