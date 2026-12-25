"""The engine proxy's own rules (seat coreharness, tests/rustdiff/engineproxy.py), held on the Python lane.

On the Rust core (CODEX_AR_CORE=rust) a test's engine is car-engine in `car-harness serve`, and what the engine is handed -
a plug's errand guards, its view, its route, the engine's adopted policy - is the Python side's half of the pipe. These are
the rules of that half that the Rust-core runs of test_plug_points, test_launch_pool and test_checkup rest on, held here
where no Rust build is needed: the server is started as the engine package loads (not inside the first engine's caller,
whose clock checkup's budget reads), a guard enters once, a plug object's methods are callables and `takes_words` is read
as an attribute, a view kept after its engine call reads the store as the reference's kept view does, and `engine.managed`
is handed on field by field whatever the test assigned.

Nothing here starts a process: the server's start is recorded, never made.
"""
from __future__ import annotations

import importlib.util
from pathlib import Path
import sys
import types
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "src") not in sys.path:
    sys.path.insert(0, str(ROOT / "src"))

from codex_auto_resume import managed as admin  # noqa: E402
from codex_auto_resume.engine import options as reference_options  # noqa: E402


def _proxy():
    """engineproxy.py loaded afresh, under a name of its own (its PIPE is this copy's)."""
    spec = importlib.util.spec_from_file_location("rust_proxy_harness_engineproxy",
                                                  ROOT / "tests" / "rustdiff" / "engineproxy.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FakeEngine:
    def __init__(self, store=None):
        self.asked, self.store, self.home_key = [], store, "home"

    def _callback(self, args):
        self.asked.append(list(args))
        return 1234.5 if args[:2] == ["view", "now"] else True

    def last_usage(self):
        return (1.0, [])


class StartTests(unittest.TestCase):
    def test_the_server_starts_as_the_engine_package_loads_before_any_engine(self):
        proxy = _proxy()
        started = []

        def popen(arguments, **keywords):
            started.append(arguments)
            return types.SimpleNamespace(poll=lambda: None)
        package = types.ModuleType("rust_proxy_harness_engine_package")
        package.Engine = object
        with mock.patch.object(proxy, "_lane_popen", lambda: popen), \
                mock.patch.object(reference_options.OptionsMixin, "__init__", reference_options.OptionsMixin.__init__):
            proxy.install(package)
        self.assertEqual(started, [[str(proxy.harness()), "serve"]])
        self.assertIs(package.Engine, proxy.Engine)

    def test_a_server_that_cannot_start_there_leaves_the_package_loading(self):
        proxy = _proxy()

        def refused(arguments, **keywords):
            raise FileNotFoundError(arguments[0])
        package = types.ModuleType("rust_proxy_harness_engine_package")
        with mock.patch.object(proxy, "_lane_popen", lambda: refused), \
                mock.patch.object(reference_options.OptionsMixin, "__init__", reference_options.OptionsMixin.__init__):
            proxy.install(package)
        self.assertIsNone(proxy.PIPE.process)


def _by_path(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "tests" / "rustdiff" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class RealWorldTests(unittest.TestCase):
    """car-platform realworld.rs (seat coreport2) refuses a power action where CAR_NO_REAL_POWER is set and a window or
    program of ours where CAR_NO_REAL_LAUNCH is: every Rust process the lane starts is given both - the stub, the engine
    proxy's and the surface proxy's car-harness, and every worker of the lane (whose children inherit them). Seat
    guardfix: the same for CAR_NO_REAL_SECRETS (this PC's Credential Manager) and CAR_NO_REAL_NETWORK (beyond 127.0.0.1,
    gh among it)."""
    GUARDS = {"CAR_NO_REAL_POWER": "1", "CAR_NO_REAL_LAUNCH": "1", "CAR_NO_REAL_SECRETS": "1", "CAR_NO_REAL_NETWORK": "1"}

    def assertGuarded(self, environment):
        self.assertEqual({name: environment.get(name) for name in self.GUARDS}, self.GUARDS)

    def test_the_stub_runs_with_both_each_recording_beside_the_toasts(self):
        shim = _by_path("rust_proxy_harness_shim", "shim.py")
        folder = shim._machine_folder()
        records = {"CAR_NO_REAL_POWER": str(folder / "power.txt"), "CAR_NO_REAL_LAUNCH": str(folder / "launches.txt"),
                   "CAR_NO_REAL_SECRETS": str(folder / "secrets.txt"), "CAR_NO_REAL_NETWORK": str(folder / "network.txt")}
        for given in ({"PATH": "C:\\Windows"}, {name: "" for name in records},
                      dict(self.GUARDS)):          # the lane's workers' own
            with self.subTest(given=given):
                made = shim.stub_environment(["status"], given)
                self.assertEqual({name: made[name] for name in records}, records)
                self.assertEqual(Path(made["CAR_NO_REAL_TOAST"]).parent, Path(made["CAR_NO_REAL_POWER"]).parent)
        # A file the test named itself is kept, as its other own values are.
        own = {"CAR_NO_REAL_POWER": "D:\\scratch\\power.txt", "CAR_NO_REAL_LAUNCH": "D:\\scratch\\launches.txt",
               "CAR_NO_REAL_SECRETS": "D:\\scratch\\secrets.txt", "CAR_NO_REAL_NETWORK": "D:\\scratch\\network.txt"}
        made = shim.stub_environment(["status"], dict(own))
        self.assertEqual({name: made[name] for name in own}, own)

    def recorded_start(self, module, start):
        seen = []

        def popen(arguments, **keywords):
            seen.append(keywords.get("env"))
            return types.SimpleNamespace(poll=lambda: None)
        with mock.patch.object(module, "_lane_popen", lambda: popen), \
                mock.patch.dict("os.environ", {name: "" for name in self.GUARDS}):
            start()
        self.assertEqual(len(seen), 1)
        self.assertIsNotNone(seen[0], "started with an environment of its own")
        return seen[0]

    def test_the_engine_proxys_server_runs_with_both(self):
        proxy = _proxy()
        self.assertGuarded(self.recorded_start(proxy, proxy.PIPE.start))

    def test_the_surface_proxys_server_runs_with_both(self):
        surface = _by_path("rust_proxy_harness_surfaceproxy", "surfaceproxy.py")
        pipe = surface.Pipe()
        self.assertGuarded(self.recorded_start(surface, pipe.start))
        pipe.process = None                     # its stop, registered at exit, has nothing to end
        if pipe.home:
            import shutil
            shutil.rmtree(pipe.home, ignore_errors=True)

    def test_every_worker_of_the_lane_runs_with_both(self):
        lanes = _by_path("rust_proxy_harness_rust_lanes", "rust_lanes.py")
        self.assertGuarded(lanes.ENVIRONMENT)


class EditionStubTests(unittest.TestCase):
    """Each lane's stub hands the plug its edition's codex-auto-resume.exe hands car-bin: the standard workspace's
    car-core-stub the NULL plug, the advanced workspace's example of the same body car-adv's (seat coreharness)."""
    STANDARD = ROOT / "src" / "rust" / "target" / "release" / "car-core-stub.exe"
    ADVANCED = ROOT / "src" / "advanced" / "rust" / "target" / "release" / "examples" / "car-core-stub.exe"

    def test_the_advanced_lane_starts_the_advanced_stub(self):
        shim = _by_path("rust_proxy_harness_shim_edition", "shim.py")
        for edition, expected in (("advanced", self.ADVANCED), ("standard", self.STANDARD), ("", self.STANDARD)):
            with self.subTest(edition=edition), \
                    mock.patch.dict("os.environ", {"CODEX_AR_EDITION": edition, "CODEX_AR_CORE_EXE": "",
                                                   "CARGO_TARGET_DIR": ""}):
                self.assertEqual(shim.executable(), expected)

    def test_the_stub_answers_for_this_repository(self):
        shim = _by_path("rust_proxy_harness_shim_root", "shim.py")
        self.assertEqual(shim.stub_environment(["status"], {})["CODEX_AR_PROJECT_ROOT"], str(ROOT))
        self.assertEqual(shim.stub_environment(["status"], {"CODEX_AR_PROJECT_ROOT": "D:\\elsewhere"})
                         ["CODEX_AR_PROJECT_ROOT"], "D:\\elsewhere")

    def test_the_stub_is_told_which_plug_the_tests_edition_plug_answers(self):
        """Seat core5: the reference's command line asks `edition.plug`; the advanced stub is told what it answers - its
        own (the installation's), a test's NULL, or anything else as the advanced plug - and the test's stand-in is
        read, never called (a test may count its calls)."""
        from codex_auto_resume import edition
        shim = _by_path("rust_proxy_harness_shim_plug", "shim.py")
        self.assertEqual(shim.stub_plug(), "installation")
        with mock.patch.object(edition, "plug", return_value=edition.NULL) as found:
            self.assertEqual(shim.stub_plug(), "null")
        found.assert_not_called()
        with mock.patch.object(edition, "plug", return_value=object()) as found:
            self.assertEqual(shim.stub_plug(), "advanced")
        found.assert_not_called()
        with mock.patch.object(edition, "plug") as found:
            self.assertEqual(shim.stub_plug(), "advanced")
        found.assert_not_called()
        with mock.patch.dict(sys.modules, {"codex_auto_resume.edition": None}):
            self.assertEqual(shim.stub_plug(), "installation")

    def test_each_stub_says_its_edition(self):
        """Where both are built (the Rust lanes; the Python lanes have no cargo build): `bridge status` of a scratch home
        says the edition each stub's plug is."""
        missing = [str(path) for path in (self.STANDARD, self.ADVANCED) if not path.is_file()]
        if missing:
            self.skipTest("not built: %s" % ", ".join(missing))
        shim = _by_path("rust_proxy_harness_shim_run", "shim.py")
        import shutil
        installed = shim.overlay_root({})        # the repository, and the advanced package beside the core's in src
        try:
            shim._place(ROOT / "src" / "advanced" / "src" / "codex_auto_resume_advanced",
                        installed / "src" / "codex_auto_resume_advanced")
            self._editions(shim, installed)
        finally:
            shutil.rmtree(str(installed), ignore_errors=True)

    def _editions(self, shim, installed):
        import json
        import subprocess
        import tempfile
        # Seat core5: the advanced stub told what the test's edition.plug answers (shim.stub_plug): the installation's
        # - NULL in the repository, the advanced plug where the package sits beside the core's -, a test's NULL, or
        # a test's advanced plug; told nothing (outside the shim), the advanced plug.
        runs = ((self.STANDARD, "standard", None, None), (self.ADVANCED, "advanced", None, None),
                (self.ADVANCED, "standard", "installation", None), (self.ADVANCED, "standard", "null", None),
                (self.ADVANCED, "advanced", "advanced", None), (self.ADVANCED, "advanced", "installation", installed))
        with tempfile.TemporaryDirectory(prefix="car-proxy-harness-") as home:
            for stub, edition, told, root in runs:
                with self.subTest(stub=stub.parent.name, told=told, installed=root is not None):
                    environment = shim.stub_environment(["--home", home, "status"], {
                        name: value for name, value in __import__("os").environ.items()
                        if name not in ("CODEX_AR_PROJECT_ROOT", "CODEX_AR_CORE", shim.STUB_PLUG)})
                    environment.update(CAR_NO_REAL_ENGINE="1", CODEX_AUTO_RESUME_CODEX_EXE=str(
                        Path(home) / "no-codex" / "codex.exe"))
                    if told:
                        environment[shim.STUB_PLUG] = told
                    if root is not None:
                        environment["CODEX_AR_PROJECT_ROOT"] = str(root)
                    done = subprocess.run([str(stub), "bridge", "--home", home, "status"], capture_output=True,
                                          env=environment, stdin=subprocess.DEVNULL, timeout=120,
                                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
                    self.assertEqual(done.returncode, 0, done.stderr[-400:])
                    self.assertEqual(json.loads(done.stdout)["status"]["edition"], edition)

    def test_the_advanced_stub_never_reaches_this_pcs_credential_manager_network_or_hands(self):
        """Seat guardfix (REVIEW-gate2 FIX 3): the advanced example sets CAR_NO_REAL_SECRETS and CAR_NO_REAL_NETWORK
        itself where they are not named, before anything runs, and installs its cards' world - the product's, every
        hand that acts outside answered as car-adv's bare world answers - before car-adv's plug installs the product's.
        Read from its source: running it without the guards would read this PC's Credential Manager."""
        source = (ROOT / "src" / "advanced" / "rust" / "crates" / "car-adv-bin" / "examples" / "car-core-stub.rs").read_text(
            encoding="utf-8").replace("\r\n", "\n")
        guards = source[source.index("const GUARDS"):source.index("fn main()")]
        for name in ("NO_REAL_SECRETS", "NO_REAL_NETWORK"):
            self.assertIn("car_platform::realworld::%s" % name, guards)
        main = source[source.index("fn main()"):]
        self.assertLess(main.index("set_var(name, \"1\")"), main.index("corestub::main_with"))
        plug = source[source.index("fn advanced_plug"):source.index("fn advanced_plugs")]
        self.assertLess(plug.index("install_world(stub_world("), plug.index("plug_in("))
        world = source[source.index("fn stub_world"):source.index("fn advanced_plug")]
        for hand in ("start", "run", "account_read", "account_switch", "restart_run", "accounts_add",
                     "accounts_read_one", "accounts_put_in", "measuring"):
            self.assertIn("        %s: bare.%s,\n" % (hand, hand), world)
        self.assertIn("..car_adv::product::surfaces::world(paths, root)", world)

    def test_the_built_advanced_stub_refuses_and_records_each_secret_it_reads(self):
        """Where it is built: `bridge serve` of a scratch home asks the courier's and the local API's cards, which read
        their secrets; each read is refused and kept in the machine folder's secrets.txt (never the secret), and the
        cards answer nothing saved."""
        import json
        import subprocess
        import tempfile
        if not self.ADVANCED.is_file():
            self.skipTest("not built: %s" % self.ADVANCED)
        shim = _by_path("rust_proxy_harness_shim_secrets", "shim.py")
        with tempfile.TemporaryDirectory(prefix="car-proxy-harness-") as home:
            environment = shim.stub_environment(["--home", home, "serve"], {
                name: value for name, value in __import__("os").environ.items()
                if name not in ("CODEX_AR_PROJECT_ROOT", "CODEX_AR_CORE") and not name.startswith("CAR_NO_REAL_")})
            environment.update(CAR_NO_REAL_ENGINE="1", CODEX_AUTO_RESUME_CODEX_EXE=str(Path(home) / "no-codex" / "codex.exe"))
            record = Path(environment["CAR_NO_REAL_SECRETS"])
            before = record.read_text(encoding="utf-8").splitlines() if record.is_file() else []
            requests = "".join(json.dumps({"id": index, "command": command}) + "\n"
                               for index, command in enumerate(("advanced-courier", "advanced-api"), 1))
            done = subprocess.run([str(self.ADVANCED), "bridge", "--home", home, "serve"], input=requests.encode(),
                                  capture_output=True, env=environment, timeout=180,
                                  creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            self.assertEqual(done.returncode, 0, done.stderr[-400:])
            replies = [json.loads(line)["reply"]["result"] for line in done.stdout.decode("utf-8").splitlines()]
            self.assertTrue(all(not channel["saved"] for channel in replies[0]["channels"]))
            self.assertFalse(replies[1]["token_saved"])
            fresh = record.read_text(encoding="utf-8").splitlines()[len(before):]
            self.assertIn("secret\tread\tCodexAutoResume/advanced/local_api/token", fresh)
            self.assertTrue(all(line.startswith("secret\tread\tCodexAutoResume/advanced/") for line in fresh), fresh)
            record.write_text("\n".join(before + [""]) if before else "", encoding="utf-8")


class BundledDataTests(unittest.TestCase):
    """A test that points a bundled data file elsewhere (`reported.BUNDLED`) gets a stub whose installation holds that
    file where the Rust core reads it - the repository for everything else (seat coreharness round 3, shim.py
    `overlay_root`) - and taking the installation away again leaves the repository's own files where they are."""

    def test_the_patched_file_is_the_installations_and_the_rest_the_repositorys(self):
        import json
        import shutil
        import tempfile
        shim = _by_path("rust_proxy_harness_shim_overlay", "shim.py")
        data = ROOT / "src" / "codex_auto_resume" / "data"
        self.assertEqual(shim._data_patched(), {}, "nothing patched: the repository's own installation")
        with tempfile.TemporaryDirectory(prefix="car-proxy-harness-") as folder:
            counts = Path(folder) / "reported-0.json"
            counts.write_text(json.dumps({"format": "x", "versions": []}), encoding="utf-8")
            module = types.ModuleType("codex_auto_resume.compat.reported")
            module.BUNDLED = counts
            with mock.patch.dict(sys.modules, {"codex_auto_resume.compat.reported": module}):
                patched = shim._data_patched()
            self.assertEqual(patched, {"reported.json": counts})
            root = shim.overlay_root(patched)
            try:
                placed = root / "src" / "codex_auto_resume" / "data"
                self.assertEqual((placed / "reported.json").read_bytes(), counts.read_bytes())
                self.assertEqual((placed / "codex_compat.json").read_bytes(), (data / "codex_compat.json").read_bytes())
                self.assertEqual((root / ".codex-plugin" / "plugin.json").read_bytes(),
                                 (ROOT / ".codex-plugin" / "plugin.json").read_bytes())
            finally:
                shutil.rmtree(str(root))
            self.assertTrue((data / "reported.json").is_file(), "the repository's own file is left")
            self.assertTrue((ROOT / ".codex-plugin" / "plugin.json").is_file())
            self.assertTrue(counts.is_file(), "the test's own file is left")


class PlugObjectTests(unittest.TestCase):
    def test_a_guard_enters_once(self):
        proxy = _proxy()
        engine = FakeEngine()
        guard = proxy._HarnessGuard(engine)
        with guard as first:
            pass
        with guard as again:
            pass
        self.assertEqual((first, again), (True, False))
        self.assertEqual(engine.asked, [["guard_enter"], ["guard_exit"]])

    def test_methods_are_callables_and_takes_words_is_whatever_is_there(self):
        proxy = _proxy()

        class Lookup:
            @property
            def resume(self):
                raise RuntimeError("no")
        self.assertFalse(proxy.Engine._has(type("N", (), {"resume": 2})(), "resume"))
        self.assertFalse(proxy.Engine._has(Lookup(), "resume"))
        self.assertTrue(proxy.Engine._has(type("R", (), {"resume": lambda self: None})(), "resume"))
        self.assertTrue(proxy.Engine._has(type("W", (), {"takes_words": False})(), "takes_words"))
        self.assertFalse(proxy.Engine._has(object(), "takes_words"))

    def test_takes_words_is_read_never_called(self):
        proxy = _proxy()
        engine = proxy.Engine.__new__(proxy.Engine)

        class Words:
            def takes_words(self):
                return True
        self.assertEqual(engine._plug_object(Words(), "takes_words", []), {"value": False})
        self.assertEqual(engine._plug_object(type("T", (), {"takes_words": True})(), "takes_words", []),
                         {"value": True})


class ViewTests(unittest.TestCase):
    def test_a_view_kept_after_its_call_reads_the_store_at_its_moment(self):
        proxy = _proxy()
        rows = [{"interruption_id": "a", "home_key": "home"}, {"interruption_id": "b", "home_key": "other"}]
        store = types.SimpleNamespace(records_in=lambda states, home_key=None: [
            row for row in rows if home_key is None or row["home_key"] == home_key])
        engine = FakeEngine(store)
        view = proxy._HarnessView(engine)
        self.assertEqual(view.now, 1234.5)
        view.records_in({"queued"})
        self.assertEqual(engine.asked[-1], ["view", "records_in", [["queued"]]], "during the call: car-engine's view")
        view.let_go()
        asked = len(engine.asked)
        self.assertEqual(view.records_in({"queued"}), [rows[0]])
        self.assertEqual((view.now, view.last_usage(), len(engine.asked)), (1234.5, (1.0, []), asked))


class ManagedTests(unittest.TestCase):
    def test_what_a_test_assigns_is_handed_on_field_by_field(self):
        proxy = _proxy()
        engine = proxy.Engine.__new__(proxy.Engine)
        object.__setattr__(engine, "managed", types.SimpleNamespace(disable_auto_resume=True))
        fields = engine._managed_fields()
        self.assertEqual(set(fields), set(admin.Managed.__dataclass_fields__))
        self.assertIs(fields["disable_auto_resume"], True)
        self.assertEqual(fields["quiet_hours"], [])


if __name__ == "__main__":
    unittest.main()
