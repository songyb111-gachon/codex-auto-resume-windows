"""Which push changed documents only, and what such a push runs instead of the whole of `tests`.

A push to dev or main that changes nothing but documents since the newest commit whose whole run was green runs, on that
run's own build of the Rust programs, every test module that reads a document. `test.yml`'s `decide` job asks here which
kind of run a push gets (`--decide`), and `rust_lanes.py --documents` and `--crates` take from here what the short one runs.

* `is_document`: the whole list of what counts as a document. Everything else makes the run a whole one.
* `readers`: the test modules that read one, found from their own text and from the helpers they load, never listed by hand.
* `Watch`: the check of that search. Every test worker of a whole run is watched (scripts/test_parts.py `work`), and the
  part fails when a module opened a document and the search had not found it. A module the search cannot see says so itself,
  with `READS_DOCUMENTS = True` at its top.

A tree without this file (an archive, an old tag) has no short run and nothing to watch.
"""
from __future__ import annotations

import argparse
import ast
import functools
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]
SUITES = ("tests", "src/advanced/tests")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

# --- what a document is ----------------------------------------------------------------------------------------------
RELEASES = "scripts/release.json"           # a document only where nothing but its digests changed (`digests_only`)
TABLES = ("scripts/ko_branch.json", "src/advanced/ko_branch.json",                        # the Korean twins' hashes
          "tests/data/durations.json", "tests/data/rust_durations.json")                  # how the parts are dealt


def is_document(path: str) -> bool:
    """Whether a repository path (with /) is a document. Pictures and the evidence the tests read are not."""
    return path.endswith(".md") or path in TABLES or path == RELEASES


def without_digests(text: str):
    """scripts/release.json with every digest taken out: what must be the same on both sides."""
    found = json.loads(text)
    for holder in (found, found.get("advanced") if isinstance(found.get("advanced"), dict) else {}):
        holder.pop("sha256", None)
    return found


def digests_only(before: str | None, after: str | None) -> bool:
    try:
        return without_digests(before) == without_digests(after)
    except (TypeError, ValueError, AttributeError):
        return False


# --- the modules that read one ---------------------------------------------------------------------------------------
# What a source says when it names a document: a file's own name, or the bare folder a path is put together from.
NAMES = re.compile(r"[\w)}*%]\.md\b|^\.md$|\bREADME\b|\bCHANGELOG\b|\brelease\.json|\bko_branch|\bdurations\.json"
                   r"|^docs[/\\]?$")
# And a list of the repository's files, whose reader then opens them all - but where it asks for the sources alone.
LISTS = "ls-files"
SOURCES = "src"
# Or the kinds of files it picks out of a folder, JSON among them: it then opens the tables and release.json in its way.
KIND = re.compile(r"\*?\.[a-z0-9]+$")
SCRIPT = re.compile(r"([A-Za-z_]\w*)\.py\b")
SAYS_SO = "READS_DOCUMENTS"


def _strings(tree) -> list:
    """Every string of a source but its docstrings."""
    prose = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)) and node.body:
            first = node.body[0]
            if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant):
                prose.add(id(first.value))
    return [node.value for node in ast.walk(tree)
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and id(node) not in prose]


def _imports(tree) -> set:
    found = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            found.update(alias.name.split(".")[-1] for alias in node.names)
        elif isinstance(node, ast.ImportFrom):
            found.add((node.module or "").split(".")[-1])
            found.update(alias.name for alias in node.names)
    return found


def _lists(tree) -> bool:
    """Whether a source asks git for the repository's files, more of them than the sources' (`ls-files -- src/gui`)."""
    listed, narrow = 0, 0
    for node in ast.walk(tree):
        if isinstance(node, (ast.List, ast.Tuple, ast.Call)):
            words = [each.value for each in (node.args if isinstance(node, ast.Call) else node.elts)
                     if isinstance(each, ast.Constant) and isinstance(each.value, str)]
            if LISTS in words:
                rest = [word for word in words[words.index(LISTS) + 1:] if not word.startswith("-")]
                narrow += bool(rest) and all(word.split("/")[0] == SOURCES for word in rest)
        elif isinstance(node, ast.Constant) and node.value == LISTS:
            listed += 1
    return listed > narrow


