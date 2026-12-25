"""Gate check 4, its scratch half (DECISIONS.md "When the port may go to dev and main", seat updown): an upgrade from
v0.6.26 (Python) to Rust and back down keeps settings, history, arming and waiting recoveries, and repair works.

Each proof builds a v0.6.26 installation on a scratch home with the tag's own installer, exactly as tests/test_rust_install.py
does it (its Scratch, its stages, its stand-ins: the JSON registry, test-only mutex and lock names, the outside gate and
Codex stood in, the stub core handing the installer's commands to tests/install_double.py), and fills it through the
tag's own code - never by hand:

* settings with values off their defaults (config.update_settings), among them the watcher's tray icon and
  notifications off, so a watcher started here draws nothing;
* one recovery in every state the tag's store knows (machine.STATES: the waiting ones are the waiting recoveries, the
  final ones the history), one conversation switched off, a log line;
* the advanced edition: a capability turned on and kept on and another watched, through the tag's own bridge as the
  Dashboard asks it (advanced-list, advanced-arm), a saved account and the adopted advanced registry (#70 item 5);
* schema variants: the same state written down to schema 4 and 3 by the tag's own `downgrade-state`.

Then the Rust installer (src/setup/rust/install.ps1 as rust_release.py stages it) updates it as a person's update
runs it, and repairs it; the bootstrap's way back (scripts/bootstrap.ps1's rule for the target's schema, its
Stop-WatcherBeforeOlder) and v0.6.26's own installer take it back down. At every step:

* the installers keep every byte of config\\, logs\\ and accounts\\ (D13) until something of the product reads the state;
* what the home holds is read the same by both sides' own readers - the bridge the Dashboard reads (settings,
  pending-all, history, advanced-list) and the command line's `pending --all --json` - the built Rust core
  (`src/rust/target/release`, `src/advanced/rust/target/release`) after the update and the repair, the tag's own Python before
  the update and after the way back; the reference reads a copy taken before the update, so the Rust side reads the
  state exactly as the update left it, at its schema;
* a watcher starts on a copy of the home: the real Rust host (src/gui/host.sources compiled as make_gui.ps1 compiles it,
  with the edition's car_core.dll) after the repair, the tag's own watcher after the way back; each is stopped by its
  own `stop`.

Further down (standard): from the Rust installation, the bootstrap's Convert-StateForOlder - the installed core's
`downgrade-state --to <N> --stop-watcher` through car-legacy, here with the real core in app\\bin - converts the state
for a version on schema 4 (v0.6.14) and 3 (v0.6.10); that version's own store reads it as it reads the same state
converted by v0.6.26's own `downgrade-state`.

What stays the live half (the main session's acceptance on this PC): the real core's `setup` (it writes HKCU, so the
double answers it here), the real registry values and entry, the installed host with its tray, an update through the
published Setup exe.

Nothing here shows a window, touches the real install, the registry, the installed watcher or Codex, or reaches the
network: every home is a scratch folder, every reference process runs behind tests/rustdiff/refguard.py, and every Rust
process gets CAR_NO_REAL_ENGINE=1 and a Codex path where nothing is.
"""
from __future__ import annotations

