"""One CI job's compiled-window cache (CI-SPEED-PLAN S1): the window compiled once for each distinct set of inputs.

About 110 test modules under tests/ and 49 under src/advanced/tests/ (through src/advanced/tests/pagecase.py) compile the window
with the in-box csc themselves, each its own copy of compile_window, so one part of a lane started csc for the same
window again and again (4 s a compile on a 22-thread PC, more on a 4-vCPU runner). Those files are v0.6.26's own and
held to the tag (tests/test_tag_amendments.py), so none of them changes: scripts/test_parts.py, which runs every CI
part, names a cache folder for the job (CAR_GUI_CACHE, a temporary folder it deletes at its end) and each worker it
starts installs Cache.run below in place of subprocess.run. A module run alone (`python -m unittest`, gui_lock.sh)
compiles as it always did.

Only a compile of the window is served from the cache: csc started as a list whose first item is the in-box csc.exe,
naming every source of src/gui/window.sources (guiscan.sources()) as the tests spell them, exactly one /out: and nothing
else it would write or read at random (/doc, /pdb, /debug, /refout, /errorlog, /deterministic, /recurse, @response
files, wildcards). Anything else - the host built twice to prove two raw builds differ (test_reproducible), Setup.exe
(make_setup), a probe's own program, make_gui.ps1 through PowerShell - goes to csc as before.

The key is sha-256 of: csc.exe's path, size and mtime; the working directory and LIB; every argument as given but the
/out: folder (the file name stays: it is the assembly's name); the bytes of every file an argument names (each source,
the manifest, the icon, a resource); and how the caller takes the output (capture, text, encoding), so a hit hands back
the same CompletedProcess the compile gave. Only a compile that succeeded is kept. A hit copies the kept exe to the
caller's /out: path, so nothing a module does to its copy reaches another. Each kept compile is a folder named by its
key in the job's folder, the exe and a record of what csc printed, so the part's next worker (src/advanced/tests after
tests/) is served what the first compiled; nothing is kept across jobs (never actions/cache): every exe a job runs was
compiled from that job's own tree.

A Cache's `counts` say what it did: `compiled` (csc started for a window compile, a miss), `served` (a copy from the
cache) and `passed` (a csc start that was not a window compile). compiled + served is how many window compiles there
were without it; the part runner prints the three at each worker's end.
"""
from __future__ import annotations

import hashlib
import os
from pathlib import Path
import pickle
import shutil
import subprocess
import threading

ENVIRONMENT = "CAR_GUI_CACHE"
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
# What csc writes beside /out:, or reads from somewhere the key cannot see: such a compile is never served.
REFUSED = ("/doc", "/pdb", "/debug", "/refout", "/errorlog", "/deterministic", "/recurse", "/keycontainer",
           "-doc", "-pdb", "-debug", "-refout", "-errorlog", "-deterministic", "-recurse", "-keycontainer")
# Arguments whose value may name an input file (the part before a comma: /resource:file,name).
FILE_SWITCHES = ("/win32manifest:", "/win32icon:", "/win32res:", "/resource:", "/res:", "/linkresource:",
                 "/linkres:", "/reference:", "/r:", "/addmodule:", "/keyfile:", "/appconfig:", "/ruleset:")
# How a caller takes csc's output: the keyword arguments that change the CompletedProcess it is handed.
OUTPUT_KEYS = ("capture_output", "stdout", "stderr", "text", "universal_newlines", "encoding", "errors")

RECORD = "record.pickle"     # beside each kept exe: its name and what csc printed


def _window_sources() -> frozenset:
    import guiscan
    return frozenset(str(path) for path in guiscan.sources())


def _is_csc(first) -> bool:
    try:
        text = os.fspath(first)
    except TypeError:
        return False
    if not isinstance(text, str) or not text.lower().endswith("csc.exe"):
        return False
    return os.path.normcase(os.path.abspath(text)) == os.path.normcase(str(CSC))


def _file_part(argument: str) -> str | None:
    lower = argument.lower()
    for switch in FILE_SWITCHES:
        if lower.startswith(switch):
            return argument[len(switch):].split(",", 1)[0]
    if argument.startswith(("/", "-")):
        return None
    return argument


