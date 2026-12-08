"""Copy the tag's 22 catalogs into car-words, where Rust embeds them (`include_str!`).

    python -X utf8 tests/rustdiff/gen_catalogs.py --write | --check

The Rust workspace builds from an archive of `rust/` alone (the edition rebuild check), so the catalogs it speaks
are copies, taken from the reference tag's `src/codex_auto_resume/locales/` as `git archive` holds them (LF). The
words diff (diffs_leaves_words.py) compares what Rust embeds with the tag's files text for text, so a catalog that
changes in Python fails it until this is run again. One sentence is the exception (NOPY below).
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "rust" / "crates" / "car-words" / "locales"

# nopy (maintainer, 2026-12-06, "응"): the first-run hint no longer names Python, in any language. The ONE text in which these
# copies differ from the tag's catalogs: each sentence is the tag's own with only its Python clause dropped (the rest
# unchanged, the list joiner mended). src/ stays the reference and is never edited; the copy is the tag's text with this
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
        wanted = with_nopy(each.stem, each.read_bytes().replace(b"\r\n", b"\n"))
        path = TARGET / each.name
        if args.write:
            TARGET.mkdir(parents=True, exist_ok=True)
            path.write_bytes(wanted)
        elif not path.is_file() or path.read_bytes() != wanted:
            print("%s differs from %s's: run gen_catalogs.py --write" % (path.relative_to(ROOT), reference.TAG))
            status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
