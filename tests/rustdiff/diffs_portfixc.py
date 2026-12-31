"""Two differences between the reference and Rust that earlier tests
had kept under an "oddity" label although the two sides answered differently.
Each class fails at 710599294; the expectation is the reference's answer.

* NoProfile      - P4. `plugin_setup.runtime_home()` is `os.environ.get("USERPROFILE") or str(Path.home())`; with USERPROFILE
                   and HOMEPATH both unset `Path.home()` raises RuntimeError("Could not determine home directory."), so
                   every command that needs the home ends with a traceback, code 1, nothing on stdout, and nothing written
                   (car-bin used the working folder). The tag's own plugin_setup.py and car-bin run on the same scratch
                   working folder with USERPROFILE and HOMEPATH removed (and the variants around that: an empty
                   USERPROFILE, HOMEDRIVE alone, HOMEPATH alone, an override holding a `~` that cannot be expanded):
                   exit code, stdout, the traceback's last line, every file created in the working folder, and what the
                   host and the outside were asked for.
* DeepRunRecord  - P7, `config.Paths.owns_home()`. verify-home and claim-home over a home with no marker and a runtime.json
                   nested past what `json.loads` reads (20,000 and 40,000 levels of lists and of objects) end as the
                   reference's do (RecursionError out of the command: code 1, the traceback's last line, nothing
                   written, where Rust said "not-owned" or claimed the home); below the limit (5,000 and 16,000 levels)
                   the file is read as before.
* DeepManifest   - P7, `addremove.display_name()`. setup over a plugin manifest nested past the limit ends with the
                   RecursionError after the registrations that come before the Add or remove programs entry, as the
                   reference's does; below the limit it names the edition as before.
* DeepSweep      - P7, `setaside.sweep()` (the watcher's own and the bridge's): a set-aside folder beside a home whose
                   runtime.json is nested past the limit raises RecursionError out of the sweep, the folder stays.
* DeepReport     - P7, car-config's `Paths.owns_home()` on its own (`paths.report`): the error class.

Scratch folders and homes only; the registry, the autostart, the shortcuts and codex.exe are never reached (the
reference's commands that could are not run past the point where they end; Rust's go through car-harness's world).
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

from rustdiff import bridgeworld as bw
from rustdiff import cliworld as cw
from rustdiff import core, gen_cli, intended, reference
from rustdiff.diffs import RECORD, spellings
from rustdiff.diffs_cli import INSTALLED, CliBase, make
from rustdiff.diffs_leaves_config import ENV, ConfigBase
from rustdiff.diffs_watcher_pieces import MARKER, STAMP, SWEEP, Pieces, listing

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
T1 = "0a1b2c3d-0001-7000-8000-00000000000a"

# What a run of the tag's plugin_setup.py is: sys.argv[1] is the file, the rest its arguments (the embeddable runtime
# ignores the working folder and PYTHONPATH, so `reference.command` puts the tag's src and scripts on sys.path).
RUN_SETUP = r'''
import runpy, sys
script = sys.argv[1]
sys.argv = ["plugin_setup.py"] + sys.argv[2:]
runpy.run_path(script, run_name="__main__")
'''
PROFILE_VARIABLES = ("USERPROFILE", "HOMEPATH", "HOMEDRIVE", "HOME", "CODEX_AUTO_RESUME_PLUGIN_HOME")
FRAMES = re.compile(r"\(used \d+ kB\) ")
KIND = re.compile(r"JSON (array|object)")


def last_line(error: bytes) -> str:
    """The last line of a traceback, as Python and car-bin write it, with the two things CPython's RecursionError adds on its
    own (the C stack it used and the container it was in) taken out of both."""
    lines = [each for each in error.decode("utf-8", "replace").splitlines() if each.strip()]
    return KIND.sub("JSON document", FRAMES.sub("", lines[-1])) if lines else ""


def own_folder(data: bytes, side) -> bytes:
    """`data` with a side's own folder written as `@`, in both its spellings (diffs.spellings)."""
    for form in spellings(side):
        data = data.replace(form.encode("utf-8"), b"@")
    return data


def tree_listing(folder: Path) -> list:
    return sorted(os.path.relpath(os.path.join(root, name), folder)
                  for root, folders, files in os.walk(folder) for name in folders + files)


