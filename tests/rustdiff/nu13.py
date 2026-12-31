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
(`setup_words`). Seat gate1fix (gate 1, 2026-12-11): that count is judged as the moved words' is, under `<label> [setup]`
(intended.json `setup-words-*`, the maintainer's decisions 6 and 7 of 2026-12-10), where it used to be dropped unjudged.

Seat makerword (the maintainer, 2026-12-10: "제작자" -> "관리자" wherever Korean text means the maintainer) changed one more
catalog value, `MAKER` (compat.meaning.CHECKED, in Korean only). `take_out` puts the tag's value back where ours stands, as it
does for the Compatible sentence, counted apart (`maker_sentence`); `settle` judges that count under `<label> [makerword]`
(intended.json `makerword-checked-*`).

Seat hist76 (v0.6.27-beta.8, DECISIONS.md "Discussion #76 goes into beta.8") added six words to every catalog for History's
filter row alone (`HISTORY`, gen_catalogs.HISTORY_WORDS). The core never says them either; `take_out` takes them out as it
takes the installer's, counted apart (`history_words`), and `judge` judges that count under `<label> [hist76]` (intended.json
`hist76-words-*`). Seat histrange (the maintainer 2026-12-15, History's date filter takes a chosen span or range) added seven
more to the same row - Last..., Date range..., their inputs' names, the days unit and the refusal of a first day after the
last - counted with them.

Seat logs76 (v0.6.27-beta.8, Discussion #76) added one word to every catalog, a feature card's View logs... button
(`LOGS76`, gen_catalogs.LOGS76_WORDS). A stream that carries a whole catalog carries it; `take_out` takes it out as it takes
the installer's words, counted apart (`logs76_words`), and `judge` judges that count under `<label> [logs76]` (intended.json
`logs76-words-*`).

Seat memnow (v0.6.27, the maintainer 2026-12-16) added one word to every catalog, Diagnostics' row for the watcher's memory
now (`MEMNOW`, gen_catalogs.MEMNOW_WORDS). A stream that carries a whole catalog carries it; `take_out` takes it out as it
takes View logs, counted apart (`memnow_words`), and `judge` judges that count under `<label> [memnow]` (intended.json
`memnow-words-*`, DECISIONS.md "Diagnostics shows the watcher's memory now beside its peak").

Seat resetname (v0.6.28, the maintainer 2026-12-20: "공식 명칭대로 해줘") changed one value in every catalog, the sentence shown
where a weekly limit is used up (`WEEKLY`, usage.weekly_credit): it calls Codex's saved
usage-limit reset by its official name. `take_out` puts the tag's value back where ours stands, as it does for the Checked
sentence, counted apart (`weekly_sentence`), and `judge` judges that count under `<label> [resetname]` (intended.json
`resetname-weekly-*`, DECISIONS.md "The saved usage-limit reset is called by its official name (the maintainer, 2026-12-20)").
A value changed in place moves no count, so `settle_counts` has none of it.

Seat l10n (v0.6.29) changed values in place all over the catalogs: ten reviewers read every translation whole, and the
English sentences were held against the code. A person meets those sentences filled and placed, in streams that carry no key,
so no reader of streams could put them back. Instead the reference SPEAKS them: `reference.package` is the tag's tree
with exactly the values of `reviewed()` written over the tag's (`speak`), every key, the order and every other value the
tag's, and all streams compare the code and not the sentence. `pairs` is that spoken tree's catalogs, so nothing below meets a
reviewed value; `tag_pairs` is the tag's own. What the words are is judged once, against the tag's own files:
diffs_leaves_words CatalogsDiff.test_reviewed_words holds, language by language, the digests of the tag's values and of
those Rust carries (intended.json `l10n-reviewed-words`), so one wrong sentence in one language fails there.
`put_back_reviewed` is left for one use: the digest of a whole stream (diffs_bridge) is taken with the tag's words on
both sides, so the entry that holds it is moved by no sentence.

`settle_counts(test, label, pairs)` (seat gate1fix) is for an answer that counts a catalog's words rather than carrying
them (the popup's `words.vocabulary`, the tray's `set_strings`): each Rust count must be the reference's plus exactly this
checkout's added words (NU13's, the moved and the installer's), judged under the same three labels.
"""
from __future__ import annotations

import functools
import itertools
import json
from pathlib import Path
import re
import sys

from rustdiff.gen_catalogs import AGENT_WORDS, READ_WORDS, SORT_WORDS as SORT

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
ADDED = ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning", "compat.route",
         "compat.route.queue", "compat.route.app_server", "compat.route.meaning")
CHANGED = "compat.meaning.COMPATIBLE"
# Seat makerword: the Korean "maintainer" in the Checked sentence (the one other value a catalog changed).
MAKER = "compat.meaning.CHECKED"
# Seat resetname: the saved usage-limit reset by its official name, in every catalog.
WEEKLY = "usage.weekly_credit"
# Seat catjson: the betas' words moved from car-words' beta.rs into every catalog (gen_catalogs.MOVED).
MOVED = ("power.unavailable.no_power_action", "reason.channel_not_taken", "selfcheck.unknown_label",
         "selfcheck.unknown_label.pointer")
# Seat setupsmall: the installer window's words of decision 6 (gen_catalogs.SETUP_WORDS).
SETUP = ("installer.step.codex_wait", "installer.steps.codex_wait", "installer.done.plugin_left",
         # seat setupfive: the Options page's line for a reinstall over kept advanced choices
         "installer.options.advanced_help_kept",
         # seat inst (v0.6.28, issue #80): the Finish page names a program a security program may have taken
         "installer.done.blocked",
         # v0.6.31: an installation begun with other options names the installer that finishes it
         "installer.done.continue_with",
         # v0.6.30: an install held back by unsaved settings, said by the Dashboard.
         "installer.done.unsaved",
         "dashboard.close.unsaved", "dashboard.close.keep", "dashboard.close.discard")
# Seat hist76: History's filter row (gen_catalogs.HISTORY_WORDS).
HISTORY = ("history.filter.all_conversations", "history.filter.all_kinds", "history.filter.all_outcomes",
           "history.filter.clear", "history.filter.day", "history.filter.none",
           # seat histrange (the maintainer 2026-12-15): the date filter's period of the person's own
           "history.filter.apply", "history.filter.count", "history.filter.custom", "history.filter.days",
           "history.filter.from", "history.filter.last", "history.filter.last_days", "history.filter.last_days_one",
           "history.filter.last_hours", "history.filter.last_hours_one", "history.filter.period", "history.filter.range",
           "history.filter.range_refused", "history.filter.to")
# Seat logs76: a feature card's View logs... (gen_catalogs.LOGS76_WORDS).
LOGS76 = ("logs.view",)
# Seat memnow: Diagnostics' Current memory row (gen_catalogs.MEMNOW_WORDS).
MEMNOW = ("diag.memory_now",)
LEVELS = (3, 2, 1, 0)
SEPARATORS = (", ", ",", ",\n  ", ",\n    ", ",\r\n  ")
COLONS = (": ", ":")

_PAIRS: list | None = None
_TAG_PAIRS: dict | None = None
_REVIEWED: dict | None = None


def tag_pairs() -> dict:
    """{language: (this checkout's catalog, the tag's own catalog)}, in the languages' file order."""
    global _TAG_PAIRS
    if _TAG_PAIRS is None:
        sys.path[:0] = [str(ROOT / "tests")]
        from rustdiff import reference
        tagged = reference.raw() / "codex_auto_resume" / "locales"
        _TAG_PAIRS = {each.stem: (json.loads((LOCALES / each.name).read_text(encoding="utf-8")),
                                  json.loads(each.read_text(encoding="utf-8"))) for each in sorted(tagged.glob("*.json"))}
    return _TAG_PAIRS


def pairs() -> list:
    """[(this checkout's catalog, the catalog the reference speaks: the tag's with the reviewed values)] of every language."""
    global _PAIRS
    if _PAIRS is None:
        _PAIRS = [(ours, {**old, **{key: ours[key] for key in changed(language, ours, old)}})
                  for language, (ours, old) in tag_pairs().items()]
    return _PAIRS


def changed(language: str, ours: dict, old: dict) -> list:
    """The keys whose value v0.6.29's review changed in place in `language`: not the sentences an older decision changed,
    which are judged under their own labels - the Compatible sentence and the saved reset's in every language, the Checked
    sentence in Korean - nor the first-run hint, whose 22 sentences the entry of nopy.py holds."""
    from rustdiff import nopy
    return [key for key in old if key in ours and ours[key] != old[key] and key not in (CHANGED, WEEKLY, nopy.KEY)
            and (key, language) != (MAKER, "ko")]


def speak(source: Path) -> None:
    """The tag's catalogs under `source` (a copy of its `src`) given this checkout's values of `changed`: each on the line
    its key has, the file's other bytes left."""
    for language, (ours, old) in tag_pairs().items():
        path = source / "codex_auto_resume" / "locales" / (language + ".json")
        text = path.read_bytes().decode("utf-8")
        for key in changed(language, ours, old):
            line, new = ("%s: %s" % (json.dumps(key), json.dumps(value[key], ensure_ascii=False)) for value in (old, ours))
            if text.count("\n  " + line) != 1:
                raise AssertionError("%s: %s does not stand once in the tag's catalog as it was read" % (language, key))
            text = text.replace("\n  " + line, "\n  " + new)
        path.write_bytes(text.encode("utf-8"))
        if list(json.loads(text)) != list(old):
            raise AssertionError("%s: the spoken catalog's keys are not the tag's" % language)


def spelled(value, level: int, modes) -> str:
    """`value` as JSON, then as the inside of a JSON string `level` times over; `modes` says per dump (the first, then each
    wrapping) whether Python wrote it ASCII-only."""
    text = json.dumps(value, ensure_ascii=modes[0])
    for each in range(level):
        text = json.dumps(text, ensure_ascii=modes[each + 1])[1:-1]
    return text


@functools.lru_cache(maxsize=None)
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
    pages = got.count("window.__CODEX_AUTO_RESUME_CATALOGS__=")
    sorting = dict.fromkeys(SORT + AGENT_WORDS, 0)
    reads = dict.fromkeys(READ_WORDS, 0)
    entries = compatible = moved = setup = maker = history = logs76 = memnow = weekly = 0
    for ours, old in pairs():
        for key in ADDED + MOVED + SETUP + HISTORY + LOGS76 + MEMNOW + SORT + AGENT_WORDS + READ_WORDS:
            value = ours.get(key)
            if value is None:
                continue
            for level in LEVELS:
                for key_text in spellings(key, level):
                    if key_text not in got:  # no piece with this key at this level: its values need no look
                        continue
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
                                    elif key in HISTORY:
                                        history += count
                                    elif key in LOGS76:
                                        logs76 += count
                                    elif key in READ_WORDS:
                                        reads[key] += count
                                    elif key in SORT + AGENT_WORDS:
                                        sorting[key] += count
                                    elif key in MEMNOW:
                                        memnow += count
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
                                        elif key in HISTORY:
                                            history += count
                                        elif key in LOGS76:
                                            logs76 += count
                                        elif key in READ_WORDS:
                                            reads[key] += count
                                        elif key in SORT + AGENT_WORDS:
                                            sorting[key] += count
                                        elif key in MEMNOW:
                                            memnow += count
                                        else:
                                            entries += count
        box = [got]
        compatible += put_back(ours, old, CHANGED, want, box)
        maker += put_back(ours, old, MAKER, want, box)
        weekly += put_back(ours, old, WEEKLY, want, box)
        got = box[0]
    # The exact translations are held by O4WordsDiff. Each whole catalog already
    # counted under memnow must carry each heading status exactly once.
    if any(n != memnow for n in reads.values()):
        raise AssertionError(("documented reads per catalog", reads, memnow))
    # A panel page also carries every language's words for itself, and a setting's label is one of them.
    labels = pages * len(pairs())
    if any(n != memnow + (labels if key in AGENT_WORDS and key.startswith("field.") else 0) for key, n in sorting.items()):
        raise AssertionError(("heading statuses per catalog", sorting, memnow))
    return got, {"local": states, "catalog_entries": entries, "compatible_sentence": compatible, "moved_words": moved,
                 "setup_words": setup, "maker_sentence": maker, "history_words": history, "logs76_words": logs76,
                 "memnow_words": memnow, "read_words": sum(reads.values()), "weekly_sentence": weekly}


def reviewed() -> dict:
    """{key: [(this checkout's value, the tag's)]} of the values `changed` names, the languages in `tag_pairs`' order."""
    global _REVIEWED
    if _REVIEWED is None:
        _REVIEWED = {}
        for language, (ours, old) in tag_pairs().items():
            for key in changed(language, ours, old):
                _REVIEWED.setdefault(key, []).append((ours[key], old[key]))
    return _REVIEWED


def put_back_reviewed(got: str, want=None) -> tuple[str, bool]:
    """`got` with the tag's value where a reviewed key stands with this checkout's, and whether there was one. Two
    languages may say the same: with `want` the tag's value has to stand there under that key."""
    made = False
    for level in LEVELS:
        mark = quote(level)
        parts, at = [], 0
        for found in re.finditer(re.escape(mark) + r"([a-z_]+\.[A-Za-z0-9_.:-]+)" + re.escape(mark) + r": ?", got):
            for value, was in reviewed().get(found.group(1), ()):
                for modes in itertools.product((False, True), repeat=level + 1):
                    new, old = spelled(value, level, modes), spelled(was, level, modes)
                    if got.startswith(new, found.end()) and (want is None or found.group() + old in want):
                        break
                else:
                    continue
                parts += [got[at:found.end()], old]
                at, made = found.end() + len(new), True
                break
        if parts:
            got = "".join(parts) + got[at:]
    return got, made


def put_back(ours: dict, old: dict, key: str, want, box: list) -> int:
    """The tag's value of `key` put back in `box[0]` wherever this checkout's (changed) value stands; how many times."""
    count = 0
    if key not in ours or key not in old or ours[key] == old[key]:
        return 0
    got = box[0]
    for level in LEVELS:
        if want is None:
            # no reference text to read the tag's spelling from: each spelling of ours gives way to the tag's
            # value written the same way
            for modes in itertools.product((False, True), repeat=level + 1):
                ours_text = spelled(ours[key], level, modes)
                if ours_text in got:
                    count += got.count(ours_text)
                    got = got.replace(ours_text, spelled(old[key], level, modes))
            continue
        for new in spellings(ours[key], level):
            for was in spellings(old[key], level):
                if new in got and was in want:
                    count += got.count(new)
                    got = got.replace(new, was)
    box[0] = got
    return count


def settle_stream(test, label: str, rust: bytes) -> bytes:
    """Seat b3int: Rust's side of a stream an intended entry judges whole (`<label>: stream`) with NU13's pieces and the
    moved words taken out, so the entry's digest holds what the entry is about; what was taken out is judged as
    `settle` judges it (`judge`'s labels), each where it is not nothing."""
    got, made = take_out(text_of(rust))
    if not any(made.values()):
        return rust
    judge(test, label, made)
    return got.encode("utf-8", "surrogateescape")


NOTHING = {"local": [], "catalog_entries": 0, "compatible_sentence": 0}
UNMOVED = {"moved_words": 0}
NO_SETUP = {"setup_words": 0}
NO_MAKER = {"maker_sentence": 0}
NO_HISTORY = {"history_words": 0}
NO_LOGS76 = {"logs76_words": 0}
NO_MEMNOW = {"memnow_words": 0}
NO_WEEKLY = {"weekly_sentence": 0}


def judge(test, label: str, made: dict) -> None:
    """`made` (take_out's summary) through `intended.held`, each part that is not nothing under its own label: NU13's under
    `<label> [nu13]`, the moved words' count under `[catjson]`, the installer's words' under `[setup]`, the Korean
    Checked sentence under `[makerword]`, History's filter words under `[hist76]` and the saved reset's sentence under
    `[resetname]`."""
    from rustdiff import intended
    made = dict(made)
    parts = [("catjson", UNMOVED, {"moved_words": made.pop("moved_words")}),
             ("setup", NO_SETUP, {"setup_words": made.pop("setup_words")}),
             ("makerword", NO_MAKER, {"maker_sentence": made.pop("maker_sentence")}),
             ("hist76", NO_HISTORY, {"history_words": made.pop("history_words", 0)}),
             ("logs76", NO_LOGS76, {"logs76_words": made.pop("logs76_words", 0)}),
             ("nu12b", {"read_words": 0}, {"read_words": made.pop("read_words", 0)}),
             ("memnow", NO_MEMNOW, {"memnow_words": made.pop("memnow_words", 0)}),
             ("resetname", NO_WEEKLY, {"weekly_sentence": made.pop("weekly_sentence", 0)})]
    if made != NOTHING:
        intended.held(test, "%s [nu13]" % label, NOTHING, made)
    for name, nothing, found in parts:
        if found != nothing:
            intended.held(test, "%s [%s]" % (label, name), nothing, found)


def added_per_catalog() -> dict | None:
    """How many words each of this checkout's catalogs has beyond the tag's, by kind ({"catalog_entries": NU13's,
    "moved_words", "setup_words"}); None where a catalog has a key more that none of the three kinds names, lacks one of
    the tag's, or the languages do not all add the same (no count `settle_counts` can explain then)."""
    found = None
    for ours, old in pairs():
        added = [key for key in ours if key not in old]
        kinds = {"catalog_entries": sum(key in ADDED for key in added), "moved_words": sum(key in MOVED for key in added),
                 "setup_words": sum(key in SETUP for key in added), "history_words": sum(key in HISTORY for key in added),
                 "logs76_words": sum(key in LOGS76 for key in added),
                 "memnow_words": sum(key in MEMNOW for key in added),
                 "agent_words": sum(key in AGENT_WORDS for key in added),
                 "read_words": sum(key in READ_WORDS for key in added),
                 "sort_words": sum(key in SORT for key in added)}
        if sum(kinds.values()) != len(added) or any(key not in ours for key in old) or found not in (None, kinds):
            return None
        found = kinds
    return found


def settle_counts(test, label: str, counts) -> bool:
    """Seat gate1fix: an answer that counts a catalog's words (the popup's `vocabulary` size, the tray's `set_strings`).
    `counts` is [(the reference's count, Rust's)]; True where every Rust count is the reference's plus exactly this
    checkout's added words, judged as `judge` judges a stream (NU13's eight keys under `[nu13]`, the moved words under
    `[catjson]`, the installer's under `[setup]`, each times the number of counts); False (nothing judged) otherwise."""
    kinds = added_per_catalog()
    if kinds is None or not counts:
        return False
    per = sum(kinds.values())
    if any(not isinstance(want, int) or not isinstance(got, int) or got - want != per for want, got in counts):
        return False
    times = len(counts)
    judge(test, label, {"local": [], "catalog_entries": kinds["catalog_entries"] * times, "compatible_sentence": 0,
                        "moved_words": kinds["moved_words"] * times, "setup_words": kinds["setup_words"] * times,
                        "maker_sentence": 0, "history_words": kinds["history_words"] * times,
                        "logs76_words": kinds["logs76_words"] * times,
                        "read_words": kinds["read_words"] * times,
                        "memnow_words": kinds["memnow_words"] * times, "weekly_sentence": 0})
    return True


def settle(test, label: str, reference, rust) -> bool:
    """True where the difference is NU13's (and catjson's, the installer's words' and makerword's) and `intended.held` has
    judged it (it fails the test on a DIFFER): `judge`'s labels, each where it is not nothing."""
    made = explain(reference, rust)
    if made is None:
        return False
    judge(test, label, made)
    return True
