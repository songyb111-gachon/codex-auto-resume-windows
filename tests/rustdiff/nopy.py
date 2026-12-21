"""nopy: the reference's first-run hint, read as the maintainer has amended it (maintainer, 2026-12-06, "응").

v0.6.26's catalogs say "Nothing else is needed first: no Python, no administrator rights and no manual download." (in
22 languages); the Rust build says the same without the Python clause (docs/rust/PYWORD-AUDIT.md C12), because the product
has no Python. The sentence is one value of one key, `msg.not_installed_hint`, but a person meets it in several of the
reference's answers: the catalogs themselves (diffs_leaves_words), the bridge's `strings` (every diffs_bridge* stream
that asks for the vocabulary) and `setup` on a home with nothing installed (diffs_cli). The one intended entry,
`nopy-not-installed-hint`, names it once: its cases are the 22 languages, each the reference's sentence and Rust's, and
the test it names (diffs_leaves_words CatalogsDiff.test_not_installed_hint) holds both against the real catalogs
through intended.held (a drift on either side, or a language whose two sentences agree, fails it).

`approve` is the same entry read where the sentence turns up inside a longer answer: the reference's bytes, with each
exact old sentence of the entry (as the text, or as JSON escapes it) replaced by the entry's new one - nothing else of
the answer, no other sentence, no other key. It is applied to the reference's side alone, in the three places the
reference's answers come out (leaves.Leaves.family, bridgeworld.ask_reference, cliworld.run_reference), so the Rust side
is still compared byte for byte with what the maintainer wants: a Python put back into any language, a clause lost, or the
key dropped makes the comparison fail.
"""
from __future__ import annotations

from collections import Counter
import json

from rustdiff import intended

ENTRY = "nopy-not-installed-hint"
KEY = "msg.not_installed_hint"
# Where the reference's answers were read through the entry: place -> how many answers carried an old sentence.
REWRITTEN: Counter = Counter()
_TABLE: list | None = None


def sentences(entries=None) -> dict:
    """{locale: (the reference's sentence, Rust's)} from the entry's cases (named "msg.not_installed_hint <locale>")."""
    for entry in entries if entries is not None else intended.load():
        if entry.get("id") == ENTRY:
            return {case.split(" ", 1)[1]: (sides["reference"], sides["rust"]) for case, sides in entry["cases"].items()}
    return {}


def case_name(locale: str) -> str:
    return "%s %s" % (KEY, locale)


def _table() -> list:
    """(old, new) pairs as text and as ASCII-escaped JSON text, the longest old first."""
    global _TABLE
    if _TABLE is None:
        pairs = []
        for old, new in sentences().values():
            pairs.append((old, new))
            escaped_old, escaped_new = json.dumps(old)[1:-1], json.dumps(new)[1:-1]
            if escaped_old != old:
                pairs.append((escaped_old, escaped_new))
        _TABLE = sorted(set(pairs), key=lambda pair: -len(pair[0]))
    return _TABLE


def approve(data, where: str):
    """`data` (bytes, or text) is an answer of the reference: the same with every old sentence of the entry read as the
    new one. `where` names the place it was read (counted in REWRITTEN for run.py's summary)."""
    text = data.decode("utf-8", "surrogateescape") if isinstance(data, (bytes, bytearray)) else data
    for old, new in _table():
        if old in text:
            REWRITTEN[where] += text.count(old)
            text = text.replace(old, new)
    if isinstance(data, (bytes, bytearray)):
        return text.encode("utf-8", "surrogateescape")
    return text


def report() -> list[str]:
    """The lines run.py adds to the intended differences' summary."""
    if not REWRITTEN:
        return []
    shown = ", ".join("%s %d" % (place, count) for place, count in sorted(REWRITTEN.items()))
    return ["  INTENDED %s: the reference's old sentence read as the new one in %d answer%s (%s)" % (
        ENTRY, sum(REWRITTEN.values()), "" if sum(REWRITTEN.values()) == 1 else "s", shown)]
