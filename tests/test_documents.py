"""A push that changes only documents runs only the tests that read one, and nothing takes such a run for a whole one.

tests/rustdiff/documents.py decides and finds; test.yml runs what it says; release.yml, durations.yml and rust-durations.yml
tell the two kinds apart by one job's name. READS_DOCUMENTS below is what a module says of itself that opens a document its
own text does not name."""
from __future__ import annotations

import functools
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
sys.path.insert(0, str(ROOT / "tests" / "rustdiff"))
import documents  # noqa: E402
import rust_lanes as lanes  # noqa: E402
import workflow_conditions as conditions  # noqa: E402

READS_DOCUMENTS = True
WORKFLOWS = ROOT / ".github" / "workflows"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
REPO = "songyb111-gachon/codex-auto-resume-windows"


def job(file: str, name: str) -> str:
    source = (WORKFLOWS / file).read_text(encoding="utf-8")
    return re.split(r"(?m)^  [A-Za-z]", source.split("\n  %s:\n" % name, 1)[1], maxsplit=1)[0]


def condition(block: str) -> str:
    return re.search(r"(?m)^    if: (.+)$", block).group(1)


def write(folder: Path, name: str, text: str) -> Path:
    path = folder / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")
    return path


class WhatADocumentIsTests(unittest.TestCase):
    def test_the_list_is_short_and_pictures_and_evidence_are_not_on_it(self):
        for path in ("README.md", "docs/GUIDE.ko.md", "docs/evidence/README.md", "skills/codex-auto-resume/SKILL.md",
                     "scripts/ko_branch.json", "src/advanced/ko_branch.json", "scripts/release.json",
                     "tests/data/durations.json", "tests/data/rust_durations.json"):
            self.assertTrue(documents.is_document(path), path)
        for path in ("docs/images/dashboard.png", "docs/evidence/loaded-thread-delivery.json", "assets/screenshots.json",
                     "scripts/ko_sync.py", ".github/workflows/test.yml", "src/x.md.rs", "tests/data/outcomes.json",
                     "scripts/python_support.json", "LICENSE", "docs/release.json"):
            self.assertFalse(documents.is_document(path), path)
        for path in documents.TABLES + (documents.RELEASES,):
            self.assertTrue((ROOT / path).is_file(), path)

    def test_release_json_is_one_only_where_its_digests_alone_changed(self):
        text = (ROOT / documents.RELEASES).read_text(encoding="utf-8")
        changed = json.loads(text)
        changed["sha256"]["9.9.9"] = "0" * 64
        changed["advanced"]["sha256"]["9.9.9"] = "1" * 64
        self.assertTrue(documents.digests_only(text, json.dumps(changed)))
        for key, value in (("prerelease", ["9.9.9"]), ("owner", "someone"), ("archive", "other.zip")):
            self.assertFalse(documents.digests_only(text, json.dumps(changed | {key: value})), key)
        self.assertFalse(documents.digests_only(text, json.dumps(changed | {"advanced": changed["advanced"] | {"since": "9.9.9"}})))
        for other in (None, "", "{", "[]", "3"):
            self.assertFalse(documents.digests_only(text, other), other)

    def test_no_program_is_built_from_a_document(self):
        """The short run tests with the build of the commit it is compared with: a document taken into a program would make
        that another program."""
        taken = re.compile(r"include_(?:str|bytes)!\(\s*\"([^\"]+)\"")
        for workspace in documents.WORKSPACES:
            for path in sorted((ROOT / workspace / "crates").glob("*/build*.rs")):
                self.assertIsNone(documents.NAMES.search("\n".join(re.findall(r'"([^"]*)"', path.read_text(encoding="utf-8")))),
                                  path)
            for path in sorted((ROOT / workspace / "crates").glob("*/src/**/*.rs")):
                for name in taken.findall(path.read_text(encoding="utf-8")):
                    found = Path(os.path.normpath(path.parent / name))
                    if ROOT not in found.parents or not documents.is_document(found.relative_to(ROOT).as_posix()):
                        continue
                    self.assertTrue(self._for_tests(path), "%s takes %s into a program" % (path, name))

    def _for_tests(self, path: Path) -> bool:
        """Whether a module is declared for the tests alone, by the file that declares it or by one above."""
        for outer in [*sorted(path.parent.glob("*.rs")), path.parent.with_suffix(".rs")]:
            declared = outer.is_file() and re.search(r"((?:#\[[^\n]*\]\s*)*)(?:pub )?mod %s;" % path.stem, outer.read_text(encoding="utf-8"))
            if declared:
                return "#[cfg(test)]" in declared.group(1) or outer.stem not in ("lib", "main", "mod") and self._for_tests(outer)
        return False


