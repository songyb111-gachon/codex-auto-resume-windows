"""Offline, immutable input for tools that still run the published Python."""
from __future__ import annotations

from contextlib import contextmanager
from functools import lru_cache
import hashlib
import importlib.util
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
TAG = "v0.6.26"
COMMIT = "29115e6e646191b1c25336c7db60a44309ee4139"
DIGEST = "5f87ce261e2d6c85d841d33574743c61be2453e8a11f8206fae3789795dfc53d"
STANDARD_DIGEST = "1e452b80386fc8f9aacc5f68dc9626efcab16f12a66b22b941e158b57559d348"
MEMBERS = 447  # Both packages and the plugin manifest.
TREES = ("src/codex_auto_resume", "advanced/src/codex_auto_resume_advanced", ".codex-plugin/plugin.json")


def _git(*args):
    repository = os.environ.get("CAR_REF26_REPOSITORY", str(ROOT))
    return subprocess.run(["git", "--no-replace-objects", "-C", repository, *args],
                          env=dict(os.environ, GIT_NO_LAZY_FETCH="1"), capture_output=True, timeout=120,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))


def _archive():
    result = _git("archive", "--format=tar", COMMIT, "--", *TREES)
    if result.returncode:
        raise RuntimeError(f"{TAG} could not be archived from this checkout.")
    return result.stdout


def _files(folder):
    # DirEntry carries the Windows directory listing. Avoid three more stats per file.
    with os.scandir(folder) as entries:
        for entry in entries:
            if entry.is_symlink() or entry.is_junction():
                raise RuntimeError(f"Unexpected link in the {TAG} reference.")
            if entry.is_dir():
                if entry.name != "__pycache__":
                    yield from _files(entry.path)
            else:
                yield entry


def _unexpected(names):
    """Only a failed check needs to open the archive to identify an extra member."""
    with tarfile.open(fileobj=io.BytesIO(_archive())) as archive:
        expected = {member.name for member in archive if member.isfile()}
    for name in names:
        if name not in expected:
            raise RuntimeError(f"Unexpected file in the {TAG} reference: {name}")


def _inventory(folder):
    """A bounded inventory without a stat per file on Windows, also used for the reviewed copy."""
    if folder.is_symlink() or folder.is_junction():
        raise RuntimeError(f"Unexpected link at the {TAG} reference root.")
    names = {}
    for entry in _files(folder):
        if len(names) >= MEMBERS:
            _unexpected([*names, Path(entry.path).relative_to(folder).as_posix()])
            raise RuntimeError(f"Too many files in the {TAG} reference.")
        info = entry.stat(follow_symlinks=False)
        names[Path(entry.path).relative_to(folder).as_posix()] = (info.st_size, info.st_mtime_ns, info.st_ctime_ns)
    return names


def file_names(folder):
    return sorted(_inventory(folder))


def _verify(folder, expected=DIGEST):
    """Bind both the sorted relative names and each file's exact bytes."""
    digest = hashlib.sha256()
    names = file_names(folder)
    for name in names:
        with (folder / name).open("rb") as stream:
            digest.update(name.encode() + b"\0" + hashlib.file_digest(stream, "sha256").digest())
    if digest.hexdigest() != expected:
        if expected == DIGEST:  # A standard rebuild has no repository to ask.
            _unexpected(names)
        raise RuntimeError(f"The {TAG} reference in {folder} failed its digest check.")


@contextmanager
def _publisher(path):
    """One cold writer. Closing the file releases the lock even on a crash."""
    with path.open("a+b") as lock:
        if os.name == "nt":
            import msvcrt
            acquire = lambda: msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            acquire = lambda: fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        deadline = time.monotonic() + 180
        while True:
            try:
                acquire()
                break
            except OSError:
                if time.monotonic() >= deadline:
                    raise TimeoutError(f"Timed out waiting for the {TAG} reference.")
                time.sleep(0.25)
        yield


class MissingTag(RuntimeError):
    """There is no local copy of the published release under this name."""


def materialize(cache: Path) -> Path:
    revision = _git("rev-parse", "--verify", "--quiet", f"refs/tags/{TAG}^{{commit}}")
    if revision.returncode:
        raise MissingTag("v0.6.26 is missing from this checkout, so run git fetch origin tag v0.6.26")
    if revision.stdout.strip() != COMMIT.encode():
        raise RuntimeError(f"{TAG} has moved from the published commit.")
    folder = cache / COMMIT
    if folder.exists() and len(file_names(folder)) == MEMBERS:
        _verify(folder)
        return folder
    cache.mkdir(parents=True, exist_ok=True)
    with _publisher(cache / "publish.lock"):
        if folder.exists() and len(file_names(folder)) == MEMBERS:
            _verify(folder)
            return folder
        with tempfile.TemporaryDirectory(dir=cache) as stage:
            tree = Path(stage) / "tree"
            try:
                with tarfile.open(fileobj=io.BytesIO(_archive())) as archive:
                    archive.extractall(tree, filter="data")
            except tarfile.TarError as exc:
                raise RuntimeError(f"The {TAG} archive is incomplete.") from exc
            _verify(tree)
            if not folder.exists():
                tree.rename(folder)
            else:
                # A sweep may remove members. Never overwrite a surviving member.
                present = set(file_names(folder))
                complete = set(file_names(tree))
                if not present <= complete:
                    _unexpected(sorted(present - complete))
                if any((tree / name).read_bytes() != (folder / name).read_bytes()
                                                  for name in present):
                    raise RuntimeError(f"The {TAG} reference in {folder} failed its digest check.")
                for name in complete - present:
                    target = folder / name
                    target.parent.mkdir(parents=True, exist_ok=True)
                    (tree / name).rename(target)
                _verify(folder)
    return folder


