//! Words a beta added (v0.6.27 betas), English first: hand-written beside the catalogs in `locales/`, which stay
//! copies of the v0.6.26 tag's (`diffs_leaves_words` holds them to it).
//!
//! Two kinds:
//! * [`EN`] - a key with no sentence in any other language yet: [`text`] answers English for every locale until a
//!   translation seat moves the keys into the catalogs (all 22 at once, as every key is), and [`UNTRANSLATED`] lists what
//!   that seat has to do. Nothing reads such a key with the NULL plug (the standard edition): each is a word of a beta
//!   feature.
//! * [`TRANSLATED`] - a key with its sentence in every shipped language, which the Dashboard's strings
//!   ([`crate::interface::catalog`], the bridge's `strings`) carry laid in right after the key it follows ([`lay_in`]);
//!   the Python's catalogs (`src/codex_auto_resume/locales`) have the same key, at the same place, in the same words.
//!   Each is an intended difference from v0.6.26 (tests/rustdiff/intended.json).

use crate::l10n::{Catalog, fill};

/// Every beta key with its English sentence (GOAL-FALLBACK-DESIGN section 4).
pub const EN: &[(&str, &str)] = &[
    // P23: the timeline's reason of a Goal channel's continuation taken back (stored as `not_delivered_on_open`).
    (
        "reason.channel_not_taken",
        "Taken back: Codex did not take the continuation in time. It is sent the ordinary way once nothing ran.",
    ),
];

/// The keys still to translate into the other 21 languages.
pub const UNTRANSLATED: &[&str] = &["reason.channel_not_taken"];

/// A beta word in every shipped language: its key, the catalog key it is laid in after, and each locale's sentence
/// (English first, then `l10n::LOCALES`' order).
pub struct Word {
    pub key: &'static str,
    pub after: &'static str,
    pub texts: &'static [(&'static str, &'static str)],
}

/// The beta words every shipped language has.
pub const TRANSLATED: &[Word] = &[
    // O4 (the owner's audit answer, 2026-11-28): the Dashboard's power card while CAR_NO_POWER_ACTION is set, whose
    // `power-action` offers no action, each with the reason `no_power_action` (gui/SettingsPower.cs).
    Word {
        key: "power.unavailable.no_power_action",
        after: "power.unavailable.privilege",
        texts: &[
            (
                "en",
                "Nothing is offered: CAR_NO_POWER_ACTION is set for this program, so it never puts this PC to sleep or shuts it down.",
            ),
            (
                "ko",
                "쓸 수 있는 동작이 없습니다. 이 프로그램에 CAR_NO_POWER_ACTION이 설정되어 있어, 이 PC를 절전시키거나 종료하는 일이 없습니다.",
            ),
            (
                "ja",
                "選べる動作がありません。このプログラムには CAR_NO_POWER_ACTION が設定されているため、この PC をスリープさせたりシャットダウンしたりすることはありません。",
            ),
            (
                "zh-CN",
                "没有可选的操作：已为此程序设置 CAR_NO_POWER_ACTION，因此它绝不会让此电脑睡眠或关机。",
            ),
            (
                "zh-TW",
                "沒有可選的動作：已為此程式設定 CAR_NO_POWER_ACTION，因此它絕不會讓這台電腦睡眠或關機。",
            ),
            (
                "es",
                "No se ofrece nada: CAR_NO_POWER_ACTION está definida para este programa, así que nunca suspende ni apaga este PC.",
            ),
            (
                "de",
                "Nichts wird angeboten: Für dieses Programm ist CAR_NO_POWER_ACTION gesetzt, daher versetzt es diesen PC nie in den Energiesparmodus und fährt ihn nie herunter.",
            ),
            (
                "fr",
                "Rien n'est proposé : CAR_NO_POWER_ACTION est défini pour ce programme, il ne met donc jamais ce PC en veille et ne l'arrête jamais.",
            ),
            (
                "pt-BR",
                "Nada é oferecido: CAR_NO_POWER_ACTION está definida para este programa, então ele nunca suspende nem desliga este PC.",
            ),
            (
                "ru",
                "Ничего не доступно: для этой программы задана переменная CAR_NO_POWER_ACTION, поэтому она никогда не переводит этот компьютер в сон и не завершает его работу.",
            ),
            (
                "it",
                "Non è disponibile nulla: CAR_NO_POWER_ACTION è impostata per questo programma, quindi non sospende né arresta mai questo PC.",
            ),
            (
                "tr",
                "Hiçbir şey sunulmuyor: Bu program için CAR_NO_POWER_ACTION ayarlı, bu yüzden bu bilgisayarı asla uyutmaz veya kapatmaz.",
            ),
            (
                "pl",
                "Nic nie jest dostępne: dla tego programu ustawiono CAR_NO_POWER_ACTION, więc nigdy nie usypia ani nie zamyka tego komputera.",
            ),
            (
                "uk",
                "Нічого не доступно: для цієї програми задано змінну CAR_NO_POWER_ACTION, тому вона ніколи не переводить цей ПК у сон і не завершує його роботу.",
            ),
            (
                "vi",
                "Không có lựa chọn nào: CAR_NO_POWER_ACTION đã được đặt cho chương trình này, nên nó không bao giờ đưa PC này vào chế độ ngủ hoặc tắt máy.",
            ),
            (
                "id",
                "Tidak ada yang ditawarkan: CAR_NO_POWER_ACTION disetel untuk program ini, jadi program ini tidak pernah menidurkan atau mematikan PC ini.",
            ),
            (
                "ar",
                "لا شيء معروض: المتغير CAR_NO_POWER_ACTION مضبوط لهذا البرنامج، لذا لا يُدخل هذا الكمبيوتر في السكون ولا يوقف تشغيله أبدًا.",
            ),
            (
                "he",
                "שום דבר לא מוצע: CAR_NO_POWER_ACTION מוגדר לתוכנה הזו, ולכן היא אף פעם לא מעבירה את המחשב הזה לשינה ולא מכבה אותו.",
            ),
            (
                "fa",
                "گزینه‌ای در دسترس نیست: CAR_NO_POWER_ACTION برای این برنامه تنظیم شده است، پس هرگز این رایانه را نمی‌خواباند یا خاموش نمی‌کند.",
            ),
            (
                "cs",
                "Nic se nenabízí: pro tento program je nastavena proměnná CAR_NO_POWER_ACTION, takže tento počítač nikdy neuspí ani nevypne.",
            ),
            (
                "hu",
                "Semmi sem választható: ennél a programnál be van állítva a CAR_NO_POWER_ACTION, ezért soha nem helyezi alvó állapotba és nem állítja le ezt a számítógépet.",
            ),
            (
                "th",
                "ไม่มีตัวเลือกใด: มีการตั้งค่า CAR_NO_POWER_ACTION ไว้สำหรับโปรแกรมนี้ จึงจะไม่สั่งให้พีซีเครื่องนี้สลีปหรือปิดเครื่องเลย",
            ),
        ],
    },
];