class ReadersTests(unittest.TestCase):
    """The search over a tree of its own, then what the real one is dealt into."""

    def setUp(self):
        self._scratch = tempfile.TemporaryDirectory(prefix="car-documents-")
        self.addCleanup(self._scratch.cleanup)
        self.root = Path(self._scratch.name).resolve()
        for name, text in {
            "tests/test_names.py": 'TEXT = (ROOT / "docs" / "GUIDE.md").read_text()\n',
            "tests/test_folder.py": 'FOUND = sorted((ROOT / "docs").iterdir())\n',
            "tests/test_table.py": 'TABLE = "tests/data/durations.json"\n',
            "tests/test_lists.py": 'run(["git", "ls-files", "-z"])\n',
            "tests/test_lists_sources.py": 'run(["git", "ls-files", "-z", "--", "src/gui"])\n',
            "tests/test_through.py": "import reading_helper\n",
            "tests/test_picks.py": 'FOUND = [path for path in walk() if path.suffix in (".py", ".json")]\n',
            "tests/test_picks_sources.py": 'FOUND = [path for path in walk() if path.suffix in (".py", ".cs")]\n',
            "tests/test_own_records.py": 'FOUND = [path for path in home.iterdir() if path.suffix in (".json", ".jsonl")]\n',
            "tests/test_two_tools_away.py": "import outer_tool\n",
            "tests/test_plain_tool.py": "import plain_tool\n",
            "tests/test_starts.py": 'run([sys.executable, "scripts/tool.py"])\n',
            "tests/test_says_so.py": "READS_DOCUMENTS = True\n",
            "tests/test_prose.py": '"""Reads docs/GUIDE.md, it says."""\n# README.md\nX = 1\n',
            "tests/test_nothing.py": "import plain_helper\n",
            "tests/test_through_a_test.py": "from test_names import TEXT\n",
            "tests/test_two_tests_away.py": "import test_through\n",
            "tests/reading_helper.py": 'PATH = "README.md"\n',
            "tests/plain_helper.py": "PATH = 'src/x.py'\n",
            "scripts/tool.py": 'PATH = "CHANGELOG.md"\n',
            "scripts/between.py": "from tool import PATH\n",
            "scripts/outer_tool.py": "import between\n",
            "scripts/plain_tool.py": "import plain_helper\n",
            "src/advanced/tests/test_advanced_names.py": 'X = "SKILL.md"\n',
        }.items():
            write(self.root, name, text)

    def test_a_module_is_found_by_its_text_its_helpers_or_its_own_word(self):
        self.assertEqual(documents.readers(self.root), {
            "tests/test_names.py", "tests/test_folder.py", "tests/test_table.py", "tests/test_lists.py", "tests/test_through.py",
            "tests/test_through_a_test.py", "tests/test_picks.py", "tests/test_two_tools_away.py",
            "tests/test_two_tests_away.py", "tests/test_starts.py", "tests/test_says_so.py", "src/advanced/tests/test_advanced_names.py"})

    def test_what_the_first_runs_on_github_found_stays_found(self):
        """Every module the guard named in the first whole runs: what each opens, something it loads or picks up opens."""
        self.assertLessEqual({"tests/test_%s.py" % name for name in (
            "rustdiff_soak", "smoke_archive", "reported_counts", "release_unread_modules", "release_tags", "network_allow_list",
            "motion_press_keeps_hover", "install_motion_own_still", "install_motion_clock", "gui_setup_start",
            "bootstrap_dashboard_start", "rev_install", "revb2_review", "rust_install_undo_state", "review9_install",
            "rust_edition_left", "bughunt_install", "rust_instfix")}, documents.readers())

    def test_a_rust_source_is_found_where_it_names_one_and_reaches_the_repository(self):
        crates = "src/rust/crates/"
        write(self.root, crates + "one/src/deep/reads.rs", 'let d = env!("CARGO_MANIFEST_DIR"); d.join("docs/GUIDE.md");')
        write(self.root, crates + "two/tests/takes.rs", 'include_str!("../../../../../README.md")')
        write(self.root, crates + "three/src/lib.rs", '// "README.md"\nlet x = env!("CARGO_MANIFEST_DIR");')
        write(self.root, crates + "four/src/lib.rs", 'home.join("default-home.md")')
        write(self.root, "src/advanced/rust/crates/five/tests/six/main.rs", 'env!("CARGO_MANIFEST_DIR"); "scripts/release.json"')
        self.assertEqual(documents.rust_readers(self.root), [
            ("src/advanced/rust", "five", "--test six"), ("src/rust", "one", "--lib"), ("src/rust", "two", "--test takes")])

    def test_the_known_rust_readers_are_among_them(self):
        found = documents.rust_readers()
        self.assertIn(("src/rust", "car-installer", "--lib"), found)
        for workspace, crate, _words in found:
            self.assertTrue((ROOT / workspace / "crates" / crate / "Cargo.toml").is_file())

    files = staticmethod(functools.lru_cache(maxsize=None)(lanes.document_files))

    def test_the_short_run_holds_every_reader_in_every_lane_it_runs_in(self):
        readers = documents.readers()
        self.assertGreater(len(readers), 50)
        self.assertIn("tests/test_korean.py", readers)
        self.assertLess(len(readers), len(lanes.release_files()) / 2, "a short run that is none")
        dealt = {run: self.files(run) for run in lanes.DOCUMENT_RUNS}
        for run, names in dealt.items():
            self.assertTrue(names, run)
            self.assertEqual(len(names), len(set(names)), run)
        for lane in lanes.LANES:
            held = [name for run, names in dealt.items() if run.startswith(lane + "-") for name in names]
            self.assertEqual(sorted(held), sorted(set(lanes.files(lane)) & readers), lane)
        self.assertEqual({name for names in dealt.values() for name in names},
                         {name for name in readers if name.rsplit("/", 1)[-1] not in lanes.RETIRED_T8})

    def test_each_run_is_started_as_the_whole_run_starts_its_lane(self):
        asked = []
        with unittest.mock.patch.object(lanes, "surface_probe", lambda: "painter"), unittest.mock.patch.dict(os.environ), \
                unittest.mock.patch.object(lanes, "document_files", self.files), \
                unittest.mock.patch.object(lanes, "run_files", lambda *given: asked.append(("files", given[0], given[1])) or 0), \
                unittest.mock.patch.object(lanes, "run_proxy", lambda *_given, **named: asked.append(("proxy", named["names"])) or 0), \
                unittest.mock.patch.object(lanes, "run_release_rest", lambda *_given, **named: asked.append(("rest", named["names"])) or 0):
            for run in ("standard-2", "advanced-1", "proxy", "rest"):
                self.assertEqual(lanes.main(["--documents", run]), 0)
        proxied = self.files("proxy")
        beside = [name for name in proxied if name in lanes.FILES_STEP]
        self.assertEqual(asked, [("files", "standard", self.files("standard-2")),
                                 ("files", "advanced", self.files("advanced-1")),
                                 ("proxy", [name.rsplit("/", 1)[-1] for name in proxied if name not in beside]),
                                 ("files", "advanced", beside), ("rest", self.files("rest"))])