def _picks(tree) -> bool:
    """Whether a source picks files by several kinds, `.json` one of them (`path.suffix in (".py", ".json")`)."""
    for node in ast.walk(tree):
        if isinstance(node, (ast.List, ast.Tuple, ast.Set)):
            words = [each.value for each in node.elts if isinstance(each, ast.Constant) and isinstance(each.value, str)]
            kinds = {word.lstrip("*") for word in words if KIND.match(word)}
            if ".json" in kinds and len(kinds) == len(words) and kinds - {".json", ".jsonl"}:
                return True
    return False


@functools.lru_cache(maxsize=None)
def source(path: Path) -> tuple:
    """(whether the source names a document, whether it says so itself, the stems of the sources it loads) of a .py file."""
    tree = ast.parse(path.read_text(encoding="utf-8"))
    says = any(isinstance(node, ast.Assign) and any(isinstance(each, ast.Name) and each.id == SAYS_SO
                                                    for each in node.targets) for node in tree.body)
    strings = _strings(tree)
    loads = _imports(tree)
    for text in strings:
        loads.update(SCRIPT.findall(text))
    return says or _lists(tree) or _picks(tree) or any(NAMES.search(text) for text in strings), says, frozenset(loads)


@functools.lru_cache(maxsize=None)
def helpers(root: Path = ROOT) -> dict:
    """{stem: path} of the repository's own tools and test helpers that name a document, and of the tools that load one of
    them, however many lie between: a tool that asks another for the version has read scripts/release.json. A test helper
    counts by its own text alone: nearly all of them load the few every test has, whose documents they never ask for."""
    found, tools = {}, {}
    for folder in ("scripts", "tests", "src/advanced/tests"):
        for path in sorted((root / folder).rglob("*.py")):
            if not path.name.startswith("test_") and source(path)[0]:
                found.setdefault(path.stem, path)
            elif folder == "scripts":
                tools[path.stem] = path
    while more := {stem: path for stem, path in tools.items() if stem not in found and source(path)[2] & set(found)}:
        found.update(more)
    return found


@functools.lru_cache(maxsize=None)
def readers(root: Path = ROOT) -> frozenset:
    """Every test module that reads a document, `<suite>/<name>`: its own text names one, lists the tree or picks its JSON
    files, or it loads a helper, a tool or another test module that does, however many test modules lie between: one that
    installs through test_rust_install's stage reads what the stage packs."""
    modules = [(suite, path) for suite in SUITES for path in sorted((root / suite).glob("test_*.py"))]
    known, found = set(helpers(root)), set()
    while more := {each for each in modules if each not in found and (source(each[1])[0] or source(each[1])[2] & known)}:
        found |= more
        known |= {path.stem for _suite, path in more}
    return frozenset("%s/%s" % (suite, path.name) for suite, path in found)


# --- the Rust tests that read one -------------------------------------------------------------------------------------
WORKSPACES = ("src/rust", "src/advanced/rust")
RUST_NAMES = re.compile(r"\"[^\"\n]*(?:\.md|scripts/release\.json|ko_branch|durations\.json|\bdocs/?)\"")
# How a Rust test finds the repository at all: the folder cargo gives it, or a file taken in as it is compiled.
RUST_REACHES = re.compile(r"CARGO_MANIFEST_DIR|include_(?:str|bytes)!")


