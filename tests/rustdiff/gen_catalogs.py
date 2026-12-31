"""Copy the product's 22 catalogs into car-words, where Rust embeds them (`include_str!`).

    python -X utf8 tests/rustdiff/gen_catalogs.py --write | --check

The Rust workspace builds from an archive of `src/rust/` alone (the edition rebuild check), so the catalogs it speaks
are copies of this checkout's `src/codex_auto_resume/locales/` (LF; the Python catalogs are the canonical ones, the
words seat's text). They have the reference tag's keys, in its order, except for `AMENDED`: the nine values the beta adds or
extends (NU13's "Worked here", NU11's "Send route", the Compatible meaning's one sentence) and the four words the
v0.6.27 betas kept in car-words' beta.rs until seat catjson moved them into the catalogs (`MOVED`; the maintainer,
2026-12-09: one source per language, the JSON catalogs). `--check` fails when a copy is not the checkout's file, and
when a checkout catalog differs from the tag's anywhere else in a key or in the order of the keys. A value may differ:
v0.6.29 took a review of every translation and of the English sentences against the code (seat l10n), and what holds a
value from then on is scripts/build/l10n.py's basis (each translation made from the English as it is) and the words diff
(diffs_leaves_words.py): it compares what Rust embeds with the tag's files, and its only differences are these values,
named in intended.json (NU13-meaning-compatible, catjson-moved-words; l10n-reviewed-words, by a digest per language). One sentence more differs from the checkout's catalogs (NOPY below): the copies drop the
first-run hint's Python clause, the checkout's src/ keeps the tag's. Every other key and text of a copy is the
checkout's, in the same place (tests/test_catalog_copies.py).
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "src" / "rust" / "crates" / "car-words" / "locales"
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
# The keys the beta adds to every catalog, and the one it extends (NU11-13-DESIGN 1.8 and 3.4).
AMENDED = ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning", "compat.route",
           "compat.route.queue", "compat.route.app_server", "compat.route.meaning", "compat.meaning.COMPATIBLE")
# The words the v0.6.27 betas had kept in car-words' beta.rs (O4's turned-off power line, P23's taken-back reason, NU5's
# unknown-label lines), moved into every catalog by seat catjson, each right after the last key of its family
# (power.unavailable.no_power_action where beta.rs laid it into the Dashboard's strings). Amended keys as NU13's are.
MOVED = ("power.unavailable.no_power_action", "reason.channel_not_taken", "selfcheck.unknown_label",
         "selfcheck.unknown_label.pointer")
AMENDED += MOVED
# Seat setupsmall (the maintainer's decisions 6 of 2026-12-10, DECISIONS.md "The maintainer's answers to the waiting list"):
# the setup window's words for the uninstall's wait on Codex and for a plugin it left registered, added to every catalog
# right after their families' keys (installer.step.unregister, installer.steps.unregister, installer.done.started_again).
SETUP_WORDS = ("installer.step.codex_wait", "installer.steps.codex_wait", "installer.done.plugin_left")
# Seat setupfive (v0.6.27-beta.6; the beta.2 live acceptance's second round, note 4): the Options page's line for a
# reinstall over an advanced installation's kept choices, right after installer.options.advanced_help.
SETUP_WORDS += ("installer.options.advanced_help_kept",)
# Seat inst (v0.6.28, issue #80): the Finish page's sentence where a security program may have stopped or removed one of our
# programs, right after installer.done.plugin_left. The setup window alone says it.
SETUP_WORDS += ("installer.done.blocked",)
# v0.6.30: what the Dashboard says when it holds an install back because Settings is not saved, right after
# installer.done.not_started, which it said until then. The Dashboard alone says it.
SETUP_WORDS += ("installer.done.unsaved",)
# v0.6.31: an installation somebody else, or other options, had begun is finished with the installer the sentence names,
# right after installer.done.blocked. The setup window alone says it.
SETUP_WORDS += ("installer.done.continue_with",)
# The Dashboard asks before closing with unsaved changes.
SETUP_WORDS += ("dashboard.close.unsaved", "dashboard.close.keep", "dashboard.close.discard")
AMENDED += SETUP_WORDS
# Seat hist76 (v0.6.27-beta.8; DECISIONS.md "Discussion #76 goes into beta.8"): History's filter row - its three "all"
# choices, Clear filters, the last day's range and the line for a list the filters have emptied - added to every catalog
# right after history.empty. The Dashboard alone says them; the core never does.
HISTORY_WORDS = ("history.filter.all_conversations", "history.filter.all_kinds", "history.filter.all_outcomes",
                 "history.filter.clear", "history.filter.day", "history.filter.none")
# Seat histrange (v0.6.27; the maintainer 2026-12-15: History's date filter takes a period of the person's own, set in a
# pop-up): the date filter's Custom... and the words it says a period in, and the Custom period dialog's title, its two
# choices, their inputs' names and units, the line that refuses a first day after the last and Apply - in key order among
# History's filter words. The Dashboard alone says them.
HISTORY_WORDS += tuple("history.filter." + _word for _word in (
    "apply", "count", "custom", "days", "from", "last", "last_days", "last_days_one", "last_hours", "last_hours_one",
    "period", "range", "range_refused", "to"))
AMENDED += HISTORY_WORDS
# Seat logs76 (v0.6.27-beta.8, Discussion #76; the maintainer's "0.6.27 beta.8에 같이 넣자", 2026-12-14): a feature card's View
# logs... button, right after the Log dialog's own words (logs.note).
LOGS76_WORDS = ("logs.view",)
AMENDED += LOGS76_WORDS
# Seat memnow (v0.6.27; the maintainer 2026-12-16: a peak alone reads as if the watcher used that much all the time): the
# Dashboard's Diagnostics row for what the watcher holds now, right after its peak (diag.memory_peak). The Dashboard alone says it.
MEMNOW_WORDS = ("diag.memory_now",)
AMENDED += MEMNOW_WORDS
# UI Automation ItemStatus for sortable column headings.
SORT_WORDS = ("sort.ascending", "sort.descending", "sort.default")
AMENDED += SORT_WORDS
AGENT_WORDS = ("field.allow_agent_created_threads", "help.allow_agent_created_threads")
AMENDED += AGENT_WORDS
# Diagnostics names only the kinds read through Codex while their own database checks fail.
READ_WORDS = ("compat.read.documented", "compat.read.history", "compat.read.queue")
AMENDED += READ_WORDS


def apart_from_amended(name: str, wanted: bytes, tagged: bytes) -> list[str]:
    """What differs between the keys of the checkout's catalog and the tag's beside AMENDED: nothing, when the catalog has
    the tag's keys in the tag's order with those added. A value changed in place is no finding."""
    ours, theirs = json.loads(wanted.decode("utf-8")), json.loads(tagged.decode("utf-8"))
    found = ["%s lacks the amended key %s" % (name, key) for key in AMENDED if key not in ours]
    kept = [key for key in ours if key not in AMENDED]
    old = [key for key in theirs if key not in AMENDED]
    if kept != old:
        found.append("%s differs from the tag's keys beside the amended ones (%d only here, %d only there, or the order)" % (
            name, len(set(kept) - set(old)), len(set(old) - set(kept))))
    return found


# nopy (maintainer, 2026-12-06, "응"): the first-run hint no longer names Python, in any language. The ONE text in which these
# copies differ from the tag's catalogs: each sentence is the tag's own with only its Python clause dropped (the rest
# unchanged, the list joiner mended). src/ stays the reference and is never edited; the copy is the checkout's text with this
# key's line replaced, so `--check` and `--write` agree, and the words diff meets the difference as the intended entry
# nopy-not-installed-hint (tests/rustdiff/intended.json).
NOPY_KEY = "msg.not_installed_hint"
NOPY = {
    "ar": "لا حاجة إلى أي شيء آخر أولًا: لا صلاحيات المسؤول ولا تنزيل يدوي.",
    "cs": "Nic dalšího není předem potřeba: žádná oprávnění správce ani ruční stahování.",
    "de": "Vorher ist nichts weiter nötig: keine Administratorrechte und kein manueller Download.",
    "en": "Nothing else is needed first: no administrator rights and no manual download.",
    "es": "No hace falta nada más antes: ni permisos de administrador, ni descargas manuales.",
    "fa": "پیش‌نیاز دیگری ندارد: نه دسترسی مدیر و نه دانلود دستی.",
    "fr": "Rien d'autre n'est nécessaire au préalable : ni droits d'administrateur, ni téléchargement manuel.",
    "he": "אין צורך בשום דבר אחר קודם: לא בהרשאות מנהל ולא בהורדה ידנית.",
    "hu": "Előtte semmi más nem kell: sem rendszergazdai jog, sem kézi letöltés.",
    "id": "Tidak ada hal lain yang diperlukan terlebih dahulu: tanpa hak administrator dan tanpa unduhan manual.",
    "it": "Non serve altro prima: niente diritti di amministratore e nessun download manuale.",
    "ja": "事前に必要なものはありません。管理者権限も、手動でのダウンロードも不要です。",
    "ko": "먼저 준비할 것은 없습니다. 관리자 권한도, 수동 다운로드도 필요하지 않습니다.",
    "pl": "Wcześniej nie jest potrzebne nic więcej: ani uprawnienia administratora, ani ręczne pobieranie.",
    "pt-BR": "Não é preciso mais nada antes: nem direitos de administrador, nem download manual.",
    "ru": "Больше ничего заранее не нужно: ни прав администратора, ни ручной загрузки.",
    "th": "ไม่ต้องเตรียมสิ่งอื่นก่อน: ไม่ต้องมีสิทธิ์ผู้ดูแลระบบ และไม่ต้องดาวน์โหลดเอง",
    "tr": "Öncesinde başka hiçbir şey gerekmez: yönetici hakları veya elle indirme gerekmez.",
    "uk": "Спершу більше нічого не потрібно: ні прав адміністратора, ні завантаження вручну.",
    "vi": "Không cần chuẩn bị gì khác trước: không cần quyền quản trị và không cần tải xuống thủ công.",
    "zh-CN": "无需事先做任何其他准备：不需要管理员权限，也不需要手动下载。",
    "zh-TW": "不需要事先準備其他東西：不需要系統管理員權限，也不需要手動下載。",
}


def with_nopy(locale: str, data: bytes) -> bytes:
    """The tag's catalog text with msg.not_installed_hint's line replaced by NOPY's sentence, and nothing else changed."""
    text = data.decode("utf-8")
    was = '"%s": %s' % (NOPY_KEY, json.dumps(json.loads(text)[NOPY_KEY], ensure_ascii=False))
    if text.count(was) != 1:
        raise SystemExit("%s: the tag's %s is not one line gen_catalogs knows" % (locale, NOPY_KEY))
    return text.replace(was, '"%s": %s' % (NOPY_KEY, json.dumps(NOPY[locale], ensure_ascii=False))).encode("utf-8")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    sys.path[:] = [entry for entry in sys.path if Path(entry or ".").resolve() != Path(__file__).resolve().parent]
    sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
    from rustdiff import reference
    source = reference.raw() / "codex_auto_resume" / "locales"
    status = 0
    for each in sorted(source.glob("*.json")):
        ours = LOCALES / each.name
        if not ours.is_file():
            print("%s is not in this checkout's locales" % each.name)
            status = 1
            continue
        checkout = ours.read_bytes().replace(b"\r\n", b"\n")
        wanted = with_nopy(each.stem, checkout)
        path = TARGET / each.name
        if args.write:
            TARGET.mkdir(parents=True, exist_ok=True)
            path.write_bytes(wanted)
        elif not path.is_file() or path.read_bytes() != wanted:
            print("%s differs from this checkout's %s: run gen_catalogs.py --write" % (path.relative_to(ROOT),
                                                                                       ours.relative_to(ROOT)))
            status = 1
        for line in apart_from_amended(each.name, checkout, each.read_bytes().replace(b"\r\n", b"\n")):
            print(line)
            status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
