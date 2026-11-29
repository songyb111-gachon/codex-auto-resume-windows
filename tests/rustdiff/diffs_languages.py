"""portfixb b6: the Windows user's preferred UI languages - `l10n._windows_preferred()` (v0.6.26) against car-platform's
`languages::preferred_from`, over stand-ins for `GetUserPreferredUILanguages` (never this PC's own list).

The reference asks Windows twice through `ctypes.windll.kernel32` (the size with no buffer, then the list into a buffer of
that size), reads the buffer's first `size` characters, splits them at every NUL and drops the empty pieces; either call
failing is the empty list. Here `ctypes.windll` is a recorder that answers each case's two calls, and car-harness hands
`preferred_from` the same answers (`platform.windows_preferred`). Each case is also carried through `l10n.from_system`
with no environment (`platform.windows_preferred_choice`): the catalog a `system` setting speaks, which is what the
continuation's text, the notices and the icon are written in. A lone surrogate is compared by the choice alone (Rust's
tag carries U+FFFD where Python's carries the surrogate; `normalize`, the tag's one reader, answers the same).

The Rust watcher answered every one of these with English before this seat (`windows_languages` was `Vec::new`), where
the v0.6.26 watcher on a Korean Windows wrote the continuation in Korean.
"""
from __future__ import annotations

from rustdiff.leaves import Leaves

RECORD: list[str] = []


class WindowsPreferredDiff(Leaves):
    def test_the_two_calls_and_the_split(self):
        script = r'''
import ctypes, types
from codex_auto_resume import l10n

def units(text):
    found = []
    for point in text:
        point = ord(point)
        if point > 0xFFFF:
            point -= 0x10000
            found += [0xD800 + (point >> 10), 0xDC00 + (point & 0x3FF)]
        else:
            found.append(point)
    return found

class Kernel32:
    def __init__(self, case):
        self.case = case
    def GetUserPreferredUILanguages(self, flags, count, buffer, size):
        first_ok, first_size, second_ok, written, content = self.case
        if flags != 0x8:
            raise AssertionError(flags)
        if buffer is None:
            size._obj.value = first_size
            return 1 if first_ok else 0
        for at, unit in enumerate(content[:len(buffer)]):
            buffer[at] = chr(unit)
        size._obj.value = written
        return 1 if second_ok else 0

def asked(case):
    saved = ctypes.windll
    ctypes.windll = types.SimpleNamespace(kernel32=Kernel32(case))
    try:
        return l10n._windows_preferred()
    finally:
        ctypes.windll = saved

def listed(*case):
    return asked(list(case))

def chosen(*case):
    tags = asked(list(case))
    l10n_saved = l10n._windows_preferred
    l10n._windows_preferred = lambda: list(tags)
    try:
        return l10n.from_system({})
    finally:
        l10n._windows_preferred = l10n_saved

def whole(text, first_ok=True, second_ok=True):
    found = units(text)
    return [first_ok, len(found), second_ok, len(found), found]

texts = ["ko-KR\0en-US\0\0", "ko-KR\0", "ko-KR", "en-US\0ko-KR\0\0", "\0\0ko\0\0\0ja\0", "", "\0", "\0\0\0",
         "zh-Hant-TW\0zh-CN\0\0", "zh-Hans-CN\0\0", "pt-PT\0\0", "es-419\0\0", "iw-IL\0\0", "in\0\0", "fa-IR\0\0",
         "xx-YY\0ko-KR\0\0", "de-AT\0fr-CA\0\0", "KO-kr\0\0", "ko_KR\0\0", " ko-KR \0\0", "-ko\0\0", "ko--KR\0\0",
         "th-TH\0vi-VN\0uk-UA\0\0", "x-\U0001d538\0\0", "\U0001d538\0ko\0\0", "ko-KR\0" * 40 + "\0",
         "İstanbul\0\0", "tr-TR\0\0", "cs\0hu\0pl\0ru\0it\0id\0ar\0he\0ja\0de\0\0"]
cases = []
for text in texts:
    case = whole(text)
    cases += [["platform.windows_preferred"] + case, ["platform.windows_preferred_choice"] + case]
ko = units("ko-KR\0en-US\0\0")
shapes = [
    [False, len(ko), True, len(ko), ko],          # the size question fails
    [True, len(ko), False, len(ko), ko],          # the list fails
    [False, 0, False, 0, ko],
    [True, 0, True, 0, ko],                       # an empty buffer
    [True, 0, True, 5, ko],                       # a written size past the buffer is cut at the buffer
    [True, len(ko), True, 4, ko],                 # a written size inside the list: the first four characters
    [True, len(ko), True, 0, ko],
    [True, len(ko), True, len(ko) + 50, ko],
    [True, 3, True, len(ko), ko],                 # a buffer shorter than what was to be written
    [True, 6, True, 6, ko],                       # exactly the first tag and its NUL
    [True, 100000, True, len(ko), ko],            # a buffer far larger than the list
    [True, 100000, True, 100000, ko],             # the rest of the buffer is NUL
    [True, len(ko) + 2, True, len(ko) + 2, ko + [0x41, 0x42]],
    [True, 7, True, 7, units("ko-KR\0j")],
]
for case in shapes:
    cases += [["platform.windows_preferred"] + case, ["platform.windows_preferred_choice"] + case]
# A lone surrogate: compared by the choice alone.
for lone in ([0xD800], [0xDC00], [0x6B, 0x6F, 0x2D, 0xD83D], [0xD83D, 0x6B, 0x6F], [0x6B, 0x6F, 0xDFFF, 0, 0x6A, 0x61]):
    found = lone + [0, 0x6B, 0x6F, 0]
    cases.append(["platform.windows_preferred_choice", True, len(found), True, len(found), found])
finish(cases, {"platform.windows_preferred": listed, "platform.windows_preferred_choice": chosen})
'''
        done = self.family(script, label="windows-preferred", expect_ops=80)
        answers = [result.get("ok") for case, result in zip(done["cases"], done["results"])
                   if case[0] == "platform.windows_preferred_choice"]
        # The reference itself: a Korean first preference is the Korean catalog; English only where Windows gave nothing
        # or a first language this product has no catalog for.
        self.assertEqual(answers[0], "ko")
        self.assertIn("ko", answers)
        self.assertIn("en", answers)
        RECORD.append("windows preferred UI languages: %d stand-in answers of GetUserPreferredUILanguages give the tag's "
                      "list and the tag's `system` catalog" % len(done["cases"]))
