"""Compare overlay_root's tracked placements across the three layouts."""
from __future__ import annotations

import argparse
import importlib.util
from pathlib import Path
import tempfile
from unittest.mock import patch

import source_layout_move as layout


def measure(root, work, identity):
    spec = importlib.util.spec_from_file_location("migration_overlay_shim", root / "tests/rustdiff/shim.py")
    shim = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(shim)
    names = set(layout.names(root))
    if (root / "tests/migration").is_dir():
        pending = layout.git(root, "ls-files", "--others", "--exclude-standard", "-z", "--", "tests/migration/")
        names.update(name for name in pending.decode("utf-8").split("\0") if name)
    data = "src/codex_auto_resume/data/codex_compat.json"
    assert data in names, "fixture's data file must be a repository file"
    with tempfile.TemporaryDirectory(prefix="overlay-", dir=work) as folder:
        scratch = Path(folder)
        substitute = scratch / "replacement.json"
        substitute.write_bytes(b'{"fixture": true}\n')
        for patched in ({}, {Path(data).name: substitute}):
            placed = {}
            original = shim._place

            def place(source, target):
                # The Windows sandbox denies CreateJunction. Preserve the
                # requested endpoints and exercise overlay_root's own walk,
                # real file placement, override and directory creation.
                if source.is_file() or source.is_dir():
                    placed[target.relative_to(scratch).parts[1:]] = source
                original(source, target)

            def junction(source, target):
                target.mkdir()

            with patch.object(shim, "_machine_folder", return_value=scratch), patch.object(shim, "_place", place), \
                    patch.object(shim, "_junction", junction):
                dest = shim.overlay_root(patched)
            locations = set()
            for name in sorted(names):
                parts = Path(name).parts
                for depth in range(len(parts), 0, -1):
                    source = placed.get(parts[:depth])
                    if source is None:
                        continue
                    if patched and name == data:
                        assert source == substitute and (dest / name).read_bytes() == substitute.read_bytes()
                    else:
                        assert source.joinpath(*parts[depth:]) == root / name, name
                    locations.add(identity(name))
                    break
                else:
                    raise AssertionError(f"{name}: no overlay placement")
            if not patched:
                normal = locations
            else:
                assert locations == normal, "the data override changed the repository inventory"
        return normal


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", required=True, type=Path)
    parser.add_argument("--current", required=True, type=Path)
    parser.add_argument("--rehearsed", required=True, type=Path)
    parser.add_argument("--scratch", required=True, type=Path)
    args = parser.parse_args()
    old = measure(args.before.resolve(), args.scratch, str)
    current = measure(args.current.resolve(), args.scratch, layout.old_path)
    after = measure(args.rehearsed.resolve(), args.scratch, layout.old_path)
    if current != after:
        raise AssertionError(f"build layout altered the overlay: missing={sorted(current - after)} "
                             f"added={sorted(after - current)}")
    if old - after:
        raise AssertionError(f"source layout dropped overlay placements: {sorted(old - after)}")
    print(f"OVERLAY: {len(old & after)} common tracked placements; "
          f"{len(old - after)} retired and {len(after - old)} added since the source move")
    print("RETIRED", sorted(old - after))
    print("ADDED", sorted(after - old))


if __name__ == "__main__":
    main()
