"""The intended differences (seat audit0): from the first v0.6.27 beta a Rust answer may differ from the reference only as
a NAMED entry of `intended.json` that rests on the owner's word.

Every diff that routes a comparison through `held(test, case, reference, rust)` gets one of three verdicts for that case:

* EQUAL     - both sides gave the same value and no entry names the case;
* INTENDED  - an entry names the case, the reference gave the entry's `reference` and Rust the entry's `rust` (both sides
              still run: a Rust answer that drifts from what the entry allows is a DIFFER);
* DIFFER    - anything else: a difference with no entry, a drift from an entry, or a reference that no longer answers what
              the entry says it did. The test fails.

An entry whose case gives the same value on both sides is STALE and fails at once; an entry whose test ran but never
reached its case (the case is gone) is STALE too, and `run.py` fails the run (`stale()`). `diffs_intended.py` holds the
file's shape: every entry's source text is found in AUDIT-v0628.md (under "Intended differences the owner accepted") or
is a DECISIONS.md heading, no id twice, every family and test exists.

An entry (one object of the list in intended.json):

    {"id": "O2-watcher-running-not-running",                 # unique
     "source": {"file": "AUDIT-v0628.md", "text": "..."},    # the owner's word, quoted as the file has it
     "family": "diffs_cli",                                   # the diff module (tests/rustdiff/<family>.py)
     "test": "SetupDiff.test_every_command",                  # Class.method in that module
     "cases": {"<case name>": {"reference": <value>, "rust": <value>}, ...},
     "summary": "one sentence: what differs, as a person notices it"}

Values are compared as JSON (a tuple is a list); a case name is what the diff hands `held` (README.md, "Intended
differences").

A word a beta lays into the bridge's `strings` (car-words `beta::TRANSLATED`, seat auditleft) is a case named
`word <locale> <key>` whose reference is null (v0.6.26's catalog has no such key) and whose Rust answer is the sentence.
Its own diff (diffs_auditleft `O4WordsDiff`) judges it in every language through `held`; every other stream of the bridge
families takes exactly that `, "<key>": <sentence>` out of Rust's bytes before comparing (`without_added_words`), so any
other difference there - and a sentence that drifted from its entry - still fails.
"""
from __future__ import annotations

from collections import Counter
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILE = HERE / "intended.json"
SOURCES = ("AUDIT-v0628.md", "DECISIONS.md")
KEYS = {"id", "source", "family", "test", "cases", "summary"}

# What this process saw: entry id -> the case names reached; the per-verdict count of cases.
REACHED: dict[str, set] = {}
TALLY: Counter = Counter()
INTENDED_SEEN: list[tuple[str, str, str]] = []  # (test id, entry id, case)


def load(path: Path = FILE) -> list[dict]:
    return json.loads(path.read_text(encoding="utf-8"))


def _json(value):
    return json.loads(json.dumps(value, sort_keys=True, default=_bytes))


def _bytes(value):
    if isinstance(value, (bytes, bytearray)):
        return {"$bytes": bytes(value).hex()}
    if isinstance(value, (set, frozenset)):
        return sorted(value, key=repr)
    raise TypeError("not a JSON value: %r" % type(value).__name__)


WORD = "word "


def added_words(entries=None) -> list[tuple[str, str, str]]:
    """(locale, key, sentence) of every `word <locale> <key>` case whose reference is null."""
    found = []
    for entry in entries if entries is not None else load():
        for case, sides in (entry.get("cases") or {}).items():
            if case.startswith(WORD) and isinstance(sides, dict) and sides.get("reference") is None:
                locale, _, key = case[len(WORD):].partition(" ")
                if key and isinstance(sides.get("rust"), str):
                    found.append((locale, key, sides["rust"]))
    return found


def without_added_words(data: bytes, entries=None) -> bytes:
    """`data` (a stream of the bridge's JSON lines) with each added word taken out where it stands exactly as its entry
    allows: `, "<key>": <the sentence as the wire writes it>`. Nothing else is touched."""
    for _locale, key, sentence in added_words(entries):
        data = data.replace((", %s: %s" % (json.dumps(key), json.dumps(sentence, ensure_ascii=False))).encode("utf-8"),
                            b"")
    return data


def test_name(test) -> tuple[str, str]:
    """(family, "Class.method") of a running unittest case (its id is `rustdiff.<family>.<Class>.<method>`)."""
    parts = test.id().split(".")
    if parts and parts[0] == "rustdiff":
        parts = parts[1:]
    method = parts[-1].split(" ")[0]
    return parts[0], "%s.%s" % (parts[-2], method)


