"""v0.6.26's own test files on the Rust branch: each is the tag's, dev's own later version, or on the amendment list.

Gate check 2 (plans/v0627-rust/DECISIONS.md "When the port may go to dev and main") runs the tag's tests unedited on the
Rust core. Some cannot be: they pin a Python-era start or a C# file that a maintainer decision removed (D8, D18, P6 Q4, S6.2a),
or the repository's shape. The maintainer accepted (2026-11-29, "Gate check 2 and the tag's edited tests") a named list of
those files, as test_released_calls.AMENDED is for v0.6.10's scenarios: tests/tag_amendments.json. Every file the tag
has under tests/ and advanced/tests/ (tests/rustdiff excluded) is

* byte-equal to the tag's (read as git stores it: CRLF in the checkout is LF in the blob), or
* byte-equal to dev's own later version of it ("dev": the commit and the digest of that version), or
* in "amended": its class (TEST-EDITS: W-i, W-d, S, H, A), the decision it follows, the (non-merge) commits that made the edit, one
  line on what stays asserted, a Rust twin for every W-d file's dropped check (or the decision that took the behaviour
  away), and the sha-256 of the file as it is now - FROZEN: a later edit fails here until the entry is updated on
  purpose (three files another seat edits again, ui4's, say "recompute": Integration 15 sets their digest). A file
  amended under one decision and reworded later by a wording-only decision (WORDING_ONLY: maintainerword, 2026-12-08)
  keeps its decision and names the wording one in "also", or
* in "restored": a file another seat restores to the tag's text (gate2ci's workflow-shape fixes, ui4's make_gui change
  and Integration 15 for test_advanced_page_standard). It is expected byte-equal to the tag; until then only the text
  it waits in passes, and once it is the tag's again its entry must go, or
* in "retired": D8's six deleted test_advanced_python_* files, and the tag files whose only subject is the retired
  courier.pythonorg (seat proxy5b2's ledger), which stay as the tag's and are not counted by gate check 2's advanced half.

tests/data/durations.json ("no_verdict") deals CI parts and holds no verdict. Where the tag is not in the checkout this
is skipped, except on CI, which fetches every tag (test.yml: fetch-depth 0).

    PYTHONPATH="src;tests" python -m unittest test_tag_amendments
"""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from move_sources import (gate_inputs, judge_layout, layout_rules, new_path, old_path, revision_path,
                          read_digest, read_set_matches, same_reads_ast, path_only, rewrite_text)
LIST = ROOT / "tests" / "tag_amendments.json"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
ON_CI = os.environ.get("GITHUB_ACTIONS") == "true"
SCOPES = ("tests", "advanced/tests")
EXCLUDED = "tests/rustdiff/"
CLASSES = ("W-i", "W-d", "S", "H", "A")
# What the maintainer's decision named, and what TEST-EDITS found: the files other seats restore to the tag's text.
RESTORED_BY_SEATS = {
    "tests/test_split_runs.py", "tests/test_release_notes_bound.py", "tests/test_build_tooling_audit.py",
    "tests/test_installer_v0623_audit.py", "tests/test_setup.py", "tests/test_legacy_bootstraps.py",
    "advanced/tests/test_advanced_page_standard.py",
}
# A restored file that LATER maintainer decisions changed again, with those decisions' keys in the order they came and the
# date the first one's text holds: it is amended under the last of them alone (and, beside it, only a wording-only one in
# "also"). test_split_runs pins release.yml's test job, which the first beta's release gate (maintainer 2026-12-04,
# DECISIONS.md "첫베타") turned into rust.yml's call plus the rest of the release lane (seat relrust); and test.yml's
# matrix, whose 3.14 and 3.15 jobs ran without the window modules from the maintainer's 2026-12-08 decision (seat
# winlane, "onewindowpython"); and test.yml's lanes, which the maintainer's T1 of 2026-12-06 (DECISIONS.md "Tests
# Rust-centred", seat gate) turned into the Rust gate - it came to dev last, merged into v0.6.27-beta.6 on the maintainer's
# word of 2026-12-12 (seat gate2int), so it is the last. test_build_tooling_audit pins the jobs' time limits, which that
# same switch moved. test_setup's one docstring names the maintainer (maintainerword, 2026-12-08: wording only), and its
# source check holds the Setup's second start, which asks the archive's own setup program (nopowershell, 2026-12-20).
AMENDED_AFTER_RESTORING = {"tests/test_split_runs.py": (("first-beta-release", "onewindowpython", "tests-rust-centred"),
                                                        "2026-12-04"),
                           "tests/test_build_tooling_audit.py": (("tests-rust-centred",), "2026-12-06"),
                           "tests/test_setup.py": (("nopowershell",), "2026-12-20")}
