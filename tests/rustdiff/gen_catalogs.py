"""Copy the product's 22 catalogs into car-words, where Rust embeds them (`include_str!`).

    python -X utf8 tests/rustdiff/gen_catalogs.py --write | --check

The Rust workspace builds from an archive of `rust/` alone (the edition rebuild check), so the catalogs it speaks
are copies of this checkout's `src/codex_auto_resume/locales/` (LF; the Python catalogs are the canonical ones, the
words seat's text). They are the reference tag's catalogs except for `AMENDED`: the nine values the beta adds or
extends (NU13's "Worked here", NU11's "Send route", the Compatible meaning's one sentence). `--check` fails when a
copy is not the checkout's file, and when a checkout catalog differs from the tag's anywhere else - in a key, in a
value, in the order of the keys - so a catalog that moves past the amendment stays a finding. The words diff
(diffs_leaves_words.py) compares what Rust embeds with the tag's files; its only differences are these nine values,
named in intended.json (NU13-meaning-compatible). One sentence more differs from the checkout's catalogs
(NOPY below): the copies drop the first-run hint's Python clause, the checkout's src/ keeps the tag's. And a key
car-words' beta.rs lays in (its TRANSLATED words, the Python catalogs holding the same key at the same place) is left
out of the copies: beta.rs carries it, as it did before the nine amended values came into the copies.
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


BETA = ROOT / "rust" / "crates" / "car-words" / "src" / "beta.rs"


def laid_in() -> list[str]:
    """The keys car-words' beta.rs lays into the catalogs itself (`TRANSLATED`'s `key: "..."`)."""
    import re
    text = BETA.read_text(encoding="utf-8")
    return re.findall(r'^\s+key: "([^"]+)",$', text[text.index("pub const TRANSLATED"):], re.M)


def without_laid_in(name: str, data: bytes) -> bytes:
    """The checkout's catalog text without the lines of the keys beta.rs lays in, and nothing else changed."""
    text = data.decode("utf-8")
    for key in laid_in():
        line = '  "%s": %s,\n' % (key, json.dumps(json.loads(text)[key], ensure_ascii=False))
        if text.count(line) != 1:
            raise SystemExit("%s: %s is not one line gen_catalogs knows" % (name, key))
        text = text.replace(line, "")
    return text.encode("utf-8")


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
        checkout = without_laid_in(each.name, ours.read_bytes().replace(b"\r\n", b"\n"))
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
