"""Seat catjson: what car-words puts in front of a person, before and after a change to where its words live.

    python -X utf8 tests/rustdiff/words_table.py --write <table.json>
    python -X utf8 tests/rustdiff/words_table.py --compare <before.json> <after.json> [--added KEY ...]

`--write` runs car-words' example `words_table` (src/rust/crates/car-words/examples/words_table.rs): for each of the 22
locales every key's sentence as the core reads it (`text`), the Dashboard's strings in their order (`strings`, the
bridge's `strings`) and the self-check's unknown-label line (`label`). `--compare` prints, per locale, how many of each
are the same and every difference; the one difference it lets through is a key of `--added` that the after table's
strings carry and the before's did not, at any place, with the sentence the before table's `text` gave it. Exit 0 only
when nothing else differs. Run by hand around such a change (seat catjson's before/after); never by the lanes.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def write(path: str) -> int:
    done = subprocess.run(["cargo", "run", "-q", "-p", "car-words", "--example", "words_table", "--",
                           str(Path(path).resolve())], cwd=ROOT / "src" / "rust")
    return done.returncode


def compare(before_path: str, after_path: str, added: list[str]) -> int:
    before = json.loads(Path(before_path).read_text(encoding="utf-8"))
    after = json.loads(Path(after_path).read_text(encoding="utf-8"))
    status = 0 if list(before) == list(after) else 1
    if status:
        print("the locales differ: %s / %s" % (list(before), list(after)))
    for locale in before:
        was, now = before[locale], after.get(locale, {})
        found = []
        for key in sorted(set(was["text"]) | set(now.get("text", {}))):
            if was["text"].get(key) != now.get("text", {}).get(key):
                found.append("text %s: %r -> %r" % (key, was["text"].get(key), now.get("text", {}).get(key)))
        strings_was = [tuple(each) for each in was["strings"]]
        strings_now = [tuple(each) for each in now.get("strings", [])]
        let_through = [each for each in strings_now if each[0] in added and each[0] not in dict(strings_was)]
        for key, sentence in let_through:
            if sentence != was["text"].get(key):
                found.append("strings %s: %r, but the core read %r" % (key, sentence, was["text"].get(key)))
        if [each for each in strings_now if each not in let_through] != strings_was:
            found.append("strings: beside the added keys, not the before table's in its order")
        if was["label"] != now.get("label"):
            found.append("label: %r -> %r" % (was["label"], now.get("label")))
        print("%-6s text %d/%d same, strings %d before %d after (%d added: %s), label %d/%d same%s" % (
            locale, sum(1 for key in was["text"] if was["text"][key] == now.get("text", {}).get(key)), len(was["text"]),
            len(strings_was), len(strings_now), len(let_through), ", ".join(key for key, _ in let_through) or "-",
            sum(1 for key in was["label"] if was["label"][key] == now.get("label", {}).get(key)), len(was["label"]),
            "" if not found else " - DIFFERS"))
        for line in found:
            print("    " + line)
        status = status or (1 if found else 0)
    print("the same apart from the added keys" if status == 0 else "DIFFERENT")
    return status


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--write", metavar="TABLE")
    parser.add_argument("--compare", nargs=2, metavar=("BEFORE", "AFTER"))
    parser.add_argument("--added", nargs="*", default=[])
    args = parser.parse_args(argv)
    if args.write:
        return write(args.write)
    if args.compare:
        return compare(args.compare[0], args.compare[1], args.added)
    parser.error("--write or --compare")
    return 2


if __name__ == "__main__":
    sys.exit(main())