def rust_readers(root: Path = ROOT) -> list:
    """(workspace, crate, cargo's words) for every Rust source that names a document and reaches the repository: `--lib` for
    one of the crate's own sources, `--test NAME` for one of its test programs."""
    found = set()
    for workspace in WORKSPACES:
        for path in sorted((root / workspace / "crates").glob("*/**/*.rs")):
            text = "\n".join(line for line in path.read_text(encoding="utf-8").splitlines()
                             if not line.lstrip().startswith("//"))
            if not (RUST_NAMES.search(text) and RUST_REACHES.search(text)):
                continue
            crate, folder, *rest = path.relative_to(root / workspace / "crates").parts
            found.add((workspace, crate, "--lib" if folder == "src" else "--test %s" % rest[0].removesuffix(".rs")))
    return sorted(found)


# --- the check of the search -----------------------------------------------------------------------------------------
class Watch:
    """An audit hook over a test worker's opens: which of a suite's modules opened a document of this tree."""

    def __init__(self, suite: str, root: Path = ROOT):
        self.suite, self.root = suite, Path(root)
        self.prefix = os.path.normcase(str(self.root)) + os.sep
        self.folder = os.path.normcase(str(self.root / suite)) + os.sep
        self.opened = {}

    def audit(self, event, arguments) -> None:
        if event != "open" or not isinstance(arguments[0], (str, bytes)):
            return
        name = os.fsdecode(arguments[0]).lower()
        if not name.endswith((".md", ".json")):
            return
        path = os.path.normcase(os.path.abspath(name))
        if not path.startswith(self.prefix):
            return
        path = path[len(self.prefix):].replace(os.sep, "/")
        if path.startswith("build/") or not is_document(path):
            return
        module = self.module()
        if module:
            self.opened.setdefault("%s/%s.py" % (self.suite, module), set()).add(path)

    def module(self) -> str:
        """The test module at work: the outermost file of the suite on the stack, else the running test's or class's own."""
        found, running = "", ""
        frame = sys._getframe(2)
        while frame is not None:
            path = os.path.normcase(frame.f_code.co_filename)
            stem = os.path.basename(path)[:-3]
            if path.startswith(self.folder) and stem.startswith("test_") and os.sep not in path[len(self.folder):]:
                found = stem
            for owner in (type(frame.f_locals.get("self")), frame.f_locals.get("currentClass")):
                if isinstance(owner, type) and issubclass(owner, unittest.TestCase):
                    running = owner.__module__.split(".")[-1]
            frame = frame.f_back
        return found or (running if running.startswith("test_") else "")

    def unseen(self) -> list:
        """A line for every module that opened a document and is not one of `readers`."""
        if not self.opened:
            return []
        known = readers(self.root)
        return ["%s opened %s, and a push that changes only documents would not run it: tests/rustdiff/documents.py finds "
                "its readers by what their text names. Name the document there, or give the module a line `%s = True`"
                % (name, ", ".join(sorted(self.opened[name])), SAYS_SO)
                for name in sorted(self.opened) if name not in known]


def watch(suite: str) -> Watch:
    found = Watch(suite)
    sys.addaudithook(found.audit)
    return found


# --- which kind of run a push gets -----------------------------------------------------------------------------------
WHOLE_RUN = "whole run"                     # test.yml's job that passes only where every part of a whole run did
WORKFLOW = ".github/workflows/test.yml"
BUILD = "rust-release-build"                # the artifact the short run takes over from it
BRANCHES = ("dev", "main")                  # each is merged into the other, so a push of one may follow a run of the other
BOT = "github-actions[bot]"                 # durations.yml's push wakes no workflow: its dispatch is that push's own run
FILE_MODES = {"000000", "100644"}


class Whole(Exception):
    """Why a push gets the whole run."""


def git(root, *words) -> bytes:
    done = subprocess.run(["git", "-C", str(root), *words], capture_output=True, creationflags=NO_WINDOW)
    if done.returncode:
        raise Whole("git %s failed: %s" % (words[0], done.stderr.decode("utf-8", "replace").strip()[:200]))
    return done.stdout


