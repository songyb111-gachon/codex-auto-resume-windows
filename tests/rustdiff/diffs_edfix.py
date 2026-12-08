"""The edition an uninstall notes (seat edfix): `uninstall --keep-state` through the tag's `commands/install.py` and
through car-bin, on a standard and on an advanced installation.

v0.6.26's `_note_edition_left` writes the edition that RUNS - `edition.name().value`, text mode, so `advanced\\r\\n` on
Windows - to `config\\edition-left.txt`, and the installer reads it: an advanced uninstall that keeps the data, followed by an
advanced reinstall, is the same edition coming back, and its capabilities stay as an update keeps them (K2, amended by
the maintainer on 2026-10-18). car-bin wrote `standard\\r\\n` whatever it ran as, so every capability of an advanced
installation would have started off after such a reinstall.

Each case runs the tag's `cli.main` (cliworld.HOOK) and car-harness's `cli.run` over the same scratch installation and
world, the standard edition from the tag's own tree and the advanced one from a copy of it with the advanced package
beside `src` (the layout an advanced installation has, and the one fact the reference's `edition.name()` looks at). What is
compared is cliworld's: stdout, stderr, the exit code, every file under the workspace (so the note's BYTES), the state
and the calls made through the Host and the Outside, in order.

* NoteDiff - the note written on a standard and an advanced tree (both `--keep-state` forms, an older note replaced, the
  advanced state beside it), and what it is not written for: no `--keep-state`, a state folder with no ownership marker, a
  junction in the note's place; and the warning when the note cannot be put in place (a folder where the file goes).

Run by run.py; never by the lanes' discovery.
"""
from __future__ import annotations

from pathlib import Path
import shutil
import subprocess
import tempfile

from rustdiff import advref, gen_cli, reference
from rustdiff import diffs_cli
from rustdiff.diffs import RECORD

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
NOTE = "config/edition-left.txt"
MARKER = "config/.owned-by-codex-auto-resume"


def advanced_tree(tag: str | None = None) -> Path:
    """A copy of the tag's tree (src, scripts, ...) with its advanced package beside `src/codex_auto_resume`, as the
    advanced edition's archive lays app\\src out."""
    tag = tag or reference.TAG
    folder = Path(tempfile.mkdtemp(prefix="car-v0627-edfix-tree-"))
    shutil.copytree(gen_cli.tree(tag), folder, dirs_exist_ok=True)
    package = advref.package(tag) / "advanced" / "src" / "codex_auto_resume_advanced"
    shutil.copytree(package, folder / "src" / "codex_auto_resume_advanced")
    return folder


def home_file(relative: str, data: bytes):
    def tune(workspace: Path):
        path = workspace / "home" / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return tune


def without(relative: str):
    def tune(workspace: Path):
        (workspace / "home" / relative).unlink()
    return tune


def folder_at(relative: str):
    def tune(workspace: Path):
        (workspace / "home" / relative).mkdir(parents=True, exist_ok=True)
    return tune


def junction_at(relative: str):
    """A junction where the note's file goes (config.is_link: the note is refused, nothing written through it)."""
    def tune(workspace: Path):
        elsewhere = workspace / "elsewhere"
        elsewhere.mkdir()
        done = subprocess.run(["cmd", "/c", "mklink", "/J", str(workspace / "home" / relative), str(elsewhere)],
                              capture_output=True, creationflags=NO_WINDOW)
        if done.returncode != 0:
            raise AssertionError("no junction on this PC: %r" % done.stdout[-300:])
    return tune


def chained(*tunes):
    def tune(workspace: Path):
        for each in tunes:
            each(workspace)
    return tune


class NoteDiff(diffs_cli.CliBase):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.trees = {"standard": gen_cli.tree(reference.TAG), "advanced": advanced_tree()}
        cls.addClassCleanup(shutil.rmtree, cls.trees["advanced"], True)

    def uninstall(self, edition: str, *words: str, tune=None, label: str = ""):
        return self.run_cli(["--home", diffs_cli.H, "uninstall", *words], world={"watcher_running": False}, tune=tune,
                            tree=self.trees[edition], label="%s: uninstall %s %s" % (edition, " ".join(words), label))

    def test_the_note_names_the_edition_that_ran(self):
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                self.uninstall(edition, "--keep-state")
                self.uninstall(edition, "--keep-state", "--keep-logs")
        advanced_state = chained(folder_at("config/advanced"),
                                 home_file("config/advanced/advanced.sqlite", b"armed capabilities"))
        with self.subTest(what="the advanced state beside it"):
            self.uninstall("advanced", "--keep-state", tune=advanced_state)
        RECORD.append("uninstall --keep-state: the note's bytes and the lines equal on a standard and an advanced tree")

    def test_an_older_note_is_replaced_by_the_edition_that_ran(self):
        for edition in ("standard", "advanced"):
            for old in (b"standard\r\n", b"advanced\r\n", b"advanced\n", b"", b"nonsense"):
                with self.subTest(edition=edition, old=old):
                    self.uninstall(edition, "--keep-state", tune=home_file(NOTE, old), label="over %r" % old)

    def test_no_note_without_keep_state_and_none_where_it_is_refused(self):
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition, what="no --keep-state"):
                self.uninstall(edition)
            with self.subTest(edition=edition, what="no --keep-state, an older note"):
                self.uninstall(edition, tune=home_file(NOTE, b"advanced\r\n"))
            with self.subTest(edition=edition, what="the state folder is not ours"):
                self.uninstall(edition, "--keep-state", tune=without(MARKER))
            with self.subTest(edition=edition, what="a junction in the note's place"):
                self.uninstall(edition, "--keep-state", tune=junction_at(NOTE))

    def test_a_note_that_cannot_be_put_in_place_is_said(self):
        for edition in ("standard", "advanced"):
            with self.subTest(edition=edition):
                self.uninstall(edition, "--keep-state", tune=folder_at(NOTE + "/inside"))
