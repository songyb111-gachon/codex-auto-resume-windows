"""Copy the product's 22 catalogs into car-words, where Rust embeds them (`include_str!`).

    python -X utf8 tests/rustdiff/gen_catalogs.py --write | --check

The Rust workspace builds from an archive of `rust/` alone (the edition rebuild check), so the catalogs it speaks
are copies of this checkout's `src/codex_auto_resume/locales/` (LF; the Python catalogs are the canonical ones, the
words seat's text). They are the reference tag's catalogs except for `AMENDED`: the nine values the beta adds or
extends (NU13's "Worked here", NU11's "Send route", the Compatible meaning's one sentence). `--check` fails when a
copy is not the checkout's file, and when a checkout catalog differs from the tag's anywhere else - in a key, in a
value, in the order of the keys - so a catalog that moves past the amendment stays a finding. The words diff
(diffs_leaves_words.py) compares what Rust embeds with the tag's files; its only differences are these nine values,
named in intended.json (NU13-meaning-compatible).
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "rust" / "crates" / "car-words" / "locales"
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
# The keys the beta adds to every catalog, and the one it extends (NU11-13-DESIGN 1.8 and 3.4).
AMENDED = ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning", "compat.route",
           "compat.route.queue", "compat.route.app_server", "compat.route.meaning", "compat.meaning.COMPATIBLE")


def apart_from_amended(name: str, wanted: bytes, tagged: bytes) -> list[str]:
    """What differs between the checkout's catalog and the tag's beside AMENDED: nothing, when the catalog is the tag's
    with those nine values added or changed in place."""
    ours, theirs = json.loads(wanted.decode("utf-8")), json.loads(tagged.decode("utf-8"))
    found = ["%s lacks the amended key %s" % (name, key) for key in AMENDED if key not in ours]
    kept = {key: value for key, value in ours.items() if key not in AMENDED}
    old = {key: value for key, value in theirs.items() if key not in AMENDED}
    if kept != old or list(kept) != list(old):
        found.append("%s differs from the tag's beside the amended keys (%d values, %d only here, %d only there)" % (
            name, sum(1 for key in kept if key in old and kept[key] != old[key]),
            sum(1 for key in kept if key not in old), sum(1 for key in old if key not in kept)))
    return found


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    sys.path[:] = [entry for entry in sys.path if Path(entry or ".").resolve() != Path(__file__).resolve().parent]
    sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
    import released
    from rustdiff import reference
    source = released.package(reference.TAG) / "codex_auto_resume" / "locales"
    status = 0
    for each in sorted(source.glob("*.json")):
        ours = LOCALES / each.name
        if not ours.is_file():
            print("%s is not in this checkout's locales" % each.name)
            status = 1
            continue
        wanted = ours.read_bytes().replace(b"\r\n", b"\n")
        path = TARGET / each.name
        if args.write:
            TARGET.mkdir(parents=True, exist_ok=True)
            path.write_bytes(wanted)
        elif not path.is_file() or path.read_bytes() != wanted:
            print("%s differs from this checkout's %s: run gen_catalogs.py --write" % (path.relative_to(ROOT),
                                                                                       ours.relative_to(ROOT)))
            status = 1
        for line in apart_from_amended(each.name, wanted, each.read_bytes().replace(b"\r\n", b"\n")):
            print(line)
            status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