/// A beta key's words in `locale` - a translated word's own sentence (English where `locale` is not shipped), an
/// untranslated one's English in every locale - with `fields` filled in.
pub fn text(key: &str, locale: &str, fields: &[(&str, String)]) -> Option<String> {
    if let Some(word) = TRANSLATED.iter().find(|word| word.key == key) {
        let found = word.texts.iter().find(|(each, _)| *each == locale);
        let (_, sentence) = found.unwrap_or(&word.texts[0]);
        return Some(fill(sentence, fields));
    }
    EN.iter()
        .find(|(each, _)| *each == key)
        .map(|(_, sentence)| fill(sentence, fields))
}

/// Every translated beta word laid into `catalog` (the catalog of `locale`) right after the key it follows; a catalog
/// without that key gets it at the end.
pub fn lay_in(locale: &str, catalog: &mut Catalog) {
    for word in TRANSLATED {
        let Some(sentence) = text(word.key, locale, &[]) else {
            continue;
        };
        catalog.shift_remove(word.key);
        match catalog.get_index_of(word.after) {
            Some(at) => {
                catalog.shift_insert(at + 1, word.key.to_owned(), sentence);
            }
            None => {
                catalog.insert(word.key.to_owned(), sentence);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beta_key_is_english_everywhere_and_in_no_catalog_yet() {
        let english = crate::l10n::catalog("en");
        for (key, sentence) in EN {
            assert!(!english.contains_key(*key), "{key} is in the tag's catalog");
            assert!(UNTRANSLATED.contains(key));
            for locale in crate::l10n::LOCALES {
                assert_eq!(text(key, locale, &[]).as_deref(), Some(*sentence));
            }
        }
        assert_eq!(UNTRANSLATED.len(), EN.len());
        assert_eq!(text("reason.usage_limit", "en", &[]), None);
    }

    #[test]
    fn a_translated_word_has_every_language_in_its_own_words_and_no_catalog_has_it() {
        for word in TRANSLATED {
            let locales: Vec<&str> = word.texts.iter().map(|(locale, _)| *locale).collect();
            assert_eq!(
                locales,
                crate::l10n::LOCALES,
                "{}: every shipped language, English first",
                word.key
            );
            let english = word.texts[0].1;
            for (locale, sentence) in word.texts {
                assert!(!sentence.trim().is_empty(), "{} {locale}", word.key);
                if *locale != "en" {
                    assert_ne!(
                        *sentence, english,
                        "{} {locale}: English left in another language",
                        word.key
                    );
                }
                assert_eq!(text(word.key, locale, &[]).as_deref(), Some(*sentence));
                let catalog = crate::l10n::catalog(locale);
                assert!(
                    !catalog.contains_key(word.key),
                    "{} is in the tag's {locale} catalog",
                    word.key
                );
                assert!(
                    catalog.contains_key(word.after),
                    "{} follows {}",
                    word.key,
                    word.after
                );
            }
            assert_eq!(text(word.key, "xx", &[]).as_deref(), Some(english));
            assert!(!EN.iter().any(|(key, _)| *key == word.key));
            assert!(!UNTRANSLATED.contains(&word.key));
        }
    }

    #[test]
    fn lay_in_puts_the_word_right_after_its_key_once() {
        let mut catalog = crate::l10n::catalog("ko");
        let before = catalog.len();
        lay_in("ko", &mut catalog);
        lay_in("ko", &mut catalog);
        assert_eq!(catalog.len(), before + TRANSLATED.len());
        for word in TRANSLATED {
            let at = catalog.get_index_of(word.after).unwrap();
            let (key, sentence) = catalog.get_index(at + 1).unwrap();
            assert_eq!(key, word.key);
            assert_eq!(
                Some(sentence.as_str()),
                text(word.key, "ko", &[]).as_deref()
            );
        }
        let mut bare = Catalog::new();
        lay_in("en", &mut bare);
        assert_eq!(bare.len(), TRANSLATED.len());
    }
}