class WatchTests(unittest.TestCase):
    """A module that opens a document and is not found by the search fails the part of the whole run it opened it in."""

    HIDDEN = """import unittest
from pathlib import Path
class OpensTests(unittest.TestCase):
    def test_it(self):
        self.assertTrue((Path("do" + "cs") / ("GUI" + "DE.m" + "d")).read_text())
"""

    def worker(self, text: str) -> tuple:
        with tempfile.TemporaryDirectory(prefix="car-documents-") as folder:
            root = Path(folder).resolve()
            write(root, "docs/GUIDE.md", "words\n")
            write(root, "tests/test_opens.py", text)
            for name in ("scripts/test_parts.py", "tests/rustdiff/documents.py"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / name, root / name)
            environment = {name: value for name, value in os.environ.items() if name not in ("CODEX_AR_CORE", "PYTHONPATH")}
            done = subprocess.run([sys.executable, "-X", "utf8", "scripts/test_parts.py", "--worker", "tests", "--report",
                                   "report.json", "test_opens.py"], cwd=root, env=environment, capture_output=True, text=True,
                                  encoding="utf-8", errors="replace", timeout=300, creationflags=NO_WINDOW)
            return done.returncode, json.loads((root / "report.json").read_text(encoding="utf-8")), done.stdout + done.stderr

    def test_the_part_fails_though_every_test_passed(self):
        code, report, said = self.worker(self.HIDDEN)
        self.assertEqual((code, report["ok"], report["counts"]["failures"], report["counts"]["errors"]), (1, False, 0, 0), said)
        self.assertEqual(len(report["unseen"]), 1)
        self.assertIn("tests/test_opens.py opened docs/guide.md", report["unseen"][0])
        self.assertIn("::error title=a module that reads a document::tests/test_opens.py", said)

    def test_it_passes_once_the_module_says_so_or_names_it(self):
        for text in ("READS_DOCUMENTS = True\n" + self.HIDDEN, 'PATH = "docs/GUIDE.md"\n' + self.HIDDEN,
                     self.HIDDEN.replace('("GUI" + "DE.m" + "d")', '"GUIDE.md"')):
            with self.subTest(text.splitlines()[0]):
                code, report, said = self.worker(text)
                self.assertEqual((code, report["ok"], report["unseen"]), (0, True, []), said)

    def test_only_this_tree_s_documents_and_only_a_module_s_own_opens_count(self):
        with tempfile.TemporaryDirectory(prefix="car-documents-") as folder:
            root = Path(folder).resolve()
            watch = documents.Watch("tests", root)
            asks = compile("def ask(watch, path):\n    watch.audit('open', (path, 'r', 0))\n", str(root / "tests" / "test_a.py"), "exec")
            scope = {}
            exec(asks, scope)
            for path in (str(root / "docs" / "images" / "a.png"), str(root.parent / "README.md"), str(root / "build" / "README.md"),
                         str(root / "docs" / "evidence" / "a.json"), 7):
                scope["ask"](watch, path)
            watch.audit("import", ("README.md",))
            self.assertEqual(watch.opened, {})
            scope["ask"](watch, os.fsencode(root / "README.md"))
            scope["ask"](watch, str(root / "scripts" / "release.json"))
            self.assertEqual(watch.opened, {"tests/test_a.py": {"readme.md", "scripts/release.json"}})

    def test_every_suite_worker_is_watched_and_the_proxy_reads_what_was_found(self):
        source = (ROOT / "scripts" / "test_parts.py").read_text(encoding="utf-8")
        work = source[source.index("\ndef work("):source.index("\ndef counts_of(")]
        self.assertIn('"ok": result.wasSuccessful() and not unseen', work)
        self.assertIn('return 0 if record["ok"] else 1', work)

        class Ledger:
            RUN_INTENDED = {}
            refpython = unittest.mock.Mock()

            def _lane(self, _files, proxied, _scratch, _debug):
                return {"unseen": ["found"] if proxied else []}, {}

            @staticmethod
            def _outcomes(_report):
                return {}

            def run(self, files, _pages, seconds=None):
                self._lane(files, False, None, False), self._lane(files, True, None, False)
                return 0

        ledger = Ledger()
        with unittest.mock.patch.object(lanes, "_load", lambda *_given: ledger), unittest.mock.patch.dict(os.environ):
            self.assertEqual(lanes.run_proxy(None, None, "bundled", names=["test_advanced_a.py"]), 1)
            ledger._lane = lambda *_given: ({"unseen": []}, {})
            self.assertEqual(lanes.run_proxy(None, None, "bundled", names=["test_advanced_a.py"]), 0)