def entry_for(family: str, test: str, case: str, entries=None):
    for entry in entries if entries is not None else load():
        if entry.get("family") == family and entry.get("test") == test and case in (entry.get("cases") or {}):
            return entry
    return None


def verdict(entry, case: str, reference, rust) -> tuple[str, str]:
    """(EQUAL | INTENDED | DIFFER | STALE, why) for one case."""
    reference, rust = _json(reference), _json(rust)
    if entry is None:
        if reference == rust:
            return "EQUAL", ""
        return "DIFFER", "no intended entry names this case"
    allowed = entry["cases"][case]
    if reference == rust:
        return "STALE", "entry %s names this case, but both sides answer the same (%s)" % (
            entry["id"], json.dumps(rust)[:300])
    if reference != _json(allowed.get("reference")):
        return "DIFFER", "entry %s: the reference no longer answers what the entry says (it said %s)" % (
            entry["id"], json.dumps(reference)[:300])
    if rust != _json(allowed.get("rust")):
        return "DIFFER", "entry %s: Rust drifted from the entry's allowed answer (it said %s)" % (
            entry["id"], json.dumps(rust)[:300])
    return "INTENDED", entry["id"]


def held(test, case: str, reference, rust, message: str = "", entries=None) -> str:
    """Judge one case of the running unittest `test`; fail it on DIFFER or STALE. Returns the verdict."""
    family, name = test_name(test)
    entry = entry_for(family, name, case, entries)
    found, why = verdict(entry, case, reference, rust)
    TALLY[found] += 1
    if entry is not None:
        REACHED.setdefault(entry["id"], set()).add(case)
    if found == "INTENDED":
        INTENDED_SEEN.append((test.id(), entry["id"], case))
        return found
    if found in ("DIFFER", "STALE"):
        test.fail("%s %s - case %r: %s%s\nreference: %s\nrust:      %s" % (
            found, test.id(), case, why, (" (%s)" % message) if message else "",
            json.dumps(_json(reference))[:1500], json.dumps(_json(rust))[:1500]))
    return found


def stale(ran: set, entries=None) -> list[str]:
    """The entries whose test ran (`ran`: "family.Class.method" ids) and passed without reaching every case they name."""
    out = []
    for entry in entries if entries is not None else load():
        if "%s.%s" % (entry.get("family"), entry.get("test")) not in ran:
            continue
        missing = sorted(set(entry.get("cases") or {}) - REACHED.get(entry["id"], set()))
        if missing:
            out.append("STALE %s: its test ran but never reached %s" % (entry["id"], ", ".join(map(repr, missing))))
    return out


def report(results: dict) -> tuple[list[str], bool]:
    """run.py's summary from `results` (test id -> "pass" | "fail" | "skip"): the lines to print and whether the run
    holds (no DIFFER, no STALE). A passing test that reached an INTENDED case counts as INTENDED, every other passing
    test as EQUAL, a failing or erring one as DIFFER."""
    intended_tests = {test for test, _, _ in INTENDED_SEEN}
    counts = Counter()
    for test, outcome in results.items():
        if outcome == "fail":
            counts["DIFFER"] += 1
        elif outcome == "pass":
            counts["INTENDED" if test in intended_tests else "EQUAL"] += 1
    ran = set()
    for test, outcome in results.items():
        if outcome != "skip":
            parts = test.split(".")
            ran.add(".".join(parts[1:] if parts[0] == "rustdiff" else parts))
    stale_lines = stale(ran)
    lines = ["intended differences: tests %d EQUAL, %d INTENDED, %d DIFFER; cases through the rails %d EQUAL, %d INTENDED, "
             "%d DIFFER, %d STALE" % (counts["EQUAL"], counts["INTENDED"], counts["DIFFER"], TALLY["EQUAL"],
                                      TALLY["INTENDED"], TALLY["DIFFER"], TALLY["STALE"] + len(stale_lines))]
    for entry_id in sorted({entry for _, entry, _ in INTENDED_SEEN}):
        cases = sorted({case for _, entry, case in INTENDED_SEEN if entry == entry_id})
        lines.append("  INTENDED %s (%d case%s)" % (entry_id, len(cases), "" if len(cases) == 1 else "s"))
    lines.extend("  " + line for line in stale_lines)
    return lines, not stale_lines and not counts["DIFFER"] and not TALLY["STALE"]
