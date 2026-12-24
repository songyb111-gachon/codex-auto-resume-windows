"""The advanced edition's own roles of `codex-auto-resume.exe` (car-adv-bin, seat S7.3d) held to the tag's entry points.

`codex-auto-resume.exe hook --home <home>` stands in for `python -m codex_auto_resume_advanced.hook` (the Stop hook's
launcher starts it), `codex-auto-resume.exe courier ...` for `python -m codex_auto_resume_advanced.courier`. Each case runs
the built advanced core (src/advanced/rust/target/release/codex-auto-resume.exe; `CODEX_AR_ADV_CORE_EXE` names another) and the
tag's `hook.handler.main(argv)` / `courier.__main__.main(argv)` in a scratch profile, the same argv and the same standard
input, and compares the exit code and standard output byte for byte (standard error too, where the tag writes none).

No case reaches a live hand: the hook's inputs are ones the handler passes before it asks whether the capability is on (no
`--home`, nothing to read, not JSON, not an object, no Stop, a Stop that follows a block, over a megabyte), and the courier's
are refusals of its arguments and `--check` (every part linked, nothing of the home read, no mutex). The rules behind the
live hands are diffed by diffs_advhook_* and diffs_advcourier_* over their recorded worlds.

* HookRoleDiff - the role's arguments and inputs: exit code 0 and no block in every case.
* CourierRoleDiff - the round's arguments: EXIT_REFUSED for every malformed line, 0 for `--check`.
* RoleTableDiff - the role words go to the edition's roles before the standard ones: `hook`/`courier` are never the command
  line's, and a standard word (`--version`, through the command line) is answered as the standard core answers it.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from rustdiff import advref, reference

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
ROOT = Path(__file__).resolve().parents[2]

REFERENCE = r'''
import json, os, sys
which, argv = sys.argv[1], json.loads(sys.argv[2])
if which == "hook":
    from codex_auto_resume_advanced.hook import handler
    code = handler.main(argv)
else:
    from codex_auto_resume_advanced.courier import __main__ as courier
    code = courier.main(argv)
try:
    sys.stdout.flush()
    sys.stderr.flush()
except Exception:
    pass
os._exit(code)
'''


def core() -> Path:
    named = os.environ.get("CODEX_AR_ADV_CORE_EXE")
    return Path(named) if named else advref.target_dir() / "release" / "codex-auto-resume.exe"


def rust(argv: list, profile: Path, stdin: bytes) -> subprocess.CompletedProcess:
    return subprocess.run([str(core()), *argv], input=stdin, capture_output=True,
                          env=reference.scratch_environment(profile, CAR_NO_POWER_ACTION="1", CAR_NO_REAL_ENGINE="1"),
                          cwd=str(profile), creationflags=NO_WINDOW, timeout=120)


def tag(which: str, argv: list, profile: Path, stdin: bytes) -> subprocess.CompletedProcess:
    return advref.run(REFERENCE, which, json.dumps(argv), profile=profile, stdin=stdin, timeout=120)


class RoleCase(unittest.TestCase):
    which = ""

    @classmethod
    def setUpClass(cls):
        if not core().is_file():
            raise unittest.SkipTest("the advanced core is not built: run.py --build (car-adv-bin)")

    def same(self, argv: list, stdin: bytes = b"", *, stderr: bool = True):
        with tempfile.TemporaryDirectory(prefix="car-adv-roles-") as own:
            profile = Path(own)
            home = profile / "home"
            home.mkdir()
            argv = [str(home) if word == "<home>" else word for word in argv]
            expected = tag(self.which, argv, profile, stdin)
            found = rust([self.which, *argv], profile, stdin)
            label = "%s %r (%d bytes in)" % (self.which, argv, len(stdin))
            self.assertEqual(found.returncode, expected.returncode, "%s: exit code; stderr %r" % (label, found.stderr[-400:]))
            self.assertEqual(found.stdout, expected.stdout, "%s: standard output" % label)
            if stderr and not expected.stderr:
                self.assertEqual(found.stderr, b"", "%s: standard error" % label)
            return expected


class HookRoleDiff(RoleCase):
    which = "hook"

    def test_arguments(self):
        for argv in ([], ["--home", "<home>"], ["--home", ""], ["--home=<home>"], ["--home", "<home>", "--more", "x"],
                     ["extra", "--home", "<home>"]):
            with self.subTest(argv=argv):
                self.same(argv, b'{"hook_event_name": "Notification"}')

    def test_a_home_flag_with_no_value(self):
        # argparse's own error goes to standard error before the handler passes (exit 0, no block): the code and the
        # (empty) standard output are compared; the reference's usage line on standard error is its library's.
        self.same(["--home"], b"", stderr=False)

    def test_inputs_that_pass_before_any_hand(self):
        stop = {"hook_event_name": "Stop", "session_id": "0a1b2c3d-0001-7000-8000-000000000001",
                "turn_id": "0a1b2c3d-0002-7000-8000-000000000001", "stop_hook_active": True}
        inputs = [b"", b"   ", b"not json", b"[]", b"null", b"42", b'"Stop"', b"{", b"\xff\xfe{}",
                  json.dumps({"hook_event_name": "Notification"}).encode(),
                  json.dumps({"session_id": "x"}).encode(),
                  json.dumps(stop).encode(),
                  json.dumps(dict(stop, hook_event_name="stop")).encode(),
                  json.dumps(dict(stop, stop_hook_active=1)).encode(),
                  b'{"hook_event_name": "Stop", "stop_hook_active": true, "pad": "' + b"x" * (1024 * 1024) + b'"}',
                  b"[" * 5000 + b"]" * 5000]
        for data in inputs:
            with self.subTest(data=data[:60]):
                self.same(["--home", "<home>"], data)


class CourierRoleDiff(RoleCase):
    which = "courier"

    def test_refused_arguments(self):
        for argv in ([], ["--home"], ["<home>"], ["--feed"], ["--home", "<home>", "--home", "<home>"],
                     ["--home", "<home>", "--feed", "--pair"], ["--home", "<home>", "--test"],
                     ["--home", "<home>", "--test", "fax"], ["--home", "<home>", "--bogus"],
                     ["--home", "<home>", "--check", "--serve"], ["--home=<home>", "--check"],
                     ["--HOME", "<home>", "--check"]):
            with self.subTest(argv=argv):
                self.same(argv)

    def test_check_reads_nothing(self):
        for argv in (["--home", "<home>", "--check"], ["--check", "--home", "<home>"]):
            with self.subTest(argv=argv):
                self.same(argv)


class RoleTableDiff(unittest.TestCase):
    """The table itself: the two words are the edition's, and the standard ones still reach the standard core."""

    @classmethod
    def setUpClass(cls):
        if not core().is_file():
            raise unittest.SkipTest("the advanced core is not built: run.py --build (car-adv-bin)")

    def test_the_role_words_are_not_the_command_lines(self):
        with tempfile.TemporaryDirectory(prefix="car-adv-roles-") as own:
            profile = Path(own)
            # The command line would refuse an unknown command with argparse's 2 and a usage line; a role answers its own.
            hook = rust(["hook"], profile, b"")
            self.assertEqual((hook.returncode, hook.stdout, hook.stderr), (0, b"", b""))
            courier = rust(["courier"], profile, b"")
            self.assertEqual((courier.returncode, courier.stdout, courier.stderr), (4, b"", b""))

    def test_a_standard_word_is_the_standard_cores(self):
        standard = ROOT / "src" / "rust" / "target" / "release" / "codex-auto-resume.exe"
        if not standard.is_file():
            self.skipTest("the standard core is not built")
        with tempfile.TemporaryDirectory(prefix="car-adv-roles-") as own:
            profile = Path(own)
            for argv in (["--version"], ["--help"], ["no-such-command"]):
                with self.subTest(argv=argv):
                    found = rust(argv, profile, b"")
                    expected = subprocess.run([str(standard), *argv], capture_output=True,
                                              env=reference.scratch_environment(profile, CAR_NO_POWER_ACTION="1",
                                                                                CAR_NO_REAL_ENGINE="1"),
                                              cwd=str(profile), creationflags=NO_WINDOW, timeout=120)
                    self.assertEqual((found.returncode, found.stdout, found.stderr),
                                     (expected.returncode, expected.stdout, expected.stderr))


if __name__ == "__main__":
    unittest.main()