import atexit
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
_TESTS = str(ROOT / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import released  # noqa: E402
from rustdiff import intended  # noqa: E402
import test_rust_install as proofs  # noqa: E402

REFERENCE = proofs.REFERENCE
NO_WINDOW = proofs.NO_WINDOW
NO_CODEX = released.refguard.NO_CODEX
CORE = {edition: folder / "codex-auto-resume.exe" for edition, folder in proofs.RELEASE.items()}
DLL = {edition: folder / "car_core.dll" for edition, folder in proofs.RELEASE.items()}
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
STARTED = "watcher started (pid"
# The older versions a further-down conversion is read by: the first of each schema's readers in the bootstrap's table.
OLDER = {4: "v0.6.14", 3: "v0.6.10"}
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"
OTHER = "0a1b2c3d-0001-7000-8000-000000000002"
# Every file of the state a reader may open, and so rewrite: compared by what the readers make of it, not by its bytes,
# once something of the product has read it.
OPENED = re.compile(r"^config/(state\.sqlite|advanced/advanced\.sqlite)(-journal|-wal|-shm)?$")
LOG = "logs/auto-resume.log"
LOG_LINE = "2026-11-25 12:00:00 INFO kept from v0.6.26 (updown)\n"
SETTINGS = {"show_tray": False, "notifications": False, "notification_card": False, "interface_language": "ko",
            "max_recovery_attempts": 7, "theme": "dark", "retry_timing": "conservative", "detection_lookback_hours": 12.0,
            "notify_needs_you": True, "custom_message": "Please carry on (updown)."}
# The bridge's reads, as the Dashboard asks them; the advanced edition adds its capabilities' list.
READS = (("settings", None), ("pending-all", None), ("history", None))
ADVANCED_READS = (("advanced-list", {}),)


# goal_continuation's listing fields the #70 goal try changes (DECISIONS.md "Goal continuation on unmeasured engines:
# try, verify, fall back"; intended entries GF3-listing-m2b and pyword-updown-goal-try), as diffs_advsurface_goaltried
# reads them: a field the row does not have is "<absent>".
GOAL_TRY_FIELDS = ("tried", "warnings", "check", "measurements")
# The option v0.6.27 added to account_auto_switch (issue #74; intended entry acctmask-full-email-option), as the listing shows
# it to a person who never touched it: off. v0.6.26 does not list it.
FULL_EMAIL = {"key": "full_email", "choices": [1, 2], "default": 2, "value": 2}


def beta_revisions() -> dict:
    """car-adv-policy registry.rs BETA_REVISIONS: the statement revisions a v0.6.27 beta raised in the product's registry alone
    (its `definitions()` stay the tag's), {capability: revision}."""
    text = (ROOT / "src" / "advanced" / "rust" / "crates" / "car-adv-policy" / "src" / "registry.rs").read_text(encoding="utf-8")
    found = re.search(r"^pub const BETA_REVISIONS: &\[\(&str, i64\)\] = &\[(.*?)\];$", text, re.M)
    if found is None:
        raise AssertionError("registry.rs has no BETA_REVISIONS")
    return {name: int(number) for name, number in re.findall(r'\("([a-z_]+)", (\d+)\)', found.group(1))}


BETA_REVISIONS = beta_revisions()


def goal_try(reply: dict) -> dict:
    row = {each["id"]: each for each in reply["result"]["capabilities"]}["goal_continuation"]
    return {field: row.get(field, "<absent>") for field in GOAL_TRY_FIELDS}


# ------------------------------------------------------------------------------------------------ the reference
_TREES: dict = {}


def tree(edition: str) -> Path:
    """v0.6.26's `src` for `edition`, laid out as its installation lays it: <root>\\app\\src with core (and, advanced, the
    advanced package beside it, where edition.name looks), the plugin manifest in <root>\\app\\.codex-plugin, and a
    runtime\\python.exe at the root - what makes v0.6.26 an installation rather than a source run (the advanced
    registry offers python_choice only there: registry.on_an_installation). The runtime is an empty file: it is looked
    at, never started."""
    if edition not in _TREES:
        core = released.package(REFERENCE)
        folder = Path(tempfile.mkdtemp(prefix="car-updown-ref-"))
        atexit.register(shutil.rmtree, folder, True)
        shutil.copytree(core / "codex_auto_resume", folder / "app" / "src" / "codex_auto_resume")
        if edition == "advanced":
            shutil.copytree(proofs.advanced_package() / "codex_auto_resume_advanced",
                            folder / "app" / "src" / "codex_auto_resume_advanced")
        shutil.copytree(core.parent / ".codex-plugin", folder / "app" / ".codex-plugin")
        (folder / "runtime").mkdir()
        (folder / "runtime" / "python.exe").write_bytes(b"")
        _TREES[edition] = folder / "app" / "src"
    return _TREES[edition]


def machine_env(scratch, **extra) -> dict:
    """The scratch PC's environment for a product process of either side: the scratch profile, LOCALAPPDATA, APPDATA,
    TEMP and Codex home; no test forward, no double, no interpreter of this checkout's; no real engine."""
    environment = {name: value for name, value in scratch.env().items()
                   if not name.upper().startswith(("CODEX_AUTO_RESUME_TEST_CORE", "CAR_DOUBLE", "PYTHON"))}
    environment.update(HOME=str(scratch.profile), CAR_NO_REAL_ENGINE="1", CODEX_AUTO_RESUME_CODEX_EXE=NO_CODEX,
                       PYTHONDONTWRITEBYTECODE="1")
    environment.update(extra)
    return environment


def reference(scratch, edition: str, script: str, *arguments, stdin: str | None = None, home: Path | None = None,
              timeout: float = 300) -> subprocess.CompletedProcess:
    """`script` on v0.6.26's own package (tree(edition)), behind refguard, on the scratch PC."""
    source = tree(edition)
    environment = machine_env(scratch, PYTHONPATH=str(source), CODEX_AUTO_RESUME_PLUGIN_HOME=str(home or scratch.home))
    environment = released.refguard.environment(environment)
    return subprocess.run([sys.executable, "-X", "utf8", "-c", released.refguard.boot([source]), script,
                           *map(str, arguments)], input=stdin, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", env=environment, cwd=str(scratch.folder), creationflags=NO_WINDOW,
                          timeout=timeout)


def rust(scratch, edition: str, *words: str, stdin: str | None = None, home: Path | None = None,
         timeout: float = 300) -> subprocess.CompletedProcess:
    """The built Rust core of `edition` with `words`, on the scratch PC, run from the installation's app\\bin as an
    installed core runs: it knows its edition and its files by where it is (the advanced package beside it in app\\src).
    In the proofs' installation the installer's own commands go to the stub core there (the real `setup` writes HKCU),
    so the real one takes its place for this run alone, and the stub is put back after."""
    home = home or scratch.home
    program = home / "app" / "bin" / "codex-auto-resume.exe"
    stub = program.with_name("codex-auto-resume.exe.updown-stub")
    program.replace(stub)
    shutil.copyfile(CORE[edition], program)
    environment = machine_env(scratch, CODEX_AUTO_RESUME_PLUGIN_HOME=str(home))
    try:
        return subprocess.run([str(program), *words], input=stdin, capture_output=True, text=True, encoding="utf-8",
                              errors="replace", env=environment, cwd=str(scratch.folder), creationflags=NO_WINDOW,
                              timeout=timeout)
    finally:
        put_back(stub, program)


def put_back(stub: Path, program: Path, seconds: float = 15.0) -> None:
    """`stub.replace(program)`, waiting while Windows still holds the core that just ran (Integration 15: after the
    host's `stop`, three runs of eight met WinError 5 here, the same module passing alone the next time and no other
    process of that image seen). A hold longer than `seconds` is raised as before."""
    deadline = time.monotonic() + seconds
    while True:
        try:
            stub.replace(program)
            return
        except PermissionError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.25)


