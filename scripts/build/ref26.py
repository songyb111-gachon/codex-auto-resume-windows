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
TREES = ("src/codex_auto_resume", "advanced/src/codex_auto_resume_advanced", ".codex-plugin/plugin.json")


def _git(*args):
    # The edition audit exports HEAD without Git metadata. Use its invoking checkout.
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
                yield from _files(entry.path)
            else:
                yield Path(entry.path)


def file_names(folder):
    """A bounded inventory without a stat per file on Windows, also used for the reviewed copy."""
    if folder.is_symlink() or folder.is_junction():
        raise RuntimeError(f"Unexpected link at the {TAG} reference root.")
    names = []
    for path in _files(folder):
        if len(names) >= 447:  # both packages plus the plugin manifest
            raise RuntimeError(f"Unexpected files in the {TAG} reference.")
        names.append(path.relative_to(folder).as_posix())
    return sorted(names)


def _verify(folder):
    """Bind both the sorted relative names and each file's exact bytes."""
    digest = hashlib.sha256()
    for name in file_names(folder):
        with (folder / name).open("rb") as stream:
            digest.update(name.encode() + b"\0" + hashlib.file_digest(stream, "sha256").digest())
    if digest.hexdigest() != DIGEST:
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
    if revision.returncode or revision.stdout.strip() != COMMIT.encode():
        raise MissingTag(f"{TAG} is missing or moved in this checkout, which needs the published tag.")
    folder = cache / COMMIT
    if not folder.exists():
        cache.mkdir(parents=True, exist_ok=True)
        with _publisher(cache / "publish.lock"):
            if not folder.exists():
                with tempfile.TemporaryDirectory(dir=cache) as stage:
                    tree = Path(stage) / "tree"
                    try:
                        with tarfile.open(fileobj=io.BytesIO(_archive())) as archive:
                            archive.extractall(tree, filter="data")
                    except tarfile.TarError as exc:
                        raise RuntimeError(f"The {TAG} archive is incomplete.") from exc
                    _verify(tree)
                    tree.rename(folder)
                    return folder
    _verify(folder)
    return folder


@lru_cache(maxsize=1)
def _checked() -> Path:
    try:
        return materialize(Path(tempfile.gettempdir()) / "car-reference")
    except MissingTag as error:
        raise SystemExit(str(error)) from None


def published() -> Path:
    """Verify once per process, and again if a long run outlives its temp folder."""
    sys.dont_write_bytecode = True
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    folder = _checked()
    if not folder.is_dir():
        _checked.cache_clear()
        folder = _checked()
    return folder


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


def reference_path():
    """Replace the lane's logical source roots for this worker and inherited children."""
    paths = activate(os.environ.get("CODEX_AR_EDITION") == "advanced")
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