@lru_cache(maxsize=1)
def _checked(standard):
    if standard:
        folder = Path(standard)
        _verify(folder, STANDARD_DIGEST)
    else:
        folder = materialize(Path(tempfile.gettempdir()).resolve() / "car-reference")
    return folder, _inventory(folder)


def published(*, optional=False) -> Path:
    """Recheck the digest when the verified inventory changes during a long run."""
    sys.dont_write_bytecode = True
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    standard = os.environ.get("CAR_REF26_STANDARD")
    try:
        folder, verified = _checked(standard)
        current = _inventory(folder) if folder.is_dir() else None
        if current != verified:
            if current and standard:
                for name in current:
                    if name not in verified:
                        raise RuntimeError(f"Unexpected file in the {TAG} reference: {name}")
            _checked.cache_clear()
            folder, _ = _checked(standard)
        return folder
    except MissingTag as error:
        if optional and not os.environ.get("CI"):
            import unittest
            raise unittest.SkipTest(str(error)) from None
        raise SystemExit(str(error)) from None


def roots(advanced=False):
    """Preserve the edition boundary, including for children and isolated Python."""
    folder = published()
    paths = [folder / "src"]
    if advanced:
        paths.append(folder / "advanced/src")
    return paths


def activate(advanced=False):
    """Select the tag before discovery. Some old tests insert src again at import time."""
    paths = roots(advanced)
    selected = list(map(str, paths))
    sys.path[:] = selected + [p for p in sys.path if p not in selected]
    for path in paths:
        name = "codex_auto_resume" if path == paths[0] else "codex_auto_resume_advanced"
        package = __import__(name)
        if Path(package.__file__).parent != path / name:
            raise RuntimeError(f"{name} was already imported outside the {TAG} reference.")
    return paths


def with_python(names, *, standard=False, advanced=False):
    """Replace the two logical Python inventories while keeping today's other inputs."""
    result = set(names)
    if standard or advanced:
        tree = published()
        for include, base, prefix in (
                (standard, tree / "src", "src/codex_auto_resume/"),
                (advanced, tree / "advanced/src", "src/advanced/src/")):
            if include:
                result = {n for n in result if not (n.startswith(prefix) and n.endswith(".py"))}
                result.update(logical(p, tree=tree).relative_to(ROOT).as_posix() for p in base.rglob("*.py"))
    return sorted(result)


def logical(path, *, tree=None):
    """Repository spelling for reports that include verified Python and current files."""
    if path.is_relative_to(ROOT) and tree is None and COMMIT not in path.parts:
        return path
    tree = tree or published()
    if path.is_relative_to(tree / "advanced/src"):
        return ROOT / "src" / path.relative_to(tree)
    if path.is_relative_to(tree / "src"):
        return ROOT / path.relative_to(tree)
    return path


def source(path, *, tree=None):
    """Resolve a checkout source path, retaining today's scripts, data and entry point."""
    path = Path(path)
    if not path.is_absolute():
        path = ROOT / path
    if path.is_relative_to(ROOT / "src/codex_auto_resume"):
        return (tree or published()) / path.relative_to(ROOT)
    if path.is_relative_to(ROOT / "src/advanced/src"):
        return (tree or published()) / "advanced" / path.relative_to(ROOT / "src/advanced")
    return path


def reference_path(*, preload=True):
    """Replace the lane's logical source roots for this worker and inherited children."""
    advanced = os.environ.get("CODEX_AR_EDITION") == "advanced"
    paths = (activate if preload else roots)(advanced)
    if not preload:
        sys.path[:0] = list(map(str, paths))
    inherited = os.environ.get("PYTHONPATH", "").split(os.pathsep)
    old = {ROOT / "src", ROOT / "src/advanced/src", *paths}
    others = [path for path in inherited if path and Path(path).resolve() not in old]
    os.environ["PYTHONPATH"] = os.pathsep.join([*map(str, paths), *others])


@contextmanager
def tool_imports(advanced=False):
    """A standalone tool owns its interpreter. An imported tool must leave its caller's packages alone."""
    current = importlib.util.find_spec("codex_auto_resume")
    if not advanced and current and current.origin and Path(current.origin).is_relative_to(published()):
        yield
        return
    if current is None:
        activate(advanced)
        yield
        return

    # Import-time only. The older test lanes can load these scripts in either order with their own package.
    def product_names():
        return [key for key in sys.modules if key.partition(".")[0] in
                ("codex_auto_resume", "codex_auto_resume_advanced")]

    previous = {key: sys.modules.pop(key) for key in product_names()}
    search = sys.path[:]
    try:
        activate(advanced)
        yield
    finally:
        sys.path[:] = search
        for key in product_names():
            del sys.modules[key]
        sys.modules.update(previous)
