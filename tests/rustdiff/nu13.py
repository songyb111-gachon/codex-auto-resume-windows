"""NU13's two wire differences, explained exactly (seat nud; NU11-13-DESIGN 3.2 and 3.4, intended.json
`NU13-status-local-*` and `NU13-meaning-compatible-*`).

The beta adds to every view of the Codex compatibility (the `compat` block of `status` over the bridge and the MCP
server, the registry's answers) a `local` object beside `reported` - `{"state", "recovered", "failed", "neither",
"last_day"}` - and to every catalog eight keys and one extended value (`gen_catalogs.AMENDED`). Streams that carry one
of them differ from v0.6.26 by those and by nothing else; a stream is as long as a session, so its entry cannot hold both
sides' bytes. `explain(reference, rust)` takes Rust's text and removes exactly those, as they stand in this checkout's
22 catalogs (and the tag's value of the extended one); where what is left is the reference's text to the byte the
difference is explained, and `summary` says what was taken away. Anything else left over is not explained: the caller's own
failure follows. The pieces are looked for as they are written at every level a stream nests them (plain JSON, JSON in a
JSON string, JSON in that again) and in both of Python's ASCII spellings, with every separator the streams use.

`settle(test, label, reference, rust)` is the caller's one line: an explained difference goes through `intended.held`
under `<label> [nu13]` as the entry says, and returns True; anything else returns False.

Seat catjson (the maintainer, 2026-12-09: one source per language, the JSON catalogs) moved into every catalog the four
words car-words' beta.rs had held (`MOVED`, gen_catalogs.MOVED). A stream that carries a whole catalog carries them as
it carries NU13's eight keys, so `explain` takes them out the same way and counts them apart (`moved_words`); `settle`
judges that count under `<label> [catjson]` (intended.json `catjson-moved-words-*`), and NU13's own three under
`<label> [nu13]` as before, each only where it is not nothing.

Seat setupsmall (v0.6.27-beta.4, the maintainer's decision 6 of 2026-12-10) added three words to every catalog for the
installer window alone (`SETUP`, gen_catalogs.SETUP_WORDS): the uninstall's wait on Codex as a step, and the Finish page's
sentence for a plugin left registered. The core never says them; a stream that carries a whole catalog carries them, and
`take_out` takes them out as it takes the moved words, each exactly as it stands in this checkout's catalogs, counted apart
(`setup_words`) and not judged by an entry of its own: what they say is pinned by the catalogs' own checks
(test_catalog_copies, gen_catalogs), and what is left after them is still the reference's to the byte.
"""
from __future__ import annotations

import itertools
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
ADDED = ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning", "compat.route",
         "compat.route.queue", "compat.route.app_server", "compat.route.meaning")
CHANGED = "compat.meaning.COMPATIBLE"
# Seat catjson: the betas' words moved from car-words' beta.rs into every catalog (gen_catalogs.MOVED).
MOVED = ("power.unavailable.no_power_action", "reason.channel_not_taken", "selfcheck.unknown_label",
         "selfcheck.unknown_label.pointer")
# Seat setupsmall: the installer window's words of decision 6 (gen_catalogs.SETUP_WORDS).
SETUP = ("installer.step.codex_wait", "installer.steps.codex_wait", "installer.done.plugin_left",
         # seat setupfive: the Options page's line for a reinstall over kept advanced choices
         "installer.options.advanced_help_kept")
LEVELS = (3, 2, 1, 0)
SEPARATORS = (", ", ",", ",\n  ", ",\n    ", ",\r\n  ")
COLONS = (": ", ":")

_PAIRS: list | None = None


def pairs() -> list:
    """[(this checkout's catalog, the tag's catalog)] of every language."""
    global _PAIRS
    if _PAIRS is None:
        sys.path[:0] = [str(ROOT / "tests")]
        import released
        from rustdiff import reference
        tagged = released.package(reference.TAG) / "codex_auto_resume" / "locales"
        _PAIRS = []
        for each in sorted(tagged.glob("*.json")):
            ours = LOCALES / each.name
            _PAIRS.append((json.loads(ours.read_text(encoding="utf-8")), json.loads(each.read_text(encoding="utf-8"))))
    return _PAIRS


def spelled(value, level: int, modes) -> str:
    """`value` as JSON, then as the inside of a JSON string `level` times over; `modes` says per dump (the first, then each
    wrapping) whether Python wrote it ASCII-only."""
    text = json.dumps(value, ensure_ascii=modes[0])
    for each in range(level):
        text = json.dumps(text, ensure_ascii=modes[each + 1])[1:-1]
    return text


def spellings(value, level: int) -> list:
    """Every distinct way `value` can stand `level` strings deep."""
    return sorted({spelled(value, level, modes) for modes in itertools.product((False, True), repeat=level + 1)})


def escaped(text: str, level: int) -> str:
    """`text` as it stands inside `level` nested JSON strings."""
    for _ in range(level):
        text = json.dumps(text, ensure_ascii=False)[1:-1]
    return text


def quote(level: int) -> str:
    return escaped('"', level)


def local_pattern(level: int):
    q = re.escape(quote(level))
    return re.compile(
        r"(?:, ?)" + q + "local" + q + r": ?\{" + q + "state" + q + r": ?" + q + r"(unavailable|none_yet|counted)" + q
        + r", ?" + q + "recovered" + q + r": ?(\d+), ?" + q + "failed" + q + r": ?(\d+), ?" + q + "neither" + q
        + r": ?(\d+), ?" + q + "last_day" + q + r": ?(null|" + q + r"[0-9-]*" + q + r")\}")