class Harness(core.Harness):
    """car-harness serve with a working folder of its own and an environment of its own (core.Harness has neither)."""

    def __init__(self, environment: dict, cwd: Path):
        super().__init__(environment)
        self.cwd = cwd

    def __enter__(self):
        self.process = subprocess.Popen([str(core.binary("car-harness")), "serve"], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=self.environment,
                                        cwd=str(self.cwd), creationflags=NO_WINDOW)
        return self


# -------------------------------------------------------------------------------------------------- P4: no profile
class NoProfileBase(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tree = gen_cli.tree(reference.TAG)
        cls.base = Path(tempfile.mkdtemp(prefix="car-v0627-portfixc-profile-"))
        cls.addClassCleanup(shutil.rmtree, cls.base, True)

    def environment(self, side: Path, extra: dict) -> dict:
        """The scratch environment of both sides, with every variable that names a profile gone, then `extra` laid over."""
        environment = reference.scratch_environment(side / "profile")
        for name in PROFILE_VARIABLES:
            environment.pop(name, None)
        for name, value in (extra(side) if callable(extra) else extra).items():
            if value is None:
                environment.pop(name, None)
            else:
                environment[name] = value
        return environment


class NoProfile(NoProfileBase):
    def run_both(self, argv: list, extra, label: str):
        results, sides = [], []
        for name in ("reference", "rust"):
            side = Path(tempfile.mkdtemp(prefix="%s-" % name, dir=str(self.base)))
            sides.append(str(side))
            (side / "profile").mkdir()
            (side / "cwd").mkdir()
            environment = self.environment(side, extra)
            if name == "reference":
                done = subprocess.run(
                    reference.command(RUN_SETUP, str(self.tree / "scripts" / "plugin_setup.py"), *argv,
                                      paths=[self.tree / "src", self.tree / "scripts"]),
                    env=environment, cwd=str(side / "cwd"), capture_output=True, stdin=subprocess.DEVNULL,
                    creationflags=NO_WINDOW, timeout=300)
                results.append((done.returncode, done.stdout, done.stderr, None, tree_listing(side / "cwd")))
            else:
                with Harness(environment, side / "cwd") as harness:
                    _id, line = harness.call("cli.run", home=str(side / "home"), world=bw.world_for(side), argv=list(argv),
                                             input="", project_root=str(self.tree), entry="dispatch")
                reply = json.loads(line.decode("utf-8"))["reply"]
                self.assertTrue(reply.get("ok"), "car-harness refused cli.run: %r" % (reply,))
                value = reply["value"]
                results.append((value["code"], value["output"].encode("utf-8"), value["error"].encode("utf-8"),
                                value["calls"], tree_listing(side / "cwd")))
        (code, out, err, _none, files), (code2, out2, err2, calls, files2) = results
        # Each side's own folder is one name in what it says, in either spelling (diffs.spellings: an 8.3 TEMP as handed,
        # its long name as resolved).
        out, out2 = own_folder(out, sides[0]), own_folder(out2, sides[1])
        where = "%s: %s" % (label, " ".join(argv))
        self.assertEqual(out2.decode("utf-8", "replace"), out.decode("utf-8", "replace"),
                         "%s: stdout differs (reference stderr %r)" % (where, err[-400:]))
        self.assertEqual(code2, code, "%s: the exit code differs (rust stderr %r)" % (where, err2[-400:]))
        if b"Traceback" in err:
            self.assertTrue(err2.decode("utf-8", "replace").startswith("Traceback (most recent call last):"),
                            "%s: rust did not end with a traceback: %r" % (where, err2[-400:]))
            self.assertEqual(last_line(err2), last_line(err), "%s: the traceback's last line differs" % where)
        else:
            self.assertEqual(err2.decode("utf-8", "replace"), err.decode("utf-8", "replace"),
                             "%s: stderr differs" % where)
        self.assertEqual(files2, files, "%s: the working folder holds different files" % where)
        return code, out, err, calls, files

    def test_the_commands_end_where_the_reference_ends(self):
        refused = 0
        commands = [["setup"], ["verify-home"], ["claim-home"], ["uninstall"], ["uninstall", "--purge"], ["status"],
                    ["pending"], ["enable"], ["disable"], ["cancel", T1], ["watcher-running"], ["remove-entry"],
                    ["desktop-shortcut", "make"], ["desktop-shortcut", "remove"], ["downgrade-state", "--to", "3"],
                    ["stop"], ["doctor"], ["logs"], ["logs", "-n", "5"]]
        for label, extra in (("USERPROFILE and HOMEPATH unset", {}),
                             ("HOMEDRIVE alone", {"HOMEDRIVE": "C:"}),
                             ("HOMEDRIVE and USERNAME", {"HOMEDRIVE": "C:", "USERNAME": "ExampleUser"})):
            for argv in commands:
                with self.subTest(label=label, argv=argv):
                    code, out, err, calls, files = self.run_both(argv, extra, label)
                    self.assertEqual((code, out, files, calls), (1, b"", [], []),
                                     "the reference no longer ends here: %r" % (err[-300:],))
                    self.assertIn(b"RuntimeError: Could not determine home directory.", err)
                    refused += 1
        RECORD.append("setup with no profile: %d command lines (every plugin_setup command) end with the reference's "
                      "RuntimeError traceback, code 1, nothing written" % refused)

    def test_an_override_that_cannot_be_expanded(self):
        # `Path(override).expanduser()` raises the same RuntimeError for `~` and `~name` where no profile can say.
        for override in ("~", "~nobody", "~/x"):
            for argv in (["verify-home"], ["claim-home"], ["setup"], ["status"]):
                with self.subTest(override=override, argv=argv):
                    code, out, err, calls, files = self.run_both(
                        argv, {"CODEX_AUTO_RESUME_PLUGIN_HOME": override}, "override " + override)
                    self.assertEqual((code, out, files), (1, b"", []))
                    self.assertIn(b"Could not determine home directory.", err)

    def test_the_variables_that_still_answer(self):
        # Where Path.home() has an answer nothing changes: an empty USERPROFILE is `.` (the working folder, inside the
        # scratch folder), HOMEDRIVE + HOMEPATH name a folder (made inside the scratch folder), and an override wins.
        # Compared with what they write there (claim-home puts the marker in the home it claims).
        def drive_and_path(side: Path) -> dict:
            drive, rest = os.path.splitdrive(str(side / "hp"))
            return {"HOMEDRIVE": drive, "HOMEPATH": rest}

        def empty_with_homepath(side: Path) -> dict:
            return dict(drive_and_path(side), USERPROFILE="")

        def override(side: Path) -> dict:
            return {"CODEX_AUTO_RESUME_PLUGIN_HOME": str(side / "chosen")}
        cases = [("USERPROFILE empty", {"USERPROFILE": ""}), ("HOMEDRIVE and HOMEPATH", drive_and_path),
                 ("USERPROFILE empty, HOMEPATH set", empty_with_homepath), ("an override", override)]
        for label, extra in cases:
            for argv in (["verify-home"], ["claim-home"]):
                with self.subTest(label=label, argv=argv):
                    self.run_both(argv, extra, label)


# -------------------------------------------------------------------------------------------------- P4b: no profile, the mutex
RUN_CLI = r'''
import sys
from codex_auto_resume import cli
sys.exit(cli.main(sys.argv[1:]))
'''


class NoProfileMutex(NoProfileBase):
    """The same environment as NoProfile - USERPROFILE and HOMEPATH gone - but with an installation named
    (CODEX_AUTO_RESUME_PLUGIN_HOME): every object name win/sync.py makes starts from `Path.home().resolve()`, which raises
    RuntimeError out of the constructor (outside any `except AdapterError`); `runtime.app.App.__init__` reads
    `os.environ.get("LOCALAPPDATA") or Path.home()` the same way. The real `codex-auto-resume.exe` (car-platform's sync.rs,
    the real Host) and the tag's own commands run on the same scratch home and working folder: exit code, stdout, the
    traceback's last line, the files left behind. Nothing here reaches a kernel object or the registry on either side:
    where the home cannot be told both end before the first call."""

    def run_real(self, argv: list, extra, label: str, *, cli: bool):
        results, sides = [], []
        for name in ("reference", "rust"):
            side = Path(tempfile.mkdtemp(prefix="%s-" % name, dir=str(self.base)))
            sides.append(str(side))
            (side / "profile").mkdir()
            (side / "cwd").mkdir()
            environment = self.environment(side, dict(extra, CODEX_AUTO_RESUME_PLUGIN_HOME=str(side / "home")))
            asked = [each.replace("@HOME", str(side / "home")) for each in argv]
            if name == "reference":
                script = RUN_CLI if cli else RUN_SETUP
                arguments = asked if cli else [str(self.tree / "scripts" / "plugin_setup.py"), *asked]
                done = subprocess.run(
                    reference.command(script, *arguments, paths=[self.tree / "src", self.tree / "scripts"]),
                    env=environment, cwd=str(side / "cwd"), capture_output=True, stdin=subprocess.DEVNULL,
                    creationflags=NO_WINDOW, timeout=300)
            else:
                done = subprocess.run([str(core.binary("car-harness").parent / "codex-auto-resume.exe"), *asked],
                                      env=environment, cwd=str(side / "cwd"), capture_output=True,
                                      stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, timeout=300)
            results.append((done.returncode, own_folder(done.stdout, side), done.stderr,
                            tree_listing(side / "cwd"), tree_listing(side / "home") if (side / "home").exists() else None))
        (code, out, err, files, home), (code2, out2, err2, files2, home2) = results
        where = "%s: %s" % (label, " ".join(argv))
        self.assertEqual(out2.decode("utf-8", "replace"), out.decode("utf-8", "replace"),
                         "%s: stdout differs (reference stderr %r, rust %r)" % (where, err[-300:], err2[-300:]))
        self.assertEqual(code2, code, "%s: the exit code differs (reference stderr %r, rust %r)" % (where, err[-300:], err2[-300:]))
        if b"Traceback" in err:
            self.assertEqual(last_line(err2), last_line(err), "%s: the traceback's last line differs" % where)
            self.assertTrue(err2.decode("utf-8", "replace").startswith("Traceback (most recent call last):"), where)
        self.assertEqual((files2, home2), (files, home), "%s: files differ" % where)
        return code, out, err

    COMMANDS = ([["watcher-running"], ["stop"], ["logs"], ["pending"], ["disable"], ["cancel", T1], ["verify-home"]], False)
    CLI_COMMANDS = ([["--home", "@HOME", "stop"], ["--home", "@HOME", "logs"],
                     ["--home", "@HOME", "pending"]], True)

    def test_a_mutex_with_no_profile_raises_as_the_tag_does(self):
        ran, raised = 0, 0
        for label, extra in (("no profile", {}), ("no profile, no LOCALAPPDATA", {"LOCALAPPDATA": None})):
            for commands, cli in (self.COMMANDS, self.CLI_COMMANDS):
                for argv in commands:
                    with self.subTest(label=label, argv=argv):
                        code, out, err = self.run_real(argv, extra, label, cli=cli)
                        ran += 1
                        raised += int(b"Traceback" in err)
        self.assertGreater(raised, 6, "the tag no longer raises where it did")
        RECORD.append("no profile, a named home: %d command lines through the real core (%d end in the tag's RuntimeError "
                      "traceback) equal to the tag's" % (ran, raised))


# -------------------------------------------------------------------------------------------------- P7: deep documents
def deep_lists(levels: int) -> str:
    return "[" * levels + "]" * levels


def deep_objects(levels: int) -> str:
    return '{"a": ' * levels + "1" + "}" * levels


class DeepBase(CliBase):
    """CliBase.run_cli, and the last line of each side's traceback compared as well (CliBase leaves a traceback's text to
    Python: its frames are Python's own)."""

    def run_cli(self, argv, **kwargs):
        seen = {}
        reference_run, rust_run = cw.run_reference, cw.run_rust

        def reference_side(*args, **more):
            done = reference_run(*args, **more)
            seen["reference"] = done[2]
            return done

        def rust_side(*args, **more):
            done = rust_run(*args, **more)
            seen["rust"] = done[2]
            return done
        cw.run_reference, cw.run_rust = reference_side, rust_side
        try:
            out = super().run_cli(argv, **kwargs)
        finally:
            cw.run_reference, cw.run_rust = reference_run, rust_run
        if b"Traceback" in seen["reference"]:
            self.assertTrue(seen["rust"].decode("utf-8", "replace").startswith("Traceback (most recent call last):"),
                            "%s: rust ends without a traceback: %r" % (argv, seen["rust"][-300:]))
            self.assertEqual(last_line(seen["rust"]), last_line(seen["reference"]), "%s: the traceback's last line" % argv)
        self.last = seen
        return out


def record_of(text: str):
    """A tune that makes the home with nothing in it but a runtime.json (no marker: the only proof left is the record)."""
    def tune(workspace: Path):
        home = workspace / "home"
        home.mkdir(parents=True, exist_ok=True)
        (home / "runtime.json").write_text(text(home) if callable(text) else text, encoding="utf-8")
    return tune


def naming(home: Path, nested: str) -> str:
    return '{"home": %s, "deep": %s}' % (json.dumps(str(home)), nested)


class DeepRunRecord(DeepBase):
    def test_runtime_json_past_the_limit(self):
        ran = 0
        for shape, make_text in (("lists", deep_lists), ("objects", deep_objects)):
            for levels in (20_000, 40_000):
                body = make_text(levels)
                for text in (lambda home: body, lambda home: naming(home, body)):
                    for argv in (["verify-home"], ["claim-home"]):
                        with self.subTest(shape=shape, levels=levels, argv=argv):
                            out = self.run_cli(argv, kind="fresh", tune=record_of(text), world={"watcher_running": False},
                                               label="%s %d %s" % (shape, levels, argv[0]))
                            self.assertEqual(out, b"", "the reference no longer ends in the traceback")
                            self.assertIn(b"RecursionError", self.last["reference"])
                            ran += 1
        RECORD.append("owns_home past the nesting limit: %d runs (verify-home and claim-home over a home with only a "
                      "runtime.json of 20,000 and 40,000 levels of lists and of objects) end in RecursionError as the "
                      "tag's do" % ran)

    def test_runtime_json_below_the_limit_is_read(self):
        ran = 0
        for shape, make_text in (("lists", deep_lists), ("objects", deep_objects)):
            for levels in (2_000, 5_000, 14_000):
                body = make_text(levels)
                for label, text in (("naming this home", lambda home: naming(home, body)),
                                    ("naming another", lambda home: '{"home": "Z:\\\\elsewhere", "deep": %s}' % body),
                                    ("with no home", lambda home: '{"deep": %s}' % body),
                                    ("nothing but the nesting", lambda home: body)):
                    for argv in (["verify-home"], ["claim-home"]):
                        # A folder whose runtime.json is not this home's is somebody's: v0.6.26 claimed it.
                        name = "%s %d %s %s" % (shape, levels, label, argv[0])
                        foreign = argv == ["claim-home"] and label != "naming this home"
                        with self.subTest(shape=shape, levels=levels, record=label, argv=argv):
                            self.run_cli(argv, kind="fresh", tune=record_of(text), world={"watcher_running": False},
                                         label=name, meant=name if foreign else "")
                            self.assertNotIn(b"RecursionError", self.last["reference"])
                            ran += 1
        RECORD.append("owns_home below the limit: %d runs (2,000, 5,000 and 14,000 levels of lists and of objects, "
                      "naming this home, another, none) still read as before" % ran)


class DeepManifest(DeepBase):
    """`plugin_setup.cmd_setup` registers the Add or remove programs entry with `addremove.display_name(manifest)`: the
    plugin manifest of the tree both sides run from, replaced by a copy of the tag's with a deep one."""

    def setUp(self):
        super().setUp()
        self.tag = reference.TAG
        self.real = gen_cli.tree(self.tag)
        self.copy = Path(tempfile.mkdtemp(prefix="car-v0627-portfixc-tree-"))
        self.addCleanup(shutil.rmtree, self.copy, True)
        shutil.copytree(self.real, self.copy, dirs_exist_ok=True)
        gen_cli._TREES[self.tag] = self.copy
        self.addCleanup(gen_cli._TREES.__setitem__, self.tag, self.real)
        self.manifest = self.copy / ".codex-plugin" / "plugin.json"
        self.original = json.loads(self.manifest.read_text(encoding="utf-8"))

    def write(self, nested: str) -> None:
        body = json.dumps(self.original, ensure_ascii=False)
        self.manifest.write_text(body[:-1] + ', "deep": %s}' % nested, encoding="utf-8")

    def compare_enable(self, label, files, files2, calls, calls2):
        # An installed home retains its policy. Only enable's own log and
        # its watcher probe between protocol and startup registration disappear.
        def enable(side, trace):
            probe = trace.pop(4) if trace[4] == ["watcher_running"] else None
            return [side.pop("home/logs/auto-resume.log").decode("utf-8"), probe]

        intended.held(self, label, enable(files, calls), enable(files2, calls2))

    def test_manifest_past_the_limit(self):
        installed = make(*INSTALLED)
        ran = 0
        for shape, make_text in (("lists", deep_lists), ("objects", deep_objects)):
            for levels in (20_000, 40_000):
                self.write(make_text(levels))
                for argv in (["setup"], ["setup", "--keep-state", "--no-startup"]):
                    with self.subTest(shape=shape, levels=levels, argv=argv):
                        out = self.run_cli(argv, world={"watcher_running": True}, tune=installed,
                                           compare_enable=self.compare_enable if argv == ["setup"] else None,
                                           label="setup, a manifest of %d %s" % (levels, shape))
                        self.assertIn(b"RecursionError", self.last["reference"])
                        # The registrations before the entry were made, in the reference's order, and none after it.
                        self.assertNotIn(b"setup 6", out)
                        ran += 1
        RECORD.append("display_name past the nesting limit: %d setup runs over a manifest of 20,000 and 40,000 levels end "
                      "in RecursionError after the same calls as the tag's" % ran)

    def test_manifest_below_the_limit_names_the_edition(self):
        installed = make(*INSTALLED)
        for shape, make_text in (("lists", deep_lists), ("objects", deep_objects)):
            for levels in (2_000, 5_000, 14_000):
                self.write(make_text(levels))
                with self.subTest(shape=shape, levels=levels):
                    self.run_cli(["setup"], world={"watcher_running": True}, tune=installed,
                                 compare_enable=self.compare_enable, label="setup, a manifest of %d %s" % (levels, shape))
                    self.assertNotIn(b"RecursionError", self.last["reference"])


class DeepSweep(Pieces):
    """setaside.sweep over a home that holds a set-aside folder and no marker, whose runtime.json decides ownership."""

    def test_sweep_over_a_deep_record(self):
        base = self.profile("portfixc-sweep").resolve()
        cases_py, cases_rs, shapes = [], [], []
        number = 0
        for shape, make_text in (("lists", deep_lists), ("objects", deep_objects)):
            for levels in (2_000, 14_000, 20_000, 40_000):
                for owner in (False, True):
                    sides = []
                    for side in ("py", "rs"):
                        home = base / ("%s-%d" % (side, number))
                        home.mkdir(parents=True)
                        folder = home / ("app.old-" + STAMP)
                        (folder / "inner").mkdir(parents=True)
                        (folder / "inner" / "file.txt").write_text("x", encoding="utf-8")
                        record = make_text(levels)
                        if owner:
                            record = '{"home": %s, "deep": %s}' % (json.dumps(str(home)), record)
                        (home / "runtime.json").write_text(record, encoding="utf-8")
                        sides.append([str(home), False, []])
                    cases_py.append(sides[0])
                    cases_rs.append(["sweep"] + sides[1])
                    shapes.append((shape, levels, owner))
                    number += 1
        expected, actual = self.both(SWEEP, cases_py, cases_rs, "portfixc-sweep")
        self.same(expected, actual, cases_py, "sweep over a deep runtime.json")
        failed = [(shape, levels, owner) for (shape, levels, owner), each in zip(shapes, expected) if "error" in each]
        self.assertTrue(all(levels >= 20_000 for _s, levels, _o in failed) and len(failed) == 8,
                        "the reference raises exactly where the record is past the limit: %r" % (failed,))
        for index in range(number):
            self.assertEqual(listing(base / ("py-%d" % index)), listing(base / ("rs-%d" % index)),
                             "sweep %d: what is left" % index)
        shutil.rmtree(base, ignore_errors=True)
        RECORD.append("setaside.sweep over a runtime.json of 2,000 to 40,000 levels: %d homes equal to the tag's, the 8 "
                      "past the limit raising RecursionError out of the sweep" % number)


class DeepReport(ConfigBase):
    """car-config's `Paths.owns_home()` through `paths.report`: the answer, or the class the reference raises."""

    def test_owns_home_past_the_limit(self):
        def tree(root: Path):
            for name, text in {"deep-lists": deep_lists(20_000), "deep-objects": deep_objects(20_000),
                               "deep-named": '{"home": "x", "deep": %s}' % deep_lists(30_000),
                               "ok-lists": deep_lists(5_000), "ok-objects": deep_objects(5_000)}.items():
                (root / name).mkdir()
                (root / name / "runtime.json").write_text(text, encoding="utf-8")
        names = ("deep-lists", "deep-objects", "deep-named", "ok-lists", "ok-objects")
        template = [["paths.report", "@/" + name, "@/root", ENV, "@/", False, []] for name in names]
        expected = self.pair("owns-deep", template, tree=tree)
        self.assertEqual([each.get("error") for each in expected],
                         ["RecursionError", "RecursionError", "RecursionError", None, None])
        RECORD.append("Paths.owns_home: a runtime.json of 20,000 and 30,000 levels raises RecursionError, one of 5,000 "
                      "is read: equal to the tag's")


MARKER, unittest  # noqa: B018 - names the fixtures above share with the other diffs
