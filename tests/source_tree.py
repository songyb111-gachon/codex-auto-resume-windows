"""Source scopes for tests that scan files on disk, including untracked sources.

The core scope includes the Python entry script. The advanced edition, GUI,
Rust workspace and setup sources are separate scopes. Pruning them at the
root keeps core scans out of compiler output and advanced test fixtures.
"""
from pathlib import Path

NESTED = {"advanced", "gui", "rust", "setup"}
BUILD_OUTPUTS = {"advanced", "cache", "dist", "stage"}
BUILD_SOURCES = ("scripts/build", "src/setup/window", "src/setup/python", "src/setup/rust")
SEPARATE = {"src": NESTED, "scripts": {"build"}, "build": BUILD_OUTPUTS}


def sources(root: Path, tree: str, pattern: str = "*"):
    """Yield matching paths in a source scope. The build scope includes the installer sources."""
    if tree == "build" and (root / "scripts/build").is_dir():
        for source in BUILD_SOURCES:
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