class DecideTests(unittest.TestCase):
    """Which run a push gets, over a repository and answers of its own. Everything but one case is the whole run."""

    @classmethod
    def setUpClass(cls):
        cls._scratch = tempfile.TemporaryDirectory(prefix="car-documents-", ignore_cleanup_errors=True)
        cls.addClassCleanup(cls._scratch.cleanup)
        cls.root = Path(cls._scratch.name).resolve() / "repository"
        cls.root.mkdir()
        cls.git("init", "-q", "-b", "dev")
        release = (ROOT / documents.RELEASES).read_text(encoding="utf-8")
        write(cls.root, documents.RELEASES, release)
        write(cls.root, "docs/GUIDE.md", "one\n" * 40)
        write(cls.root, "docs/GUIDE.ko.md", "하나\n")
        write(cls.root, "src/code.rs", "fn main() {}\n" * 40)
        cls.base = cls.commit("base")
        write(cls.root, "docs/GUIDE.md", "two\n" * 40)
        pinned = json.loads(release)
        pinned["sha256"]["9.9.9"] = "0" * 64
        write(cls.root, documents.RELEASES, json.dumps(pinned))
        (cls.root / "docs/GUIDE.ko.md").unlink()
        write(cls.root, "docs/NEW.md", "new\n")
        cls.words = cls.commit("documents")
        cls.git("branch", "words")

    @classmethod
    def git(cls, *words) -> str:
        done = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "core.autocrlf=false",
                               "-c", "commit.gpgsign=false", "-C", str(cls.root), *words], capture_output=True, text=True,
                              encoding="utf-8", check=True, creationflags=NO_WINDOW)
        return done.stdout.strip()

    @classmethod
    def commit(cls, message: str) -> str:
        cls.git("add", "-A")
        cls.git("commit", "-q", "--allow-empty", "-m", message)
        return cls.git("rev-parse", "HEAD")

    def setUp(self):
        self.git("checkout", "-q", "-B", "dev", self.words)

    def run_of(self, commit, number=7, **changed) -> dict:
        return {"id": number, "head_sha": commit, "event": "push", "head_branch": "dev", "status": "completed",
                "conclusion": "success", "path": documents.WORKFLOW, "head_repository": {"full_name": REPO}} | changed

    def decide(self, runs, jobs=None, kept=None, root=None, asked=None, **environment):
        """The answer for these runs (each listed for its own branch, as GitHub does), or the reason for a whole run."""
        whole = {"total_count": 2, "jobs": [{"name": "whole run", "conclusion": "success"}, {"name": "rest", "conclusion": "success"}]}

        def ask(path):
            if asked is not None:
                asked.append(path)
            if "/workflows/test.yml/runs?" in path:
                branch = re.search(r"[?&]branch=(\w+)", path).group(1)
                self.assertIn("status=success", path)
                return {"workflow_runs": [run for run in runs if run["head_branch"] == branch]} if isinstance(runs, list) else runs
            number = int(re.search(r"/runs/(\d+)/", path).group(1))
            if "/jobs?" in path:
                return (jobs or {}).get(number, whole)
            return {"artifacts": [{"name": documents.BUILD, "expired": False}]} if kept is None else kept
        given = {"GITHUB_EVENT_NAME": "push", "GITHUB_REPOSITORY": REPO, "GITHUB_REF": "refs/heads/dev",
                 "GITHUB_SHA": self.git("rev-parse", "HEAD"), "GITHUB_ACTOR": "someone", "GITHUB_TRIGGERING_ACTOR": "someone"}
        try:
            return documents.decide(given | environment, ask, root or self.root)
        except documents.Whole as reason:
            return str(reason)

    def test_documents_alone_since_a_whole_green_run_are_the_short_one(self):
        paths = ["docs/GUIDE.ko.md", "docs/GUIDE.md", "docs/NEW.md", "scripts/release.json"]
        for run in (self.run_of(self.base), self.run_of(self.base, event="workflow_dispatch"), self.run_of(self.base, head_branch="main")):
            self.assertEqual(self.decide([run]), (7, self.base, paths))
        self.assertEqual(self.decide([self.run_of(self.base)], GITHUB_REF="refs/heads/main"), (7, self.base, paths))
        self.assertEqual(self.decide([self.run_of(self.words)]), (7, self.words, []), "the same commit once more")

    def test_no_whole_green_run_to_compare_with(self):
        other = self.git("commit-tree", "-m", "elsewhere", self.base + "^{tree}")
        for runs in ([], [self.run_of(other)], [self.run_of("b" * 40)], [self.run_of(self.base, conclusion="failure")],
                     [self.run_of(self.base, conclusion="cancelled")], [self.run_of(self.base, status="in_progress", conclusion=None)],
                     [self.run_of(self.base, event="pull_request")], [self.run_of(self.base, head_repository={"full_name": "other/fork"})],
                     [self.run_of(self.base, path=".github/workflows/rust.yml")]):
            with self.subTest(runs):
                self.assertEqual(self.decide(runs), "no commit before this one has a green whole run")

    def test_a_short_run_is_never_compared_with(self):
        for jobs in ({"total_count": 1, "jobs": [{"name": "documents only", "conclusion": "success"}]},
                     {"total_count": 1, "jobs": [{"name": "whole run", "conclusion": "skipped"}]},
                     {"total_count": 2, "jobs": [{"name": "whole run", "conclusion": "success"}, {"name": "whole run", "conclusion": "failure"}]},
                     {"total_count": 101, "jobs": [{"name": "whole run", "conclusion": "success"}]}):
            with self.subTest(jobs):
                self.assertEqual(self.decide([self.run_of(self.base)], jobs={7: jobs}), "no commit before this one has a green whole run")
        # The nearest whole one is, past the short ones after it.
        write(self.root, "docs/GUIDE.md", "three\n")
        self.commit("more documents")
        short = {"total_count": 1, "jobs": [{"name": "whole run", "conclusion": "skipped"}]}
        found = self.decide([self.run_of(self.words, 8), self.run_of(self.base, 7)], jobs={8: short})
        self.assertEqual(found[:2], (7, self.base))
        self.assertEqual(self.decide([self.run_of(self.words, 8), self.run_of(self.base, 7)])[:2], (8, self.words))

    def test_only_the_nearest_runs_are_asked(self):
        """A branch with hundreds of green runs from before a run said what it was: asked one after another they took longer
        than the job may, and no test ran at all."""
        short = {"total_count": 1, "jobs": [{"name": "documents only", "conclusion": "success"}]}
        old = [self.run_of(self.base, number) for number in range(100, 300)]
        asked = []
        self.assertEqual(self.decide(old, jobs={each["id"]: short for each in old}, asked=asked),
                         "no commit before this one has a green whole run")
        self.assertEqual(len([path for path in asked if "/jobs?" in path]), documents.LOOKS)
        self.assertEqual(self.decide([self.run_of(self.words, 300), *old], jobs={each["id"]: short for each in old})[:2], (300, self.words))

    def test_a_slow_github_is_a_whole_run_and_not_a_job_that_ends(self):
        clock = iter(range(0, 10_000, 25))
        asked = []
        with unittest.mock.patch.object(documents.time, "monotonic", lambda: next(clock)):
            self.assertEqual(self.decide([self.run_of(self.base)], asked=asked), "GitHub has not answered everything in 60 seconds")
        self.assertEqual(len(asked), 2)

    def test_code_that_no_whole_run_passed_is_not_hidden_behind_a_document(self):
        """The commit before this one is the wrong thing to compare with: its own run may have been red, or superseded."""
        write(self.root, "src/code.rs", "fn main() { broken }\n")
        self.commit("code whose run was red")
        write(self.root, "docs/GUIDE.md", "four\n")
        self.commit("then a document")
        self.assertEqual(self.decide([self.run_of(self.base)]), "src/code.rs is not a document")

    def test_a_file_that_is_no_document_or_crosses_the_border(self):
        def moved_in():
            self.git("mv", "src/code.rs", "docs/CODE.md")

        def moved_out():
            self.git("mv", "docs/GUIDE.md", "src/guide.rs")

        def runnable():
            self.git("update-index", "--chmod=+x", "docs/GUIDE.md")

        def linked():
            blob = self.git("rev-parse", "HEAD:docs/GUIDE.md")
            self.git("update-index", "--cacheinfo", "120000,%s,docs/GUIDE.md" % blob)

        def owner():
            text = json.loads((self.root / documents.RELEASES).read_text(encoding="utf-8"))
            write(self.root, documents.RELEASES, json.dumps(text | {"owner": "someone"}))
            self.git("add", documents.RELEASES)

        def gone():
            self.git("rm", "-q", documents.RELEASES)
        for change, reason in ((moved_in, "src/code.rs is not a document"), (moved_out, "src/guide.rs is not a document"),
                               (runnable, "docs/GUIDE.md is not a plain file changed in place"),
                               (linked, "docs/GUIDE.md is not a plain file changed in place"),
                               (owner, "scripts/release.json changed in more than its digests"),
                               (gone, "scripts/release.json changed in more than its digests")):
            with self.subTest(change.__name__):
                self.git("checkout", "-q", "-f", "-B", "dev", self.words)
                change()
                self.git("commit", "-q", "-m", change.__name__)
                self.assertEqual(self.decide([self.run_of(self.base)]), reason)
        self.git("reset", "-q", "--hard")

    def test_an_answer_that_cannot_be_read(self):
        good = [self.run_of(self.base)]
        for runs in ({}, {"workflow_runs": None}, {"workflow_runs": [{}]}, {"workflow_runs": [self.run_of(self.base, head_repository=None)]},
                     {"workflow_runs": [self.run_of(self.base, head_sha=None)]}, None):
            with self.subTest(runs):
                self.assertIn("cannot be read", self.decide(runs))
        for jobs in ({}, {"total_count": None, "jobs": []}, {"total_count": 1}):
            with self.subTest(jobs):
                self.assertNotIsInstance(self.decide(good, jobs={7: jobs}), tuple)
        for kept in ({}, {"artifacts": []}, {"artifacts": [{"name": documents.BUILD, "expired": True}]},
                     {"artifacts": [{"name": "other", "expired": False}]}, {"artifacts": [{"name": documents.BUILD}]}):
            with self.subTest(kept):
                self.assertNotIsInstance(self.decide(good, kept=kept), tuple)
        with unittest.mock.patch.object(documents.subprocess, "run", side_effect=subprocess.TimeoutExpired("gh", 60)):
            self.assertRaises(documents.Whole, documents.api, "x")

    def test_everything_but_a_push_of_dev_or_main_runs_whole(self):
        good = [self.run_of(self.base)]
        bot = {"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_ACTOR": documents.BOT, "GITHUB_TRIGGERING_ACTOR": documents.BOT}
        for environment in ({"GITHUB_EVENT_NAME": "pull_request"}, {"GITHUB_EVENT_NAME": "workflow_dispatch"},
                            {"GITHUB_EVENT_NAME": "schedule"}, {"GITHUB_REF": "refs/heads/wip/x"}, {"GITHUB_REF": "refs/tags/v1"},
                            {"GITHUB_SHA": self.base}, bot | {"GITHUB_TRIGGERING_ACTOR": "someone"}, bot | {"GITHUB_ACTOR": "someone"}):
            asked = []
            with self.subTest(environment):
                self.assertIsInstance(self.decide(good, asked=asked, **environment), str)
                self.assertEqual(asked, [])
        # The durations' own commit wakes no workflow: the run its workflow asks for is that push's.
        self.assertIsInstance(self.decide(good, **bot), tuple)
        for file in ("durations.yml", "rust-durations.yml"):
            self.assertIn("GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}", job(file, "write"))
            self.assertIn('"$gh" workflow run test.yml --ref dev', job(file, "write"))

    def test_a_shallow_history(self):
        shallow = self.root.parent / "shallow"
        subprocess.run(["git", "clone", "-q", "--depth", "1", self.root.as_uri(), str(shallow)], check=True, capture_output=True,
                       creationflags=NO_WINDOW)
        self.addCleanup(shutil.rmtree, shallow, True)
        self.assertEqual(self.decide([self.run_of(self.base)], root=shallow), "the history is shallow")

    def test_the_command_says_documents_only_with_the_build_in_hand(self):
        def main(decided, downloads=True, programs=documents.WORKSPACES) -> tuple:
            with tempfile.TemporaryDirectory(prefix="car-documents-") as folder:
                build, output, summary = (Path(folder) / name for name in ("build", "output", "summary"))

                def download(command, **_options):
                    self.assertEqual(command[:6], ["gh", "run", "download", "7", "-R", REPO])
                    if not downloads:
                        raise subprocess.CalledProcessError(1, command)
                    for workspace in programs:
                        write(build, workspace.removeprefix("src/") + "/target/release/x.exe", "")
                environment = {"GITHUB_REPOSITORY": REPO, "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(summary)}
                answer = {"side_effect": decided} if isinstance(decided, Exception) else {"return_value": decided}
                with unittest.mock.patch.object(documents, "decide", **answer), unittest.mock.patch.dict(os.environ, environment), \
                        unittest.mock.patch.object(documents.subprocess, "run", download), unittest.mock.patch("builtins.print", wraps=print) as said:
                    del said
                    self.assertEqual(documents.main(["--decide", "--build", str(build)]), 0)
                return output.read_text(encoding="utf-8") if output.exists() else "", summary.read_text(encoding="utf-8")
        short = (7, "a" * 40, ["README.md"])
        output, summary = main(short)
        self.assertEqual(output, "kind=documents\n")
        self.assertIn("Documents only", summary)
        for given in ((documents.Whole("why"),), (RuntimeError("anything"),), (short, False), (short, True, ()),
                      (short, True, documents.WORKSPACES[:1])):
            with self.subTest(given):
                output, summary = main(*given)
                self.assertEqual(output, "")
                self.assertIn("Whole run", summary)


class RunTests(unittest.TestCase):
    """test.yml: the whole run is what happens unless `decide` passed and said otherwise."""

    WHOLE, SHORT = ("rest", "tooling", "whole"), ("documents", "documents-rust", "short")

    def values(self, result, kind, **changed) -> dict:
        found = {"needs.decide.result": result, "needs.decide.outputs.kind": kind, "cancelled()": False}
        found.update({"needs.%s.result" % name: "success" for name in ("rust", "rest", "tooling", "documents", "documents-rust")})
        return found | changed

    def test_exactly_one_kind_runs(self):
        self.assertEqual(condition(job("test.yml", "rust")), "${{ !cancelled() }}")
        told = re.search(r"(?m)^      documents: (.+)$", job("test.yml", "rust")).group(1)
        for result in ("success", "failure", "cancelled", "skipped"):
            for kind in ("documents", "", None, "whole"):
                short = result == "success" and kind == "documents"
                values = self.values(result, kind)
                with self.subTest(result=result, kind=kind):
                    self.assertEqual(bool(conditions.evaluate(told, values)), short)
                    for names, runs in ((self.WHOLE, not short), (self.SHORT, short)):
                        for name in names:
                            block = job("test.yml", name)
                            self.assertIn("decide", re.search(r"(?m)^    needs: (.+)$", block).group(1))
                            self.assertEqual(bool(conditions.evaluate(condition(block), values)), runs, name)
                            self.assertFalse(conditions.evaluate(condition(block), values | {"cancelled()": True}), name)

    def test_the_word_of_a_kind_needs_every_job_of_it(self):
        for name, title, kind, needed in (("whole", "whole run", "", ("rust", "rest", "tooling")),
                                          ("short", "documents only", "documents", ("rust", "documents", "documents-rust"))):
            block = job("test.yml", name)
            self.assertIn("    name: %s\n" % title, block)
            self.assertEqual(re.findall(r"[a-z-]+", re.search(r"(?m)^    needs: (.+)$", block).group(1)), ["decide", *needed])
            for each in needed:
                for result in ("failure", "cancelled", "skipped"):
                    with self.subTest(name, needs=each, result=result):
                        self.assertFalse(conditions.evaluate(condition(block), self.values("success", kind, **{"needs.%s.result" % each: result})))
        self.assertEqual(documents.WHOLE_RUN, "whole run")

    def test_the_rust_call_of_a_short_run_is_its_package_job(self):
        source = (WORKFLOWS / "rust.yml").read_text(encoding="utf-8")
        for name in re.findall(r"(?m)^  ([a-z-]+):\s*$", source[source.index("\njobs:\n"):]):
            values = {"github.repository": REPO, "inputs.release": None, "inputs.reuse": None, "inputs.main_view": True,
                      "cancelled()": False, "inputs.documents": True}
            values.update({"needs.%s.result" % each: "success" for each in ("rust", "rust-tests", "rebuild", "package", "builds", "rust-build",
                                                                            "rust-core", "rust-proxy", "fast-check")})
            with self.subTest(name):
                self.assertEqual(bool(conditions.evaluate(condition(job("rust.yml", name)), values)), name == "package")
                self.assertEqual(bool(conditions.evaluate(condition(job("rust.yml", name)), values | {"inputs.documents": None})),
                                 name != "release-gate")
        # A release never asks for it.
        self.assertNotIn("documents:", job("release.yml", "rust"))

    def test_the_short_run_runs_every_part_on_both_trees_with_the_build_it_was_given(self):
        block = job("test.yml", "documents")
        self.assertEqual(re.search(r"(?m)^        run: \[(.+)\]$", block).group(1).split(", "), list(lanes.DOCUMENT_RUNS))
        self.assertIn("        tree: [dev, main]\n", block)
        self.assertIn("fail-fast: false", block)
        self.assertNotIn("continue-on-error", block)
        excluded = re.search(r"github\.ref == 'refs/heads/main' && '(.+?)' \|\| '(.+?)'\)", block)
        self.assertEqual(json.loads(excluded.group(1)), [{"tree": "main"}])
        self.assertEqual(json.loads(excluded.group(2)), [{"tree": "main", "run": run} for run in lanes.DOCUMENT_RUNS if run.startswith("advanced-")])
        self.assertIn('run: python tests/rustdiff/rust_lanes.py --documents "$env:RUN" -v --annotate ', block)
        self.assertLess(block.index("git rm -q --ignore-unmatch -- '*.ko.md'"), block.index("--documents"))
        self.assertLess(block.index("name: rust-release-build"), block.index("--documents"))
        self.assertIn("CODEX_AR_TREE: ${{ matrix.tree == 'main' && 'main' || '' }}", block)
        rust = job("test.yml", "documents-rust")
        self.assertEqual(rust.count("documents.py --crates"), 2)
        decide = job("test.yml", "decide")
        self.assertIn("fetch-depth: 0", decide)
        self.assertIn("documents.py --decide --build", decide)
        self.assertIn("          name: %s\n" % documents.BUILD, decide)
        self.assertIn("        if: steps.compare.outputs.kind == 'documents'\n", decide)
        self.assertIn("    permissions:\n      contents: read\n      actions: read\n", decide)
        self.assertNotIn("pull_request_target", (WORKFLOWS / "test.yml").read_text(encoding="utf-8"))


# gh's stand-in for the durations workflows' question: what `--jq` would print of the run's jobs.
GH = """#!/bin/bash
[[ "$*" == *"/actions/runs/7/jobs?per_page=100"* && "$*" == *'select(.name == "whole run")'* ]] || exit 9
[ "$ANSWER" = error ] && exit 1
echo "$ANSWER"
"""


@unittest.skipUnless(shutil.which("bash"), "needs bash")
class FollowersTests(unittest.TestCase):
    """What follows a run of `tests` tells the two kinds apart. The release's question is tests/test_release_reuse.py's."""

    def steps(self, file: str) -> dict:
        parts = re.split(r"(?m)^      - name: (.+)$", job(file, "measure"))
        return dict(zip(parts[1::2], parts[2::2]))

    def ask(self, script: str, answer: str, workflow: str) -> tuple:
        with tempfile.TemporaryDirectory(prefix="car-documents-") as folder:
            write(Path(folder), "gh", GH).chmod(0o755)
            write(Path(folder), "ask.sh", 'export PATH="$PWD:$PATH"\n' + script)
            environment = dict(os.environ, ANSWER=answer, RUN="7", WORKFLOW=workflow, GITHUB_REPOSITORY=REPO, GITHUB_OUTPUT="output")
            done = subprocess.run([shutil.which("bash"), "ask.sh"], cwd=folder, env=environment, capture_output=True, timeout=60,
                                  creationflags=NO_WINDOW)
            output = Path(folder) / "output"
            return done.returncode, output.read_text(encoding="utf-8").strip() if output.exists() else ""

    def test_seconds_come_from_a_whole_run_only(self):
        for file in ("durations.yml", "rust-durations.yml"):
            steps = self.steps(file)
            block = steps["Ask whether it was a whole run"]
            self.assertIn("        id: whole\n        if: steps.check.outputs.go == 'yes'\n", block)
            script = textwrap.dedent(block.split("        run: |\n", 1)[1])
            for answer, wanted in (("success", (0, "go=yes")), ("skipped", (0, "go=no")), ("", (0, "go=no")), ("failure", (0, "go=no")),
                                   ("success failure", (0, "go=no")), ("error", (1, ""))):
                with self.subTest(file, answer=answer):
                    self.assertEqual(self.ask(script, answer, "tests"), wanted)
            names = list(steps)
            for name in ("Read the run's seconds", "Set up Python", "Weigh a new deal"):
                self.assertIn("        if: steps.whole.outputs.go == 'yes'\n", steps[name], file)
                self.assertLess(names.index("Ask whether it was a whole run"), names.index(name))
        # The weekly Python lanes have no short run, and no such job.
        script = textwrap.dedent(self.steps("durations.yml")["Ask whether it was a whole run"].split("        run: |\n", 1)[1])
        self.assertEqual(self.ask(script, "error", "python lanes"), (0, "go=yes"))

    def test_a_short_run_keeps_nothing_they_would_read(self):
        kept = re.findall(r"(?m)^          name: (\S+)", job("test.yml", "documents"))
        self.assertEqual(kept, ["rust-release-build", "documents-outcomes-${{"])

    def test_the_korean_tree_follows_a_short_run_as_a_whole_one(self):
        source = (WORKFLOWS / "sync-ko.yml").read_text(encoding="utf-8")
        self.assertIn('run download "$RUN" -n %s ' % documents.BUILD, source)
        self.assertNotIn("whole run", source)


if __name__ == "__main__":
    unittest.main()