def key_of(argv: list, kwargs: dict, sources: frozenset | None = None) -> tuple[str, str] | None:
    """(the cache key, the /out: path) of a window compile, or None when this call is not one the cache may serve."""
    if kwargs.get("shell") or kwargs.get("input") is not None or kwargs.get("stdin") not in (None, subprocess.DEVNULL):
        return None
    if any(kwargs.get(name) not in (None, subprocess.PIPE, subprocess.STDOUT, subprocess.DEVNULL)
           for name in ("stdout", "stderr")):
        return None                         # a file it writes to: a hit could not write it again
    arguments = [os.fspath(item) for item in argv[1:]]
    if not all(isinstance(item, str) for item in arguments):
        return None
    outs = [item for item in arguments if item.lower().startswith(("/out:", "-out:"))]
    if len(outs) != 1:
        return None
    if any(item.lower().startswith(REFUSED) or item.startswith("@") or "*" in item or "?" in item
           for item in arguments):
        return None
    sources = _window_sources() if sources is None else sources
    if not sources or not sources <= set(arguments):
        return None
    out = outs[0][5:]
    cwd = os.fspath(kwargs.get("cwd") or os.getcwd())
    env = kwargs.get("env") or os.environ
    digest = hashlib.sha256()
    stat = CSC.stat()

    def put(*parts) -> None:
        for part in parts:
            data = part if isinstance(part, bytes) else repr(part).encode("utf-8")
            digest.update(len(data).to_bytes(8, "little") + data)

    put(str(CSC), stat.st_size, stat.st_mtime_ns, cwd, env.get("LIB"))
    put(tuple((name, repr(kwargs.get(name))) for name in OUTPUT_KEYS))
    for item in arguments:
        if item is outs[0]:
            put("/out:", os.path.basename(out))
            continue
        put(item)
        part = _file_part(item)
        if part:
            path = Path(cwd, part)
            if path.is_file():
                put(path.read_bytes())
    return digest.hexdigest(), out


class Cache:
    """The cache in one folder, in front of `real_run` (subprocess.run). `run` is what install() puts in its place."""

    def __init__(self, folder: str | os.PathLike, real_run=None):
        self.folder = Path(folder)
        self.folder.mkdir(parents=True, exist_ok=True)
        self.real_run = real_run or subprocess.run
        self.counts = {"compiled": 0, "served": 0, "passed": 0}
        self._lock = threading.Lock()

    def _count(self, name: str) -> None:
        with self._lock:
            self.counts[name] += 1

    def run(self, *popenargs, **kwargs):
        """subprocess.run, with a window compile served from the cache (see the module's docstring)."""
        argv = popenargs[0] if popenargs else kwargs.get("args")
        if not isinstance(argv, (list, tuple)) or not argv or not _is_csc(argv[0]):
            return self.real_run(*popenargs, **kwargs)
        try:
            found = key_of(list(argv), kwargs)
        except (OSError, ImportError, ValueError):
            found = None
        if found is None:
            self._count("passed")
            return self.real_run(*popenargs, **kwargs)
        key, out = found
        target = Path(kwargs.get("cwd") or os.getcwd(), out)
        kept = self.kept(key, target.name)
        if kept is not None and target.parent.is_dir():
            shutil.copyfile(kept[0], target)
            self._count("served")
            return subprocess.CompletedProcess(list(argv), 0, kept[1], kept[2])
        self._count("compiled")
        done = self.real_run(*popenargs, **kwargs)
        if done.returncode == 0 and target.is_file():
            self.keep(key, target, done.stdout, done.stderr)
        return done

    def kept(self, key: str, name: str):
        """(the kept exe, stdout, stderr) of a compile this job made, or None. The record is written after the exe, so
        a record that is there names a whole file; the job's next worker (the part's next suite) finds it too."""
        folder = self.folder / key
        try:
            record = pickle.loads((folder / RECORD).read_bytes())
        except (OSError, ValueError, EOFError, pickle.UnpicklingError):
            return None
        stored = folder / name
        if record.get("name") != name or not stored.is_file():
            return None
        return str(stored), record.get("stdout"), record.get("stderr")

    def keep(self, key: str, target: Path, stdout, stderr) -> None:
        folder = self.folder / key
        folder.mkdir(parents=True, exist_ok=True)
        mine = ".%d-%d" % (os.getpid(), threading.get_ident())
        partial = folder / (target.name + mine)
        shutil.copyfile(target, partial)
        os.replace(partial, folder / target.name)
        record = folder / (RECORD + mine)
        record.write_bytes(pickle.dumps({"name": target.name, "stdout": stdout, "stderr": stderr}))
        os.replace(record, folder / RECORD)

    def said(self) -> str:
        return "window compiles: %d compiled, %d from this job's cache, %d other csc starts" % (
            self.counts["compiled"], self.counts["served"], self.counts["passed"])


installed: Cache | None = None


def install(folder: str | os.PathLike) -> Cache | None:
    """subprocess.run becomes the cache's run, in `folder` (made when missing): the Cache, or None without csc."""
    global installed
    if installed is None and CSC.is_file():
        installed = Cache(folder, subprocess.run)
        subprocess.run = installed.run
    return installed
