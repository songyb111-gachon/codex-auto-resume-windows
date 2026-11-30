"""The intended differences' own rails (seat audit0, intended.py): the shape of intended.json, and the four verdicts.

* IntendedShape  - every entry has its keys; no id twice; its source text is the owner's word (found in AUDIT-v0628.md
                   under "Intended differences the owner accepted", or a DECISIONS.md heading); its family is a diff
                   module of this folder and its test a method of that module; every case states both sides' results,
                   and they differ.
* IntendedVerdicts - EQUAL, INTENDED, DIFFER (no entry, a drift, a moved reference) and STALE, on entries made here.

The plans folder (AUDIT-v0628.md, DECISIONS.md) is outside the repository: CODEX_AR_PLANS, else
<worktree>/../plans/v0627-rust. On CI, where it is not checked out, the source check is skipped and says so; anywhere
else a missing folder fails. Run by run.py; never by the lanes' discovery.
"""
from __future__ import annotations

import importlib
import os
from pathlib import Path
import unittest

from rustdiff import intended
from rustdiff.diffs import RECORD

ROOT = Path(__file__).resolve().parents[2]
ACCEPTED = "## Intended differences the owner accepted"


def plans() -> Path:
    named = os.environ.get("CODEX_AR_PLANS")
    return Path(named) if named else ROOT.parent / "plans" / "v0627-rust"


def problems(entries, folder: Path | None) -> list[str]:
    """What is wrong with `entries` (intended.json's list); `folder` None skips the source texts' check."""
    found = []
    if not isinstance(entries, list):
        return ["intended.json is not a list"]
    texts = {}
    if folder is not None:
        for name in intended.SOURCES:
            texts[name] = (folder / name).read_text(encoding="utf-8")
    seen = set()
    for index, entry in enumerate(entries):
        where = "entry %d" % index
        if not isinstance(entry, dict) or set(entry) != intended.KEYS:
            found.append("%s: keys are not %s" % (where, sorted(intended.KEYS)))
            continue
        where = "entry %r" % entry["id"]
        if not isinstance(entry["id"], str) or not entry["id"]:
            found.append("%s: no id" % where)
        elif entry["id"] in seen:
            found.append("%s: the id is there twice" % where)
        seen.add(entry["id"])
        source = entry["source"]
        if (not isinstance(source, dict) or set(source) != {"file", "text"} or source.get("file") not in intended.SOURCES
                or not isinstance(source.get("text"), str) or not source["text"].strip()):
            found.append("%s: no source (file one of %s and the owner's words)" % (where, ", ".join(intended.SOURCES)))
        elif folder is not None:
            text = texts[source["file"]]
            if source["file"] == "AUDIT-v0628.md":
                accepted = text.split(ACCEPTED, 1)
                if len(accepted) != 2 or source["text"] not in accepted[1]:
                    found.append("%s: its text is not under AUDIT-v0628.md's %r" % (where, ACCEPTED[3:]))
            elif source["text"] not in {line.lstrip("#").strip() for line in text.splitlines() if line.startswith("#")}:
                found.append("%s: its text is not a DECISIONS.md heading" % where)
        if not isinstance(entry["summary"], str) or not entry["summary"].strip():
            found.append("%s: no summary" % where)
        family, test = entry["family"], entry["test"]
        if not isinstance(family, str) or not (intended.HERE / (family + ".py")).is_file():
            found.append("%s: no diff family %r" % (where, family))
        else:
            module = importlib.import_module("rustdiff." + family)
            parts = test.split(".") if isinstance(test, str) else []
            owner = getattr(module, parts[0], None) if len(parts) == 2 else None
            if owner is None or not callable(getattr(owner, parts[1], None)):
                found.append("%s: %s has no test %r" % (where, family, test))
        cases = entry["cases"]
        if not isinstance(cases, dict) or not cases:
            found.append("%s: no case" % where)
            continue
        for case, sides in cases.items():
            if not isinstance(sides, dict) or set(sides) != {"reference", "rust"}:
                found.append("%s: case %r does not state the reference's and Rust's result" % (where, case))
            elif intended._json(sides["reference"]) == intended._json(sides["rust"]):
                found.append("%s: case %r allows no difference" % (where, case))
    return found


class IntendedShape(unittest.TestCase):
    def test_the_file(self):
        folder = plans()
        if not folder.is_dir():
            if os.environ.get("GITHUB_ACTIONS"):
                self.skipTest("the plans folder is not checked out on CI: the source texts are checked on the PC")
            self.fail("no plans folder at %s (CODEX_AR_PLANS names another)" % folder)
        entries = intended.load()
        self.assertEqual(problems(entries, folder), [])
        RECORD.append("intended differences: %d entries, each resting on the owner's word" % len(entries))


ENTRY = {"id": "X1", "source": {"file": "DECISIONS.md", "text": "x"}, "family": "diffs_intended",
         "test": "IntendedVerdicts.test_verdicts", "cases": {"one": {"reference": 2, "rust": 1}}, "summary": "s"}


class IntendedVerdicts(unittest.TestCase):
    def test_verdicts(self):
        verdict = intended.verdict
        self.assertEqual(verdict(None, "one", 1, 1)[0], "EQUAL")
        self.assertEqual(verdict(None, "one", 2, 1)[0], "DIFFER")              # an entry removed
        self.assertEqual(verdict(ENTRY, "one", 2, 1), ("INTENDED", "X1"))
        self.assertEqual(verdict(ENTRY, "one", 2, 3)[0], "DIFFER")             # Rust drifted from the allowed result
        self.assertEqual(verdict(ENTRY, "one", 4, 1)[0], "DIFFER")             # the reference moved
        self.assertEqual(verdict(ENTRY, "one", 1, 1)[0], "STALE")              # no longer differs
        self.assertEqual(verdict(ENTRY, "one", (2,), [2])[0], "STALE")         # compared as JSON
        changed = dict(ENTRY, cases={"one": {"reference": 2, "rust": 0}})
        self.assertEqual(verdict(changed, "one", 2, 1)[0], "DIFFER")           # an entry's allowed result changed

    def test_shape_problems(self):
        self.assertEqual(problems([ENTRY], None), [])
        self.assertTrue(problems([dict(ENTRY, source={"file": "DECISIONS.md", "text": ""})], None))  # no source
        self.assertTrue(problems([{k: v for k, v in ENTRY.items() if k != "source"}], None))
        self.assertTrue(problems([ENTRY, ENTRY], None))                                               # id twice
        self.assertTrue(problems([dict(ENTRY, family="diffs_nothing")], None))
        self.assertTrue(problems([dict(ENTRY, test="IntendedVerdicts.test_gone")], None))
        self.assertTrue(problems([dict(ENTRY, cases={"one": {"reference": 1, "rust": 1}})], None))

    def test_stale_when_the_case_is_gone(self):
        reached = dict(intended.REACHED)
        try:
            intended.REACHED.pop("X1", None)
            self.assertEqual(len(intended.stale({"diffs_intended.IntendedVerdicts.test_verdicts"}, [ENTRY])), 1)
            self.assertEqual(intended.stale(set(), [ENTRY]), [])
            intended.REACHED["X1"] = {"one"}
            self.assertEqual(intended.stale({"diffs_intended.IntendedVerdicts.test_verdicts"}, [ENTRY]), [])
        finally:
            intended.REACHED.clear()
            intended.REACHED.update(reached)
