"""Disk scans that include core source, including untracked files and the entry script.

The other source trees have their own scopes. Prune them before descending
so a core scan never walks Cargo build output or the advanced test fixtures.
"""
from pathlib import Path

NESTED = {"advanced", "gui", "rust", "setup"}
BUILD_OUTPUTS = {"advanced", "cache", "dist", "stage"}
SEPARATE = {"src": NESTED, "scripts": {"build"}, "build": BUILD_OUTPUTS}


def sources(root: Path, tree: str, pattern: str = "*"):
    if tree == "build" and (root / "scripts/build").is_dir():
        for source in ("scripts/build", "src/setup/window", "src/setup/python", "src/setup/rust"):
            yield from sources(root, source, pattern)
        return
    base = root / tree
    if not base.is_dir():
        raise FileNotFoundError(base)
    if tree not in SEPARATE:
        yield from base.rglob(pattern)
        return
    for directory, children, files in base.walk():
        if directory == base:
            children[:] = [name for name in children if name not in SEPARATE[tree]]
            if tree == "build":
                files = [name for name in files if not name.endswith((".exe", ".stamp", ".VersionInfo.cs"))]
        for name in children + files:
            path = directory / name
            if path.match(pattern):
                yield path