# Decisions that change words alone (comments, docstrings, messages): the only ones an amended file may name in "also",
# beside the decision it is amended under. maintainerword: the maintainer, 2026-12-08, "owner" -> "maintainer".
WORDING_ONLY = {"maintainerword"}
# The tag's advanced test files, and how many gate check 2's advanced half counts (DECISIONS Q2: the files left after D8).
ADVANCED_TAG_FILES = 281
ADVANCED_COUNTED = 274


def digest(data: bytes) -> str:
    """The list's digest: sha-256 of the bytes with CRLF read as LF, so a checkout's line endings do not move it."""
    return hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()


def git(*arguments: str, data: bytes | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(["git", "-C", str(ROOT), *arguments], input=data, capture_output=True,
                          creationflags=NO_WINDOW, timeout=300)


def tag_blobs(tag: str) -> dict:
    """{path: blob id} of every file the tag has under tests/ and advanced/tests/, tests/rustdiff left out."""
    listed = git("ls-tree", "-r", "-z", tag, "--", *SCOPES)
    if listed.returncode != 0:
        raise AssertionError("git ls-tree %s failed: %s" % (tag, listed.stderr.decode("utf-8", "replace")))
    found = {}
    for record in listed.stdout.decode("utf-8").split("\0"):
        if not record:
            continue
        meta, path = record.split("\t", 1)
        kind, blob = meta.split()[1:3]
        if kind == "blob" and not path.startswith(EXCLUDED):
            found[path] = blob
    return found


def here_blobs(paths) -> dict:
    """{path: the blob id git would store for the checkout's file, or None where there is no file}."""
    present = [path for path in sorted(paths) if (ROOT / path).is_file()]
    found = dict.fromkeys(paths)
    if present:
        hashed = git("hash-object", "--stdin-paths", data=("\n".join(present) + "\n").encode("utf-8"))
        if hashed.returncode != 0:
            raise AssertionError("git hash-object failed: " + hashed.stderr.decode("utf-8", "replace"))
        found.update(zip(present, hashed.stdout.decode("ascii").split()))
    return found


def here_digest(path: str):
    file = ROOT / path
    return digest(file.read_bytes()) if file.is_file() else None


def judge(listing: dict, tagged: dict, here: dict, digests: dict) -> list:
    """Every problem, one sentence each. `tagged` and `here` are blob ids by path (`here`'s None: no such file);
    `digests` the list's sha-256 of each file that is there now."""
    problems = []
    amended, restored = listing["amended"], listing["restored"]
    dev, retired, quiet = listing["dev"], listing["retired"], listing["no_verdict"]
    sections = (amended, restored, dev, retired, quiet)
    for path in sorted(set().union(*sections)):
        if sum(path in section for section in sections) != 1:
            problems.append("%s is in more than one section of the list" % path)
        if path not in tagged:
            problems.append("%s is on the list but the tag has no such file" % path)
    for path in sorted(tagged):
        same = here.get(path) == tagged[path]
        now = digests.get(path)
        if path in quiet:
            continue
        if path in retired:
            state = retired[path]["state"]
            if state == "deleted" and here.get(path) is not None:
                problems.append("%s is retired as deleted (%s) but is there" % (path, retired[path]["decision"]))
            elif state == "kept" and not same:
                problems.append("%s is retired from the count but kept as the tag's, and it differs from the tag" % path)
            continue
        if here.get(path) is None:
            problems.append("%s is the tag's and was deleted or renamed: put it back, or retire it by a decision" % path)
            continue
        if path in amended:
            entry = amended[path]
            if same:
                problems.append("%s is listed as amended but is byte-equal to the tag: take it off the list" % path)
            elif now == entry.get("pending", {}).get("sha256"):
                problems.append("%s is now the text it waited for (%s): make that the entry's sha256 and drop "
                                "'pending'" % (path, entry["pending"]["by"]))
            elif now != entry["sha256"] and "recompute" in entry:
                problems.append("%s changed (sha256 now %s): %s - set the digest on purpose, check what stays "
                                "asserted, and drop 'recompute'" % (path, now, entry["recompute"]))
            elif now != entry["sha256"]:
                problems.append("%s was edited after the list froze it (sha256 now %s): an amendment is the maintainer's, "
                                "made on purpose in tests/tag_amendments.json" % (path, now))
            continue
        if path in restored:
            entry = restored[path]
            if same:
                problems.append("%s is the tag's again (%s): take its entry out of 'restored'" % (path, entry["by"]))
            elif now != entry["sha256_now"]:
                problems.append("%s is expected byte-equal to the tag once %s restores it, and is neither the tag's "
                                "nor the text it waits in (sha256 now %s)" % (path, entry["by"], now))
            continue
        if same:
            continue
        if path in dev and now == dev[path]["sha256"]:
            continue
        problems.append("%s differs from the tag (and from dev's own later version) and is on no list: v0.6.26's tests "
                        "run unedited, or the edit goes on the amendment list by a maintainer decision" % path)
    return problems


def load() -> dict:
    return json.loads(LIST.read_text(encoding="utf-8"))


class ShapeTests(unittest.TestCase):
    """The list itself, without git: every entry says what TEST-EDITS asked of it."""

    @classmethod
    def setUpClass(cls):
        cls.listing = load()

    def test_every_amendment_names_its_class_decision_commits_digest_and_what_stays(self):
        decisions = self.listing["decisions"]
        for path, entry in self.listing["amended"].items():
            with self.subTest(path):
                self.assertIn(entry["class"], CLASSES)
                self.assertIn(entry["decision"], decisions)
                self.assertTrue(entry["commits"])
                for commit in entry["commits"]:
                    self.assertRegex(commit, r"^[0-9a-f]{9,40}$")
                self.assertRegex(entry["sha256"], r"^[0-9a-f]{64}$")
                self.assertGreater(len(entry["keeps"]), 20, "one line on what stays asserted")
                also = entry.get("also", [])
                self.assertIsInstance(also, list)
                self.assertEqual(len(also), len(set(also)), "a decision named once in 'also'")
                for other in also:
                    self.assertIn(other, decisions)
                    self.assertIn(other, WORDING_ONLY, "'also' names only a wording-only decision")
                    self.assertNotEqual(other, entry["decision"])
                if "pending" in entry:
                    self.assertRegex(entry["pending"]["sha256"], r"^[0-9a-f]{64}$")
                    self.assertNotEqual(entry["pending"]["sha256"], entry["sha256"])

    def test_every_dropped_check_has_a_twin_or_the_decision_that_took_it(self):
        for path, entry in self.listing["amended"].items():
            if entry["class"] == "W-d":
                with self.subTest(path):
                    self.assertGreater(len(entry.get("twin", "")), 20, "a W-d file names its Rust twin, or 'none: ...'")

    def test_every_twin_named_is_there(self):
        """A twin is a file of the repository's: one that was renamed or deleted fails here, not silently."""
        named = 0
        for path, entry in self.listing["amended"].items():
            for twin in re.findall(r"\b(?:rust|advanced|tests)/[\w./-]+\.(?:rs|py|sh)\b", entry.get("twin", "")):
                with self.subTest(path=path, twin=twin):
                    self.assertTrue((ROOT / new_path(twin, self.listing["path_only"]["compat"])).is_file(), twin)
                    named += 1
        self.assertGreaterEqual(named, 7)

    def test_the_files_other_seats_restored_are_the_tags_and_on_no_list(self):
        """gate2ci's workflow-shape files and test_advanced_page_standard returned to the tag's text (Integration 15
        part 2 merged gate2ci and ui4): 'restored' is empty, and none of them is an amendment - but one a later maintainer
        decision changed again (AMENDED_AFTER_RESTORING), which is amended under that decision and no other but a
        wording-only one (WORDING_ONLY) beside it."""
        self.assertEqual(self.listing["restored"], {})
        self.assertLessEqual(set(AMENDED_AFTER_RESTORING), RESTORED_BY_SEATS)
        for path in RESTORED_BY_SEATS:
            with self.subTest(path):
                if path in AMENDED_AFTER_RESTORING:
                    self.assertIn(path, self.listing["amended"])
                    entry = self.listing["amended"][path]
                    later, date = AMENDED_AFTER_RESTORING[path]
                    self.assertEqual(entry["decision"], later[-1])
                    for decision in later:
                        self.assertIn(decision, self.listing["decisions"])
                    self.assertIn(date, self.listing["decisions"][later[0]])
                    for decision in later[1:]:
                        self.assertRegex(self.listing["decisions"][decision], r"\bmaintainer 2026-1[12]-\d\d\b")
                    self.assertLessEqual(set(entry.get("also", ())), WORDING_ONLY)
                else:
                    self.assertNotIn(path, self.listing["amended"])

    def test_no_file_waits_for_its_digest(self):
        """ui4's three files (test_edition_build, test_edition_window, test_reproducible) had their digests set on
        purpose at Integration 15 part 2: nothing waits with 'recompute' or 'pending' any more."""
        waiting = sorted(path for path, entry in self.listing["amended"].items()
                         if "recompute" in entry or "pending" in entry)
        self.assertEqual(waiting, [])

    def test_every_retirement_is_d8s(self):
        for path, entry in self.listing["retired"].items():
            with self.subTest(path):
                self.assertEqual(entry["decision"], "D8")
                self.assertIn(entry["state"], ("deleted", "kept"))
                self.assertTrue(path.startswith("advanced/tests/test_advanced_"))
        self.assertEqual(sorted(path for path, entry in self.listing["retired"].items() if entry["state"] == "deleted"),
                         ["advanced/tests/test_advanced_python_%s.py" % name for name in
                          ("card_reads", "choice", "deadlines", "retire", "sweep_later", "trickle")])

    def test_only_the_dealing_file_holds_no_verdict(self):
        self.assertEqual(list(self.listing["no_verdict"]), ["tests/data/durations.json"])


class JudgeTests(unittest.TestCase):
    """The judge refuses what it is written to refuse, on planted inputs: a judge gone blind fails here."""

    def setUp(self):
        self.listing = {"amended": {"tests/a.py": {"sha256": digest(b"edited a\n")}},
                        "restored": {"tests/r.py": {"by": "gate2ci", "sha256_now": digest(b"waiting r\n")}},
                        "dev": {"tests/d.py": {"sha256": digest(b"dev d\n")}},
                        "retired": {"advanced/tests/gone.py": {"state": "deleted", "decision": "D8"},
                                    "advanced/tests/kept.py": {"state": "kept", "decision": "D8"}},
                        "no_verdict": {"tests/data/durations.json": ""}}
        self.tagged = {name: "tag-" + name for name in ("tests/a.py", "tests/r.py", "tests/d.py", "tests/t.py",
                                                        "advanced/tests/gone.py", "advanced/tests/kept.py",
                                                        "tests/data/durations.json")}
        self.here = dict(self.tagged, **{"tests/a.py": "x", "tests/r.py": "y", "tests/d.py": "z",
                                         "advanced/tests/gone.py": None, "tests/data/durations.json": "w"})
        self.digests = {"tests/a.py": digest(b"edited a\r\n"), "tests/r.py": digest(b"waiting r\n"),
                        "tests/d.py": digest(b"dev d\n")}

    def problems(self, changes=None):
        here, digests = dict(self.here), dict(self.digests)
        for path, (blob, text) in (changes or {}).items():
            here[path] = blob
            digests[path] = None if text is None else digest(text)
        return judge(self.listing, self.tagged, here, digests)

    def test_the_planted_branch_passes(self):
        self.assertEqual(self.problems(), [])

    def test_an_edit_to_a_tag_file_on_no_list_fails(self):
        self.assertEqual(len(self.problems({"tests/t.py": ("edited", b"t\n")})), 1)

    def test_an_edit_to_a_listed_file_fails(self):
        found = self.problems({"tests/a.py": ("again", b"edited a, then again\n")})
        self.assertEqual(len(found), 1)
        self.assertIn("edited after the list froze it", found[0])

    def test_a_file_waiting_for_its_digest_still_fails_when_it_changes_and_says_who_sets_it(self):
        self.listing["amended"]["tests/a.py"]["recompute"] = "digest recomputed at Integration 15 after ui4 merges"
        found = self.problems({"tests/a.py": ("ui4", b"ui4's a\n")})
        self.assertEqual(len(found), 1)
        self.assertIn("Integration 15", found[0])

    def test_a_listed_file_back_to_the_tag_must_leave_the_list(self):
        self.assertIn("take it off the list", self.problems({"tests/a.py": ("tag-tests/a.py", b"tag a\n")})[0])

    def test_a_restored_file_is_the_tag_or_its_waiting_text_and_nothing_else(self):
        self.assertIn("neither the tag's", self.problems({"tests/r.py": ("other", b"other r\n")})[0])
        self.assertIn("take its entry out", self.problems({"tests/r.py": ("tag-tests/r.py", b"tag r\n")})[0])

    def test_dev_s_version_passes_and_another_does_not(self):
        self.assertEqual(self.problems({"tests/d.py": ("tag-tests/d.py", b"tag d\n")}), [])
        self.assertEqual(len(self.problems({"tests/d.py": ("other", b"other d\n")})), 1)

    def test_a_deleted_tag_file_fails_unless_retired(self):
        self.assertEqual(len(self.problems({"tests/t.py": (None, None)})), 1)
        self.assertEqual(len(self.problems({"advanced/tests/gone.py": ("back", b"back\n")})), 1)
        self.assertEqual(len(self.problems({"advanced/tests/kept.py": ("edited", b"kept\n")})), 1)

    def test_an_entry_in_two_sections_or_for_no_tag_file_fails(self):
        self.listing["dev"]["tests/a.py"] = {"sha256": ""}
        self.listing["amended"]["tests/new.py"] = {"sha256": ""}
        found = self.problems()
        self.assertTrue(any("more than one section" in each for each in found), found)
        self.assertTrue(any("tests/new.py is on the list but the tag has no such file" in each for each in found), found)



    def path_case(self, old, now, *, listed=True, extra_paths=(), amended=False):
        path = "fixture/path.py"
        files = [path, "gui/Window.cs", *extra_paths]
        listing = {"amended": {}, "restored": {}, "dev": {}, "retired": {}, "no_verdict": {}}
        tag = old
        if amended:
            tag = b"the tag's original text\n"
            listing["amended"][path] = {"sha256": digest(old)}
        listing["path_only"] = {"compat": "keep", "moves": layout_rules(files, "keep"),
                                "files": [path] if listed else []}
        return judge_layout(listing, {path: tag}, {path: old}, {path: now}, files)

    def test_path_only_accepts_tag_and_existing_amendment(self):
        old = b'ROOT / "gui" / "Window.cs"\nassert count == 1\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\nassert count == 1\n'
        for amended in (False, True):
            self.assertEqual(self.path_case(old, now, amended=amended), ([], {"fixture/path.py": old}))

    def test_path_only_list_is_exact(self):
        old = b'ROOT / "gui" / "Window.cs"\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\n'
        self.assertTrue(self.path_case(old, now, listed=False)[0])
        self.assertTrue(self.path_case(old, old)[0])

    def test_path_only_refuses_non_path_edits(self):
        old = b'ROOT / "gui" / "Window.cs"\nassert count == 1\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\nassert count == 1\n'
        self.assertTrue(self.path_case(old, now + b"x")[0])
        self.assertTrue(self.path_case(old, now.replace(b"== 1", b"== 2"))[0])

    def test_path_only_refuses_installed_and_historical_paths(self):
        for old, now in (
            (b'installed_root / "gui" / "Window.cs"\n', b'installed_root / "src" / "gui" / "Window.cs"\n'),
            (b'git show v0.6.26:gui/Window.cs\n', b'git show v0.6.26:src/gui/Window.cs\n'),
            (b'"payload/app/gui/Window.cs"\n', b'"payload/app/src/gui/Window.cs"\n'),
        ):
            self.assertTrue(self.path_case(old, now)[0])

    def test_path_only_refuses_ambiguous_layout(self):
        old = b'ROOT / "gui" / "Window.cs"\n'
        now = b'ROOT / "src" / "gui" / "Window.cs"\n'
        self.assertTrue(self.path_case(old, now, extra_paths=("src/gui/Window.cs",))[0])

    def test_same_reads_refuses_missing_or_extra_files(self):
        files = ["gui/Window.cs", "gui/Other.cs"]
        entry = {"files": sorted(files), "sha256": read_digest(files)}
        self.assertTrue(read_set_matches(entry, files))
        self.assertFalse(read_set_matches(entry, files[:1]))
        self.assertFalse(read_set_matches(entry, files + ["gui/Extra.cs"]))

    def test_same_reads_refuses_a_changed_assertion_or_expected_value(self):
        path = "tests/test_release_list_bound.py"
        old = b'files = [*sorted((ROOT / "src").rglob("*.py"))]\nself.assertEqual(count, 1)\n'
        inventory = {path, "src", "src/auto_resume.py", "src/codex_auto_resume"}
        moved = rewrite_text(old.decode(), path, "keep", inventory).encode()
        self.assertTrue(same_reads_ast(old, moved, path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"assertEqual", b"assertNotEqual"), path, "keep", inventory))
        self.assertFalse(same_reads_ast(old, moved.replace(b"count, 1", b"count, 2"), path, "keep", inventory))

    def test_standards_paths_refuse_a_changed_word(self):
        path = "docs/STANDARDS.md"
        old = b'Only gui/Window.cs reads this.\n'
        moved = b'Only src/gui/Window.cs reads this.\n'
        inventory = {path, "gui", "gui/Window.cs"}
        self.assertTrue(path_only(old, moved, path, "keep", inventory))
        self.assertFalse(path_only(old, moved.replace(b"Only", b"Also"), path, "keep", inventory))