def powershell(scratch, command: str, environment: dict) -> subprocess.CompletedProcess:
    """Windows PowerShell 5.1 as test_rust_install's Scratch runs it, with `environment` whole (no test forward)."""
    return subprocess.run([str(proofs.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                           "Bypass", "-Command", command], cwd=str(scratch.folder), env=environment, capture_output=True,
                          encoding="utf-8", errors="replace", timeout=600, creationflags=NO_WINDOW,
                          stdin=subprocess.DEVNULL)


def ok(done: subprocess.CompletedProcess, what: str) -> str:
    if done.returncode != 0:
        raise AssertionError("%s ended %s:\n--- stdout\n%s\n--- stderr\n%s" % (what, done.returncode,
                                                                               done.stdout[-4000:], done.stderr[-4000:]))
    return done.stdout


BRIDGE = "import sys\nfrom codex_auto_resume import controlcli\nsys.exit(controlcli.main(sys.argv[1:]))"
CLI = "import sys\nfrom codex_auto_resume import cli\nsys.exit(cli.main(sys.argv[1:]))"

FILL = r'''
import json, sqlite3, sys
from pathlib import Path
from codex_auto_resume import config, machine
from codex_auto_resume.store import Store
home, settings, thread, other = Path(sys.argv[1]), json.loads(sys.argv[2]), sys.argv[3], sys.argv[4]
paths = config.Paths(home)
paths.ensure()
config.update_settings(paths, settings)
turn = lambda index: "0a1b2c3d-0002-7000-8000-%012d" % index
key = lambda index: ("%02x" % (index + 1)) * 32
states = sorted(machine.STATES)
with Store(paths.state_dir) as store:
    store.set_enabled(True, 100.0)
    for index, state in enumerate(states):
        store.register({"thread_id": thread, "turn_id": turn(index), "completed_at": 110.0 + index,
                        "started_at": 105.0, "ordinal": index, "interruption_id": key(index),
                        "reset_at": 4102444800.0 if state in machine.WAITING else None, "limit_type": "x",
                        "uncertain": index % 2 == 1, "category": "usage_limit"}, 100.0 + index)
    store.set_thread_enabled(other, False)
# Each record moved to its state the way tests/released.py's v0.6.10 state and tests/test_downgrade.py set them.
db = sqlite3.connect(paths.state_dir / "state.sqlite")
for index, state in enumerate(states):
    db.execute("UPDATE interruptions SET state=?, submitted_at=?, recovery_turn_id=?, withdraw_reason=?, "
               "withdrawn_at=?, cancel_requested=? WHERE interruption_id=?",
               (state, None if state in machine.WAITING else 101.0,
                None if state in machine.WAITING else turn(100 + index),
                "cancel" if state == "withdrawn_unconfirmed" else None,
                101.0 if state == "withdrawn_unconfirmed" else None,
                1 if state == "cancelled" else 0, key(index)))
db.commit()
db.close()
with Store(paths.state_dir) as store:
    print(json.dumps({"schema": store.schema_version(), "records": len(store.all_records()),
                      "waiting": sorted(str(state) for state in machine.WAITING)}))
'''


def serve_lines(requests) -> str:
    return "".join(json.dumps({"id": index, "command": command, "argument": argument}) + "\n"
                   for index, (command, argument) in enumerate(requests))


def replies(stdout: str, requests) -> dict:
    found = {}
    for line in stdout.splitlines():
        if line.strip():
            answer = json.loads(line)
            found[requests[answer["id"]][0]] = answer["reply"]
    return found


def reads(edition: str) -> tuple:
    return READS + (ADVANCED_READS if edition == "advanced" else ())


def reading(scratch, edition: str, side: str, home: Path) -> dict:
    """What `side` ('python', v0.6.26's own; 'rust', the built core) reads of `home`: the bridge's answers to the
    Dashboard's reads, and the command line's `pending --all --json`."""
    requests = reads(edition)
    if side == "python":
        served = reference(scratch, edition, BRIDGE, "--home", home, "serve", stdin=serve_lines(requests), home=home)
        listed = reference(scratch, edition, CLI, "--home", home, "--quiet", "pending", "--all", "--json", home=home)
    else:
        served = rust(scratch, edition, "bridge", "--home", str(home), "serve", stdin=serve_lines(requests), home=home)
        listed = rust(scratch, edition, "--home", str(home), "--quiet", "pending", "--all", "--json", home=home)
    answer = replies(ok(served, side + " bridge"), requests)
    answer["cli pending --all --json"] = json.loads(ok(listed, side + " pending"))
    return answer


# ------------------------------------------------------------------------------------------------ the home's files
def files(home: Path) -> dict:
    """Every file of config\\, logs\\ and accounts\\, by its path under the home: its bytes."""
    found = {}
    for folder in ("config", "logs", "accounts"):
        base = home / folder
        for path in sorted(base.rglob("*")) if base.is_dir() else []:
            if path.is_file():
                found[path.relative_to(home).as_posix()] = path.read_bytes()
    return found


def unopened(found: dict) -> dict:
    """`files` but the state the readers open and the log they write: what nothing of the product rewrites."""
    return {name: data for name, data in found.items() if not OPENED.match(name) and name != LOG}


def made(before: dict, after: dict) -> list:
    """The files `after` has that `before` had not, but the state and the log: their names, a time stamp in one as
    <stamp>."""
    return sorted(re.sub(r"\d{8}T\d{6}Z", "<stamp>", name) for name in after
                  if name not in before and not OPENED.match(name) and name != LOG)


def copy_home(home: Path, to: Path) -> Path:
    shutil.copytree(home, to, ignore=shutil.ignore_patterns("*.old-*"))
    return to


# ------------------------------------------------------------------------------------------------ the watchers
_HOSTS: list = []


def built_host() -> Path:
    """CodexAutoResume.exe compiled from src/gui/host.sources as make_gui.ps1 compiles it (test_host_shell.build_host),
    once per run."""
    if not _HOSTS:
        import test_host_shell
        folder = Path(tempfile.mkdtemp(prefix="car-updown-host-"))
        atexit.register(shutil.rmtree, folder, True)
        _HOSTS.append(test_host_shell.build_host(folder))
    return _HOSTS[0]


def log_of(home: Path, name: str = "auto-resume.log") -> str:
    path = home / "logs" / name
    return path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""


def wait_started(process: subprocess.Popen, home: Path, after: int, what: str, seconds: float = 120) -> None:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if STARTED in log_of(home)[after:]:
            return
        if process.poll() is not None:
            break
        time.sleep(0.25)
    raise AssertionError("%s never said %r (exit %s):\n%s\n--- launcher.log\n%s\n--- errors.log\n%s" % (
        what, STARTED, process.poll(), log_of(home)[after:][-3000:], log_of(home, "launcher.log")[-2000:],
        log_of(home, "errors.log")[-2000:]))


def ended(process: subprocess.Popen, seconds: float = 90) -> int:
    try:
        return process.wait(timeout=seconds)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
        raise AssertionError("the watcher did not end within %d s of its stop" % seconds)


# ------------------------------------------------------------------------------------------------ the proofs
SKIP = proofs.SKIP or (None if CSC.is_file() else "needs the in-box C# compiler for the host")


@unittest.skipIf(SKIP, SKIP or "")
class UpAndDown(unittest.TestCase):
    said = proofs.InstallerProofs.said

    def setUp(self):
        self.work = tempfile.TemporaryDirectory(prefix="car-rust-updown-")
        self.scratch = proofs.Scratch(Path(self.work.name))
        self.addCleanup(self.work.cleanup)
        self.addCleanup(self.scratch.stop)
        self.started: list = []
        self.addCleanup(self.end_started)

    def end_started(self) -> None:
        """Every watcher this test started and left running (its own, never another's)."""
        for process in self.started:
            if process.poll() is None:
                process.kill()
                process.wait()

    def install(self, stage: Path, *switches: str) -> subprocess.CompletedProcess:
        return self.scratch.install(stage, "-Silent", *switches, CAR_NO_REAL_ENGINE="1",
                                    CODEX_AUTO_RESUME_CODEX_EXE=NO_CODEX)

    # ---------------------------------------------------------------- v0.6.26, filled
    def v0626(self, edition: str, schema: int = 5) -> Path:
        """v0.6.26 installed by its own installer, filled through its own code, at `schema`."""
        stage = proofs.python_stage(self.scratch.folder, edition, self.scratch.lock)
        done = self.install(stage)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Installed and running.", done.stdout)
        home = self.scratch.home
        filled = json.loads(ok(reference(self.scratch, edition, FILL, home, json.dumps(SETTINGS), THREAD, OTHER),
                               "v0.6.26's fill"))
        self.assertEqual(filled["schema"], 5)
        self.assertGreaterEqual(filled["records"], 20)
        self.waiting = filled["waiting"]
        (home / LOG).write_text(log_of(home) + LOG_LINE, encoding="utf-8")
        if edition == "advanced":
            self.arm(edition)
            (home / "accounts").mkdir(exist_ok=True)
            (home / "accounts" / "example.sealed").write_bytes(b"sealed (updown)")
            (home / proofs.ADOPTED).write_bytes(proofs.adopted_document())
        if schema != 5:
            said = ok(reference(self.scratch, edition, CLI, "--home", home, "--quiet", "downgrade-state", "--to", schema),
                      "v0.6.26's downgrade-state --to %d" % schema)
            self.assertIn("state rewritten as schema %d" % schema, said)
        return stage

    def arm(self, edition: str) -> None:
        """compat_report turned on and kept on, crash_restart watched: the Dashboard's own two requests each, through
        v0.6.26's bridge."""
        def ask(*requests):
            done = reference(self.scratch, edition, BRIDGE, "--home", self.scratch.home, "serve",
                             stdin=serve_lines(requests))
            return [answer["reply"] for answer in map(json.loads, ok(done, "v0.6.26's bridge").splitlines())]

        for capability, state, keep in (("compat_report", "armed", True), ("crash_restart", "shadow", False)):
            listing = ask(("advanced-list", {}))[0]["result"]
            shown = {each["id"]: each for each in listing["capabilities"]}[capability]
            answer = ask(("advanced-arm", {"capability": capability, "state": state, "revision": shown["revision"],
                                           "generation": listing["generation"], "engine_version": None,
                                           "warnings": shown["warnings"], "keep_on": keep}))[0]
            self.assertTrue(answer["result"]["done"], answer)
        listing = ask(("advanced-list", {}))[0]["result"]
        standing = {each["id"]: (each["stored"], each["keep_on"]) for each in listing["capabilities"]}
        self.assertEqual(standing["compat_report"], ("armed", True))
        self.assertEqual(standing["crash_restart"], ("shadow", False))

    def before(self, edition: str) -> dict:
        """v0.6.26's own reading, of a copy of the home taken now (it would bring a schema-4 or 3 state up to 5)."""
        copy = copy_home(self.scratch.home, self.scratch.folder / "read-before")
        there = files(copy)
        found = reading(self.scratch, edition, "python", copy)
        self.assert_filled(edition, found)
        # What the reading itself leaves beside the state: v0.6.26 bringing a schema-4 or 3 state up to 5 keeps a copy
        # of it as it was (state.v<N>-backup-<stamp>.sqlite); the Rust side's first reading must leave the same.
        self.made = made(there, files(copy))
        return found

    def assert_filled(self, edition: str, found: dict) -> None:
        """The reading holds what the fill put there - so that two equal readings are equal in something."""
        settings = found["settings"]["settings"]
        for name, value in SETTINGS.items():
            self.assertEqual(settings[name], value, name)
        rows = found["pending-all"]["pending"]
        self.assertGreaterEqual(len(rows), 20)
        self.assertTrue(any(row["state"] in self.waiting for row in rows), "a waiting recovery")
        self.assertTrue(any(row["terminal"] for row in rows), "a final one")
        self.assertTrue(found["history"]["history"])
        self.assertEqual(len(found["cli pending --all --json"]), len(rows))
        if edition == "advanced":
            listing = {each["id"]: each for each in found["advanced-list"]["result"]["capabilities"]}
            self.assertEqual((listing["compat_report"]["stored"], listing["compat_report"]["keep_on"]), ("armed", True))
            self.assertEqual(listing["crash_restart"]["stored"], "shadow")

    def assert_reads(self, edition: str, side: str, expected: dict, when: str) -> None:
        found = reading(self.scratch, edition, side, self.scratch.home)
        for name in expected:
            if name == "advanced-list" and side == "rust":
                self.assert_listing(found[name], expected[name], when)
                continue
            self.assertEqual(found[name], expected[name], "%s: %s reads %s otherwise" % (when, side, name))

    def assert_listing(self, found: dict, expected: dict, when: str) -> None:
        """The Rust core's advanced-list against v0.6.26's: the same rows, but python_choice and goal_continuation's
        goal-try fields (GOAL_TRY_FIELDS: intended entry pyword-updown-goal-try, the difference GF3-listing-m2b holds
        in diffs_advsurface_goaltried; every other field of that row stays v0.6.26's). v0.6.26 offered it on an
        installation (its bundled Python beside app); the Rust build ships no Python - runtime\\python.exe is
        car-legacy's stand-in - so it keeps the definition and is never offered (P7 Q1 (a); intended entry
        pyword-no-python-choice, DECISIONS.md "The product's words say what is true of the Rust build")."""
        def ids(reply):
            return [each["id"] for each in reply["result"]["capabilities"]]

        def without(reply):
            rows = [dict(each) for each in reply["result"]["capabilities"] if each["id"] != "python_choice"]
            for row in rows:
                if row["id"] == "goal_continuation":
                    for field in GOAL_TRY_FIELDS:
                        row.pop(field, None)
                if row["id"] in BETA_REVISIONS:
                    row.pop("revision")
                if row["id"] == "account_auto_switch":
                    row["options"] = [each for each in row["options"] if each["key"] != FULL_EMAIL["key"]]
            return dict(reply, result=dict(reply["result"], capabilities=rows))

        intended.held(self, "advanced-list: the capabilities listed", ids(expected), ids(found), when)
        intended.held(self, "advanced-list %s: goal_continuation" % when, goal_try(expected), goal_try(found), when)
        # The statement revisions the beta raised (car-adv-policy registry.rs BETA_REVISIONS, seat rcnow, the maintainer's word of
        # 2026-12-04): the product's registry lists them, v0.6.26 its own. The tag's is what v0.6.26 lists.
        rows = {kind: {each["id"]: each for each in reply["result"]["capabilities"]}
                for kind, reply in (("found", found), ("expected", expected))}
        for capability, revision in BETA_REVISIONS.items():
            self.assertEqual(rows["found"][capability]["revision"], revision, "%s: %s's revision" % (when, capability))
            self.assertLess(rows["expected"][capability]["revision"], revision, "%s: v0.6.26's %s" % (when, capability))
        email = {kind: [each for each in row["account_auto_switch"]["options"] if each["key"] == FULL_EMAIL["key"]]
                 for kind, row in rows.items()}
        self.assertEqual(email, {"found": [FULL_EMAIL], "expected": []}, "%s: Show full email addresses" % when)
        self.assertEqual(without(found), without(expected), "%s: rust reads advanced-list otherwise" % when)

    # ---------------------------------------------------------------- the watchers, on a copy
    def rust_watcher_starts(self, edition: str) -> None:
        """The real Rust host, with the edition's car_core.dll, on a copy of the home: it starts, and the core's own
        `stop` ends it with 0."""
        copy = copy_home(self.scratch.home, self.scratch.folder / "watch-rust")
        # The launcher finds its installation by runtime.json (v0.6.26's install_launcher wrote it): the copy's names
        # the copy, as an installation at that path would, or the host would run on the home it was copied from.
        runtime = json.loads((copy / "runtime.json").read_text(encoding="utf-8"))
        self.assertEqual(Path(runtime["home"]).resolve(), self.scratch.home.resolve())
        runtime.update(home=str(copy), plugin_root=str(copy / "app"))
        (copy / "runtime.json").write_text(json.dumps(runtime, indent=2), encoding="utf-8")
        program = copy / "app" / "bin" / "CodexAutoResume.exe"
        shutil.copyfile(built_host(), program)
        self.assertEqual((copy / "app" / "bin" / "car_core.dll").read_bytes(), DLL[edition].read_bytes())
        environment = {name: value for name, value in machine_env(self.scratch).items()
                       if not name.upper().startswith(("CODEX_AUTO_RESUME", "CAR_CORE"))}
        environment.update(CODEX_AUTO_RESUME_CODEX_EXE=NO_CODEX, CAR_NO_REAL_ENGINE="1")
        mark = len(log_of(copy))
        process = subprocess.Popen([str(program), "--home", str(copy), "run"], cwd=str(self.scratch.folder),
                                   env=environment, creationflags=NO_WINDOW, stdin=subprocess.DEVNULL,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.started.append(process)
        wait_started(process, copy, mark, "the Rust host")
        ok(rust(self.scratch, edition, "--home", str(copy), "stop", home=copy), "the Rust core's stop")
        self.assertEqual(ended(process), 0, log_of(copy, "launcher.log")[-2000:])
        self.assertIn("stop requested; watcher exiting", log_of(copy)[mark:])

    def python_watcher_starts(self, edition: str) -> None:
        """v0.6.26's own watcher on a copy of the home: it starts, and its own `stop` ends it with 0."""
        copy = copy_home(self.scratch.home, self.scratch.folder / "watch-python")
        source = tree(edition)
        environment = released.refguard.environment(machine_env(self.scratch, PYTHONPATH=str(source),
                                                                CODEX_AUTO_RESUME_PLUGIN_HOME=str(copy)))
        mark = len(log_of(copy))
        process = subprocess.Popen([sys.executable, "-X", "utf8", "-c", released.refguard.boot([source]), CLI,
                                    "--home", str(copy), "--quiet", "run"], cwd=str(self.scratch.folder),
                                   env=environment, creationflags=NO_WINDOW, stdin=subprocess.DEVNULL,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.started.append(process)
        wait_started(process, copy, mark, "v0.6.26's watcher")
        ok(reference(self.scratch, edition, CLI, "--home", copy, "stop", home=copy), "v0.6.26's stop")
        self.assertEqual(ended(process), 0)
        self.assertIn("stop requested; watcher exiting", log_of(copy)[mark:])

    # ---------------------------------------------------------------- the way back's decision
    def bootstrap_converts(self, version: str) -> str:
        """What the bootstrap's own table says a pick of `version` does to the state: 'kept' or 'convert <schema>'."""
        text = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        tables = "\n".join(line for line in text.splitlines()
                           if re.match(r"^\$(StateSchemaSince|StateReadableFrom|StateMarkSince) = ", line))
        script = ("$ErrorActionPreference = 'Stop'\nSet-StrictMode -Version 2.0\n" + tables + "\n"
                  + "\n".join(proofs.function_text(text, name) for name in
                              ("Get-VersionParts", "Compare-ProductVersion", "Get-SinceValue")) + "\n"
                  + "$number = '%s'\n" % version
                  + "$schema = Get-SinceValue -Version $number -Table $StateSchemaSince\n"
                  + "$kept = ($schema -eq $StateSchemaSince[0][1] -or ($schema -ge $StateReadableFrom -and "
                    "(Compare-ProductVersion -Left $number -Right $StateMarkSince) -ge 0))\n"
                  + "if ($kept) { 'kept' } else { 'convert ' + $schema }\n")
        done = self.scratch.powershell(script)
        self.assertEqual(done.returncode, 0, self.said(done))
        return done.stdout.strip().splitlines()[-1]

    def go_back(self, python: Path) -> None:
        """Back to v0.6.26 as the bootstrap does it: the state kept as it is (its schema is v0.6.26's), the Rust
        watcher stopped by Stop-WatcherBeforeOlder, then v0.6.26's own installer."""
        self.assertEqual(self.bootstrap_converts("0.6.26"), "kept")
        bootstrap = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        step = self.scratch.powershell(
            "$ErrorActionPreference = 'Stop'\nSet-StrictMode -Version 2.0\n"
            + proofs.function_text(bootstrap, "Stop-WatcherBeforeOlder") + "\n"
            + "Stop-WatcherBeforeOlder -Home_ '%s' -Unpacked '%s'\n" % (self.scratch.home, python))
        self.assertEqual(step.stdout.strip().splitlines()[-1:], ["stopped"], self.said(step))
        done = self.install(python)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Updated. Your settings and pending recoveries were kept.", done.stdout)
        self.assertEqual(self.scratch.running_as(), "python", self.said(done))

    # ---------------------------------------------------------------- the round trip
    def round_trip(self, edition: str, schema: int = 5) -> None:
        python = self.v0626(edition, schema)
        kept = files(self.scratch.home)
        expected = self.before(edition)
        self.assertEqual(files(self.scratch.home), kept, "the reference read a copy")

        # The update, as a person's update runs it.
        stage = proofs.rust_stage(self.scratch.folder, edition, self.scratch.lock)
        done = self.install(stage)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Updated. Your settings and pending recoveries were kept.", done.stdout)
        self.assertEqual(self.scratch.running_as(), "rust", self.said(done))
        self.assertTrue((self.scratch.home / "app" / "bin" / "codex-auto-resume.exe").is_file())
        self.assertFalse((self.scratch.home / "app" / "src" / "codex_auto_resume" / "__init__.py").exists())
        self.assertEqual(files(self.scratch.home), kept, "the update keeps every byte of the person's files")
        self.assert_reads(edition, "rust", expected, "after the update")
        now = files(self.scratch.home)
        self.assertEqual(made(kept, now), self.made, "the first reading leaves beside the state what v0.6.26's does")
        kept.update({name: data for name, data in now.items() if name not in kept and not OPENED.match(name)})

        # Repair: this version over itself.
        done = self.install(stage)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Repaired. Your settings and pending recoveries were kept.", done.stdout)
        self.assertEqual(self.scratch.running_as(), "rust", self.said(done))
        self.assert_kept(kept, "the repair")
        self.assert_reads(edition, "rust", expected, "after the repair")
        self.rust_watcher_starts(edition)

        # Back down to v0.6.26.
        self.go_back(python)
        self.assertTrue((self.scratch.home / "app" / "src" / "codex_auto_resume" / "__init__.py").is_file())
        self.assertFalse((self.scratch.home / "app" / "bin").exists())
        self.assert_kept(kept, "the way back")
        self.assert_reads(edition, "python", expected, "after the way back")
        self.python_watcher_starts(edition)

    def assert_kept(self, kept: dict, when: str) -> None:
        now = files(self.scratch.home)
        self.assertEqual(unopened(now), unopened(kept), "%s keeps every file nothing of the product rewrites" % when)
        self.assertTrue(now.get(LOG, b"").startswith(kept[LOG]), "%s keeps the log's lines" % when)
        self.assertEqual(sorted(name for name in now if OPENED.match(name) and not name.endswith(("-wal", "-shm"))),
                         sorted(name for name in kept if OPENED.match(name) and not name.endswith(("-wal", "-shm"))),
                         "%s keeps the state" % when)

    def test_the_standard_edition_goes_up_repairs_and_comes_back_keeping_everything(self):
        self.round_trip("standard")

    def test_the_advanced_edition_goes_up_repairs_and_comes_back_keeping_everything(self):
        self.round_trip("advanced")

    def test_a_schema_4_state_goes_up_and_comes_back_read_the_same(self):
        self.round_trip("standard", 4)

    def test_a_schema_3_state_goes_up_and_comes_back_read_the_same(self):
        self.round_trip("standard", 3)

    # ---------------------------------------------------------------- further down, through the Rust core
    def test_further_down_the_rust_core_converts_the_state_as_v0626_does(self):
        """Convert-StateForOlder over the Rust installation (the real core in app\\bin), for a version on schema 4 and
        one on schema 3: the older version's own store reads the state as it reads v0.6.26's own conversion of it."""
        self.v0626("standard")
        before = copy_home(self.scratch.home, self.scratch.folder / "before-update")
        stage = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        done = self.install(stage)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertIn("Updated. Your settings and pending recoveries were kept.", done.stdout)
        # A person's installation has the real core where the proofs' stub stands; the double's watcher goes first,
        # as the conversion asks the real one to stop.
        self.scratch.stop()
        shutil.copyfile(CORE["standard"], self.scratch.home / "app" / "bin" / "codex-auto-resume.exe")
        bootstrap = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
        functions = "\n".join(proofs.function_text(bootstrap, name)
                              for name in ("Invoke-InstalledSetup", "Convert-StateForOlder"))
        for to, older in sorted(OLDER.items(), reverse=True):
            with self.subTest(schema=to, read_by=older):
                version = older[1:]
                self.assertEqual(self.bootstrap_converts(version), "convert %d" % to)
                ours = copy_home(self.scratch.home, self.scratch.folder / ("rust-to-%d" % to))
                theirs = copy_home(before, self.scratch.folder / ("python-to-%d" % to))
                step = powershell(self.scratch, "$ErrorActionPreference = 'Stop'\nSet-StrictMode -Version 2.0\n"
                                  + functions + "\n" + "Convert-StateForOlder -Home_ '%s' -To %d\n" % (ours, to),
                                  machine_env(self.scratch, CODEX_AUTO_RESUME_PLUGIN_HOME=str(ours)))
                converted = step.stdout.strip().splitlines()[-1:]
                said = ok(reference(self.scratch, "standard", CLI, "--home", theirs, "--quiet", "downgrade-state",
                                    "--to", to, "--stop-watcher", home=theirs), "v0.6.26's downgrade-state")
                line = [each for each in said.splitlines() if each.startswith("downgrade: ")]
                self.assertEqual(len(line), 1, said)
                self.assertEqual(converted, [line[0][len("downgrade: "):]], self.said(step))
                self.assertTrue(converted[0].startswith("converted "), converted)
                read_ours = released.run(older, released._READ_STATE, ours / "config", 4102444800.0, "")
                read_theirs = released.run(older, released._READ_STATE, theirs / "config", 4102444800.0, "")
                self.assertEqual(read_ours.get("version"), to, read_ours)
                self.assertEqual(read_ours, read_theirs)
                self.assertGreaterEqual(len(read_ours["records"]), 20)


if __name__ == "__main__":
    unittest.main()
