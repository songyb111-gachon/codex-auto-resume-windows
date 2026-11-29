"""The Rust lane's stub runs on a machine of its own (seat corefix, tests/rustdiff/shim.py).

On the Rust core (CODEX_AR_CORE=rust) a test's call of the bridge, the MCP server or the command line is a run of
car-core-stub. The test's stand-ins for `winreg`, the toast, the shortcuts and the default homes are Python patches the
stub cannot see, so without its own machine the stub wrote this PC's registry (a protocol handler pointing at a deleted
scratch home was found on 2026-11-30) and could raise a real toast, as test_downgrade's cancel once did from Python
(tests/no_real_toast.py). Held here: what the stub's environment replaces and what it keeps, that a refused toast fails
the running test through no_real_toast, that the lane starts its own servers with the Popen it took before any test
(wiregolden's ProcessRefused refuses the product's starts, not the lane's), and - where the stub is built - that it
makes its private registry where it is told and refuses to run where it cannot.

Nothing here writes the registry, raises a toast or starts the product.
"""
from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
RUSTDIFF = ROOT / "tests" / "rustdiff"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, RUSTDIFF / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


shim = _load("rust_stub_machine_shim", "shim.py")


class EnvironmentTests(unittest.TestCase):
    REAL = {"APPDATA": shim._APPDATA or "C:\\Users\\Someone\\AppData\\Roaming", "USERPROFILE": "C:\\Users\\Someone",
            "PATH": "C:\\Windows"}

    def test_the_registry_toast_ipc_and_engine_guards_are_always_on(self):
        made = shim.stub_environment(["status"], dict(self.REAL))
        folder = shim._machine_folder()
        self.assertEqual(made["CAR_NO_REAL_REGISTRY"], str(folder / "registry"))
        self.assertEqual(made["CAR_NO_REAL_TOAST"], str(folder / "toasts.txt"))
        self.assertEqual((made["CAR_NO_REAL_IPC"], made["CAR_NO_REAL_ENGINE"]), ("1", "1"))
        self.assertTrue(Path(made["CAR_NO_REAL_REGISTRY"]).is_absolute())

    def test_what_would_be_this_pcs_own_is_a_scratch_folder(self):
        made = shim.stub_environment(["status"], dict(self.REAL, APPDATA=shim._APPDATA))
        folder = str(shim._machine_folder())
        for name in ("CODEX_HOME", "CODEX_AUTO_RESUME_HOME", "APPDATA", "CODEX_AUTO_RESUME_DESKTOP"):
            with self.subTest(name):
                self.assertTrue(made[name].startswith(folder), made[name])
        # The profile itself is the test's: the watcher's object names are made from it, as the Python side's are.
        self.assertEqual((made["USERPROFILE"], made["PATH"]), (self.REAL["USERPROFILE"], self.REAL["PATH"]))

    def test_what_the_test_named_is_kept(self):
        own = {"CODEX_HOME": "D:\\scratch\\codex", "CODEX_AUTO_RESUME_HOME": "D:\\scratch\\home",
               "APPDATA": "D:\\scratch\\roaming", "CODEX_AUTO_RESUME_DESKTOP": "D:\\scratch\\desktop"}
        made = shim.stub_environment(["status"], dict(self.REAL, **own))
        for name, value in own.items():
            with self.subTest(name):
                self.assertEqual(made[name], value)
        plugin = shim.stub_environment(["status"], dict(self.REAL, CODEX_AUTO_RESUME_PLUGIN_HOME="D:\\plugin"))
        self.assertNotIn("CODEX_AUTO_RESUME_HOME", plugin)

    def test_a_home_on_the_command_line_is_the_home(self):
        for arguments in (["--home", "D:\\scratch\\home", "status"], ["--home=D:\\scratch\\home", "status"]):
            with self.subTest(arguments):
                self.assertNotIn("CODEX_AUTO_RESUME_HOME", shim.stub_environment(arguments, dict(self.REAL)))

    def test_an_empty_value_is_no_value(self):
        made = shim.stub_environment(["status"], dict(self.REAL, CODEX_HOME="", APPDATA=""))
        folder = str(shim._machine_folder())
        self.assertTrue(made["CODEX_HOME"].startswith(folder))
        self.assertTrue(made["APPDATA"].startswith(folder))