def api(path: str):
    """GitHub's answer to a question that changes nothing."""
    try:
        return json.loads(subprocess.run(["gh", "api", path], capture_output=True, timeout=20, check=True,
                                         creationflags=NO_WINDOW).stdout)
    except (OSError, subprocess.SubprocessError, ValueError) as error:
        raise Whole("GitHub's answer cannot be read (%s)" % type(error).__name__)


def changed(root, base: str, head: str) -> list:
    """The paths that differ between two commits. Whole where any of them is not a document, a plain file on both sides."""
    words = git(root, "diff", "--raw", "--no-renames", "--no-abbrev", "-z", base, head).decode("utf-8", "surrogateescape")
    fields = words.split("\0")
    if fields.pop() or len(fields) % 2:
        raise Whole("git diff's answer cannot be read")
    found = []
    for told, path in zip(fields[::2], fields[1::2]):
        parts = told.split(" ")
        if len(parts) != 5 or not parts[0].startswith(":"):
            raise Whole("git diff's answer cannot be read")
        if parts[4] not in ("A", "M", "D") or {parts[0][1:], parts[1]} - FILE_MODES:
            raise Whole("%s is not a plain file changed in place" % path)
        if not is_document(path):
            raise Whole("%s is not a document" % path)
        if path == RELEASES and not (parts[4] == "M" and digests_only(
                *(git(root, "show", "%s:%s" % (each, path)).decode("utf-8", "replace") for each in (base, head)))):
            raise Whole("%s changed in more than its digests" % path)
        found.append(path)
    return found


# How many green runs are asked whether they were whole ones, nearest first. Each question takes a second or more, and two
# hundred of them outlasted the job (2026-12-31); past these the push runs everything.
LOOKS = 12
# And for how many seconds in all: GitHub slow to answer is a whole run too, never a job that ends with no test run.
ASKING = 60


def green_whole_runs(ask, repository: str) -> list:
    """(commit, run id) of every green run of `tests` on dev and main, a pull request's never. Whether each was a whole one
    is asked of the nearest first (`decide`)."""
    found = []
    for branch in BRANCHES:
        for run in ask("repos/%s/actions/workflows/test.yml/runs?branch=%s&status=success&per_page=100"
                       % (repository, branch))["workflow_runs"]:
            if (run["path"] == WORKFLOW and run["head_branch"] == branch and run["event"] in ("push", "workflow_dispatch")
                    and run["head_repository"]["full_name"] == repository and run["status"] == "completed"
                    and run["conclusion"] == "success" and re.fullmatch("[0-9a-f]{40}", run["head_sha"])):
                found.append((run["head_sha"], int(run["id"])))
    return found


def was_whole(ask, repository: str, run: int) -> bool:
    """Whether a green run ran everything: its marker job ran, once, and passed."""
    jobs = ask("repos/%s/actions/runs/%d/jobs?per_page=100" % (repository, run))
    return jobs["total_count"] <= 100 and [job["conclusion"] for job in jobs["jobs"]
                                           if job["name"] == WHOLE_RUN] == ["success"]