class BranchTests(unittest.TestCase):
    """The checkout against the tag."""

    @classmethod
    def setUpClass(cls):
        cls.listing = load()
        cls.tag = cls.listing["tag"]
        if git("rev-parse", "--verify", "--quiet", cls.tag + "^{commit}").returncode != 0:
            if ON_CI:
                raise AssertionError("%s is not in the checkout: CI fetches every tag" % cls.tag)
            raise unittest.SkipTest("%s is not in this checkout" % cls.tag)
        cls.tagged = tag_blobs(cls.tag)
        locations, cls.path_problems, recovered = gate_inputs(ROOT, cls.listing)
        actual = here_blobs(locations.values())
        cls.here = {old: actual[new] for old, new in locations.items()}
        cls.digests = {old: here_digest(new) for old, new in locations.items()}
        original = tag_blobs(cls.listing["path_only"]["baseline"])
        for path, data in recovered.items():
            cls.here[path] = original[path]
            cls.digests[path] = digest(data)

    def test_every_tag_file_is_the_tags_devs_or_on_the_list(self):
        problems = self.path_problems + judge(self.listing, self.tagged, self.here, self.digests)
        self.assertEqual(problems, [], "\n" + "\n".join(problems))

    def test_every_amendment_was_made_by_the_commits_it_names(self):
        # One walk for every file (a path-limited walk per file took minutes on a loaded machine). A merge lists
        # only what it changed itself beyond the automatic merge of its parents (--diff-merges=remerge), so a
        # conflict's resolution can be named and a merge is never credited with its branches' edits.
        made = git("log", "--format=@%H", "--name-only", "--diff-merges=remerge", "%s..HEAD" % self.tag,
                   "--", *SCOPES, "src/advanced/tests")
        self.assertEqual(made.returncode, 0, made.stderr)
        touched, commit = {}, None
        for line in made.stdout.decode("utf-8").splitlines():
            if line.startswith("@"):
                commit = line[1:]
            elif line.strip():
                touched.setdefault(old_path(line.strip()), set()).add(commit)
        for path, entry in self.listing["amended"].items():
            with self.subTest(path):
                commits = touched.get(path, set())
                for commit in entry["commits"]:
                    self.assertTrue(any(each.startswith(commit) for each in commits),
                                    "%s did not edit %s after %s" % (commit, path, self.tag))

    def test_devs_versions_are_dev_s_commits(self):
        for path, entry in self.listing["dev"].items():
            with self.subTest(path):
                shown = git("show", "%s:%s" % (entry["commit"], revision_path(ROOT, entry["commit"], path)))
                self.assertEqual(shown.returncode, 0, shown.stderr)
                self.assertEqual(digest(shown.stdout), entry["sha256"])
                self.assertEqual(git("merge-base", "--is-ancestor", self.tag, entry["commit"]).returncode, 0,
                                 "dev's version is a commit after the tag")

    def test_gate_check_2_counts_the_advanced_files_left_after_d8(self):
        advanced = [path for path in self.tagged if re.fullmatch(r"advanced/tests/test_[^/]*\.py", path)]
        self.assertEqual(len(advanced), ADVANCED_TAG_FILES)
        retired = [path for path in self.listing["retired"] if path in advanced]
        self.assertEqual(len(advanced) - len(retired), ADVANCED_COUNTED)


if __name__ == "__main__":
    unittest.main()