class RefusedToastTests(unittest.TestCase):
    def test_each_refused_toast_is_an_attempt_no_real_toast_fails_the_test_for(self):
        record = shim._machine_folder() / "toasts.txt"
        guard = types.SimpleNamespace(_hits=[])
        start = shim._MACHINE["toasts"]
        try:
            with mock.patch.dict(sys.modules, {"no_real_toast": guard}):
                with open(record, "a", encoding="utf-8") as handle:
                    handle.write("toast\ntoast\n")
                shim._refused_toasts()
                self.assertEqual(guard._hits, [{"where": None, "claimed": False}] * 2)
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 2, "an attempt is handed on once")
                with open(record, "a", encoding="utf-8") as handle:
                    handle.write("toast\n")
                shim._refused_toasts()
                self.assertEqual(len(guard._hits), 3)
        finally:
            record.unlink(missing_ok=True)
            shim._MACHINE["toasts"] = start

    def test_a_stub_run_hands_its_refusals_on_and_starts_no_thread(self):
        calls, given = [], []

        def started(command, **keywords):
            keywords["stdout"].write(b"out")
            keywords["stderr"].write(b"err")
            process = mock.Mock()
            process.stdin.write.side_effect = given.append
            process.wait.return_value = 4
            return process

        def no_thread(*_args, **_kwargs):
            raise AssertionError("a stub run started a thread")

        with mock.patch.object(shim, "_refused_toasts", lambda: calls.append(True)), \
                mock.patch.object(shim, "LANE_POPEN", side_effect=started) as popen, \
                mock.patch("threading.Thread", no_thread):
            done = shim.run_stub(["bridge", "serve"], b"{}\n")
        self.assertEqual((done.returncode, done.stdout, done.stderr), (4, b"out", b"err"))
        self.assertEqual(given, [b"{}\n"])
        self.assertEqual(calls, [True])
        self.assertEqual(popen.call_args.kwargs["env"]["CAR_NO_REAL_IPC"], "1")


class LanePopenTests(unittest.TestCase):
    def test_a_test_that_refuses_every_start_refuses_the_products_not_the_lanes(self):
        class Refused(BaseException):
            pass

        def refused(*_args, **_kwargs):
            raise Refused("a test that starts no process")

        proxies = [_load("rust_stub_machine_" + name, name + ".py") for name in ("engineproxy", "surfaceproxy",
                                                                                 "planproxy")]
        real = subprocess.Popen
        with mock.patch.object(subprocess, "Popen", refused):
            self.assertIs(shim.LANE_POPEN, real)
            for proxy in proxies:
                with self.subTest(proxy.__name__):
                    self.assertIs(proxy._lane_popen(), real)
            with self.assertRaises(Refused):
                subprocess.Popen(["nothing"])


def _stub() -> Path:
    return shim.executable()


@unittest.skipUnless(_stub().is_file(), "car-core-stub is not built here (cargo build --release in rust/)")
class BuiltStubTests(unittest.TestCase):
    def run_stub(self, registry: str):
        with tempfile.TemporaryDirectory(prefix="car-corefix-stub-") as scratch:
            environment = shim.stub_environment(["--home", scratch, "defaults"], dict(os.environ))
            environment["CAR_NO_REAL_REGISTRY"] = registry if registry != "<scratch>" else str(Path(scratch) / "hives")
            done = subprocess.run([str(_stub()), "bridge", "--home", str(Path(scratch) / "home"), "defaults"],
                                  capture_output=True, env=environment, stdin=subprocess.DEVNULL, timeout=120,
                                  creationflags=NO_WINDOW)
            hives = sorted(path.name for path in (Path(scratch) / "hives").glob("*.hive"))
        return done, hives

    def test_the_stub_makes_its_registry_where_it_is_told(self):
        done, hives = self.run_stub("<scratch>")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(len(hives), 2, hives)
        self.assertTrue(hives[0].endswith("-machine.hive") and hives[1].endswith("-user.hive"), hives)

    def test_the_stub_refuses_to_run_where_it_cannot_make_one(self):
        done, hives = self.run_stub("not\\absolute")
        self.assertEqual(done.returncode, 3)
        self.assertEqual(done.stdout, b"")
        self.assertIn(b"the real registry would be next", done.stderr)
        self.assertEqual(hives, [])


if __name__ == "__main__":
    unittest.main()