def decide(environment, ask=api, root=ROOT) -> tuple:
    """(the whole run this push is compared with, its commit, the documents that changed since). Whole, with the reason,
    for everything that is not a push of documents alone on top of a commit a whole run passed."""
    event, repository = environment.get("GITHUB_EVENT_NAME"), environment.get("GITHUB_REPOSITORY") or ""
    by_bot = event == "workflow_dispatch" and environment.get("GITHUB_ACTOR") == BOT == environment.get(
        "GITHUB_TRIGGERING_ACTOR")
    if event != "push" and not by_bot:
        raise Whole("a %s runs everything" % event)
    if environment.get("GITHUB_REF") not in ["refs/heads/" + branch for branch in BRANCHES]:
        raise Whole("only dev and main have a short run")
    if git(root, "rev-parse", "--is-shallow-repository").strip() != b"false":
        raise Whole("the history is shallow")
    head = git(root, "rev-parse", "HEAD").decode().strip()
    if head != environment.get("GITHUB_SHA"):
        raise Whole("the checkout is not the pushed commit")
    begun = time.monotonic()

    def asked(path):
        if time.monotonic() - begun > ASKING:
            raise Whole("GitHub has not answered everything in %d seconds" % ASKING)
        return ask(path)

    try:
        place = {commit: at for at, commit in enumerate(git(root, "rev-list", "--topo-order", head).decode().split())}
        behind = sorted((place[commit], -run, commit) for commit, run in green_whole_runs(asked, repository) if commit in place)
        for _, run, commit in behind[:LOOKS]:
            if was_whole(asked, repository, -run):
                break
        else:
            raise Whole("no commit before this one has a green whole run")
        paths = changed(root, commit, head)
        kept = asked("repos/%s/actions/runs/%d/artifacts?name=%s" % (repository, -run, BUILD))["artifacts"]
    except (KeyError, TypeError, ValueError, AttributeError) as error:
        raise Whole("GitHub's answer cannot be read (%s)" % type(error).__name__)
    if [each.get("expired") for each in kept if each.get("name") == BUILD] != [False]:
        raise Whole("the Rust build of run %d is no longer kept" % -run)
    return -run, commit, paths


def take_build(repository: str, run: int, folder: Path) -> None:
    """A run's Rust build, unpacked: both workspaces' programs, or the whole run."""
    try:
        subprocess.run(["gh", "run", "download", str(run), "-R", repository, "-n", BUILD, "-D", str(folder)], timeout=300,
                       check=True, capture_output=True, creationflags=NO_WINDOW)
    except (OSError, subprocess.SubprocessError) as error:
        raise Whole("the Rust build of run %d cannot be taken (%s)" % (run, type(error).__name__))
    for workspace in WORKSPACES:
        if not list((folder / workspace.removeprefix("src/") / "target" / "release").glob("*.exe")):
            raise Whole("the Rust build of run %d holds no program of %s" % (run, workspace))


def tell(path: str | None, text: str) -> None:
    if path:
        with open(path, "a", encoding="utf-8") as out:
            print(text, file=out)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--decide", action="store_true", help="test.yml's `decide` job: whole, or documents only")
    which.add_argument("--list", action="store_true", help="print what a documents-only run runs; run nothing")
    which.add_argument("--crates", action="store_true", help="run the Rust tests that read a document")
    parser.add_argument("--build", metavar="DIR", help="with --decide: where the build of the run compared with goes")
    args = parser.parse_args(argv)
    if args.decide and not args.build:
        parser.error("--decide takes the build it finds into --build DIR")
    if args.list:
        print("\n".join(sorted(readers()) + ["%s: cargo test -p %s %s" % each for each in rust_readers()]))
        return 0
    if args.crates:
        failed = 0
        for workspace, crate, words in rust_readers():
            print("%s: cargo test -p %s %s" % (workspace, crate, words), flush=True)
            # The streams by name: a child started with no console window does not get this one's otherwise.
            failed += bool(subprocess.run(["cargo", "test", "--locked", "-p", crate, *words.split()], cwd=str(ROOT / workspace),
                                          stdout=sys.stdout, stderr=sys.stderr, creationflags=NO_WINDOW).returncode)
        return 1 if failed else 0
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    try:
        run, commit, paths = decide(os.environ)
        take_build(os.environ["GITHUB_REPOSITORY"], run, Path(args.build))
    except Exception as reason:             # whatever went wrong, everything runs
        print("the whole run: %s" % reason)
        tell(summary, "Whole run: %s." % reason)
        return 0
    print("documents only, since %s (run %d): %s" % (commit, run, ", ".join(paths) or "nothing changed"))
    tell(summary, "Documents only: nothing but %d documents changed since %s, whose whole run %d was green. The tests that "
                  "read documents run on that run's Rust build." % (len(paths), commit[:9], run))
    tell(os.environ.get("GITHUB_OUTPUT"), "kind=documents")
    return 0


if __name__ == "__main__":
    sys.exit(main())
