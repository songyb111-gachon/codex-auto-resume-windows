r"""Seat fixa, F13 (AUDIT-v0628): the command line over a home whose `config` is a file ends with an `error:` line, where
v0.6.26 let FileExistsError out of `Paths.ensure()` as a traceback (both end with code 1)."""
from __future__ import annotations

from rustdiff import core, diffs, intended, reference

RECORD: list[str] = []

# The reference's own command line over a home whose `config` is a file: `cli.main` as the installed shortcut runs it.
F13_SCRIPT = r'''
import sys
from codex_auto_resume.cli import main
sys.exit(main(sys.argv[1:]))
'''


class F13Diff(diffs.Base):
    def test_a_config_that_is_a_file_ends_the_command_with_an_error_line(self):
        sides = {}
        for side in ("reference", "rust"):
            profile = self.profile(side)
            home = profile / "home"
            home.mkdir()
            (home / "config").write_bytes(b"not a folder\n")
            if side == "reference":
                done = reference.run(F13_SCRIPT, "--home", str(home), "status", profile=profile)
            else:
                done = core.stub("cli", "--home", home, "status",
                                 environment=reference.scratch_environment(profile), cwd=profile)
            sides[side] = done
        shown = {side: {"exit": done.returncode,
                        "stderr": "traceback" if b"Traceback (most recent call last)" in done.stderr
                        else "error line" if done.stderr.startswith(b"error: ") else "other",
                        "stdout": done.stdout.decode("utf-8", "replace")}
                 for side, done in sides.items()}
        intended.held(self, "status over a home whose config is a file", shown["reference"], shown["rust"])
        self.assertEqual(shown["rust"]["exit"], 1, sides["rust"].stderr[-1000:])
        self.assertEqual(shown["rust"]["stderr"], "error line", sides["rust"].stderr[-1000:])
        RECORD.append("fixa F13: status over a config that is a file - reference %s, rust %s"
                      % (shown["reference"]["stderr"], shown["rust"]["stderr"]))