def text_of(value) -> str:
    if isinstance(value, (bytes, bytearray)):
        return bytes(value).decode("utf-8", "surrogateescape")
    if isinstance(value, str):
        return value
    return json.dumps(value, ensure_ascii=False)


def explain(reference, rust):
    """What Rust's text has beyond the reference's, where that is the two differences (and seat catjson's moved words)
    and nothing else: a summary (`local`: the states of the `local` objects in order, `catalog_entries`: the amended
    keys taken out, `compatible_sentence`: the extended value put back, `moved_words`: the MOVED keys taken out), else
    None."""
    want, got = text_of(reference), text_of(rust)
    if want == got:
        return None
    got, made = take_out(got, want)
    if got != want or not any(made.values()):
        return None
    return made


def take_out(got: str, want=None) -> tuple[str, dict]:
    """`got` with NU13's pieces and the moved words taken out, and the summary `explain` gives of them. With `want` (the
    reference's text) the extended value is put back only where the reference has the tag's; without it (a stream whose
    reference answers otherwise, judged whole by an entry), wherever it stands."""
    states = []
    for level in LEVELS:
        pattern = local_pattern(level)
        found = pattern.findall(got)
        if found:
            states += [each[0] for each in found]
            got = pattern.sub("", got)
    entries = changed = moved = setup = 0
    for ours, old in pairs():
        for key in ADDED + MOVED + SETUP:
            value = ours.get(key)
            if value is None:
                continue
            for level in LEVELS:
                for key_text in spellings(key, level):
                    for value_text in spellings(value, level):
                        for colon in COLONS:
                            piece = key_text + colon + value_text
                            if piece not in got:
                                continue
                            # the longest separator first, or a shorter one would leave the longer one's rest behind
                            for trailing in sorted(SEPARATORS, key=len, reverse=True):
                                trailing = escaped(trailing, level)
                                count = got.count(piece + trailing)
                                if count:
                                    got = got.replace(piece + trailing, "")
                                    if key in MOVED:
                                        moved += count
                                    elif key in SETUP:
                                        setup += count
                                    else:
                                        entries += count
                            # the last member of an object: its separator stands before it
                            for leading in sorted(SEPARATORS, key=len, reverse=True):
                                for closing in ("}", "\n}", "\r\n}"):
                                    ending = escaped(closing, level)
                                    leading_text = escaped(leading, level)
                                    count = got.count(leading_text + piece + ending)
                                    if count:
                                        got = got.replace(leading_text + piece + ending, ending)
                                        if key in MOVED:
                                            moved += count
                                        elif key in SETUP:
                                            setup += count
                                        else:
                                            entries += count
        if CHANGED in ours and CHANGED in old and ours[CHANGED] != old[CHANGED]:
            for level in LEVELS:
                if want is None:
                    # no reference text to read the tag's spelling from: each spelling of ours gives way to the tag's
                    # value written the same way
                    for modes in itertools.product((False, True), repeat=level + 1):
                        ours_text = spelled(ours[CHANGED], level, modes)
                        if ours_text in got:
                            changed += got.count(ours_text)
                            got = got.replace(ours_text, spelled(old[CHANGED], level, modes))
                    continue
                for new in spellings(ours[CHANGED], level):
                    for was in spellings(old[CHANGED], level):
                        if new in got and was in want:
                            count = got.count(new)
                            got = got.replace(new, was)
                            changed += count
    return got, {"local": states, "catalog_entries": entries, "compatible_sentence": changed, "moved_words": moved,
                 "setup_words": setup}


def settle_stream(test, label: str, rust: bytes) -> bytes:
    """Seat b3int: Rust's side of a stream an intended entry judges whole (`<label>: stream`) with NU13's pieces and the
    moved words taken out, so the entry's digest holds what the entry is about; what was taken out is judged as
    `settle` judges it, under `<label> [nu13]` and `<label> [catjson]`, each where it is not nothing."""
    got, made = take_out(text_of(rust))
    if not any(made.values()):
        return rust
    from rustdiff import intended
    made.pop("setup_words")
    moved = {"moved_words": made.pop("moved_words")}
    if made != NOTHING:
        intended.held(test, "%s [nu13]" % label, NOTHING, made)
    if moved != UNMOVED:
        intended.held(test, "%s [catjson]" % label, UNMOVED, moved)
    return got.encode("utf-8", "surrogateescape")


NOTHING = {"local": [], "catalog_entries": 0, "compatible_sentence": 0}
UNMOVED = {"moved_words": 0}


def settle(test, label: str, reference, rust) -> bool:
    """True where the difference is NU13's (and catjson's) and `intended.held` has judged it (it fails the test on a
    DIFFER): NU13's part under `<label> [nu13]`, the moved words' count under `<label> [catjson]`, each where it is not
    nothing."""
    made = explain(reference, rust)
    if made is None:
        return False
    from rustdiff import intended
    made.pop("setup_words")
    moved = {"moved_words": made.pop("moved_words")}
    if made != NOTHING:
        intended.held(test, "%s [nu13]" % label, NOTHING, made)
    if moved != UNMOVED:
        intended.held(test, "%s [catjson]" % label, UNMOVED, moved)
    return True
