//! Words a beta added (v0.6.27 betas), English first: hand-written beside the catalogs in `locales/`, which stay
//! copies of the v0.6.26 tag's (`diffs_leaves_words` holds them to it).
//!
//! Every key here has its sentence in each of the 22 languages ([`OWN`]), each language's own words, as the catalogs
//! keep theirs; [`UNTRANSLATED`] lists a key that has only its English yet (none now: seat beta1 translated
//! `reason.channel_not_taken`). Nothing reads a key here with the NULL plug (the standard edition): each is a word of a
//! beta feature.

use crate::l10n::fill;

/// Every beta key with its English sentence (GOAL-FALLBACK-DESIGN section 4).
pub const EN: &[(&str, &str)] = &[
    // P23: the timeline's reason of a Goal channel's continuation taken back (stored as `not_delivered_on_open`).
    (
        "reason.channel_not_taken",
        "Taken back: Codex did not take the continuation in time. It is sent the ordinary way once nothing ran.",
    ),
];

/// Each beta key's sentence in every other language, in the words its catalog uses for the same things (`event.withdraw`
/// for "taken back", the continuation's own name).
pub const OWN: &[(&str, &[(&str, &str)])] = &[(
    "reason.channel_not_taken",
    &[
        (
            "ar",
            "سُحبت: لم يأخذ Codex المتابعة في الوقت المناسب. تُرسل بالطريقة المعتادة بعد التأكد من أن شيئًا لم يُنفَّذ.",
        ),
        (
            "cs",
            "Staženo zpět: Codex pokračování nepřevzal včas. Odešle se běžnou cestou, jakmile je jisté, že nic neproběhlo.",
        ),
        (
            "de",
            "Zurückgezogen: Codex hat die Fortsetzung nicht rechtzeitig übernommen. Sie wird auf dem üblichen Weg gesendet, sobald feststeht, dass nichts lief.",
        ),
        (
            "es",
            "Retirada: Codex no tomó la continuación a tiempo. Se envía por la vía habitual cuando consta que no se ejecutó nada.",
        ),
        (
            "fa",
            "پس گرفته شد: Codex پیام ادامه را به‌موقع برنداشت. وقتی معلوم شد چیزی اجرا نشده، از راه معمول فرستاده می‌شود.",
        ),
        (
            "fr",
            "Retirée : Codex n'a pas pris la relance à temps. Elle est envoyée de la manière habituelle une fois établi que rien n'a été exécuté.",
        ),
        (
            "he",
            "נלקח בחזרה: Codex לא קיבל את הודעת ההמשך בזמן. היא נשלחת בדרך הרגילה ברגע שברור ששום דבר לא רץ.",
        ),
        (
            "hu",
            "Visszavonva: a Codex nem vette át időben a folytatást. A szokásos módon megy el, amint biztos, hogy semmi sem futott le.",
        ),
        (
            "id",
            "Ditarik kembali: Codex tidak mengambil pesan lanjutan tepat waktu. Pesan dikirim dengan cara biasa setelah dipastikan tidak ada yang berjalan.",
        ),
        (
            "it",
            "Ritirata: Codex non ha preso la continuazione in tempo. Viene inviata nel modo consueto una volta accertato che non è partito nulla.",
        ),
        (
            "ja",
            "取り下げ: Codex が時間内に継続メッセージを受け取りませんでした。何も実行されていないことを確かめてから、通常の方法で送信します。",
        ),
        (
            "ko",
            "되돌림: Codex가 이어서 하기를 제때 받지 않았습니다. 아무것도 실행되지 않은 것을 확인한 뒤 평소 방식으로 보냅니다.",
        ),
        (
            "pl",
            "Wycofano: Codex nie przyjął kontynuacji na czas. Zostanie wysłana zwykłą drogą, gdy będzie pewne, że nic nie zostało uruchomione.",
        ),
        (
            "pt-BR",
            "Retirada: o Codex não pegou a continuação a tempo. Ela é enviada do jeito normal assim que se confirma que nada foi executado.",
        ),
        (
            "ru",
            "Отозвано: Codex не принял продолжение вовремя. Оно отправляется обычным путём, как только ясно, что ничего не запустилось.",
        ),
        (
            "th",
            "ดึงกลับแล้ว: Codex ไม่ได้รับข้อความให้ทำต่อทันเวลา จะส่งด้วยวิธีปกติเมื่อแน่ใจว่าไม่มีอะไรทำงาน",
        ),
        (
            "tr",
            "Geri alındı: Codex devam mesajını zamanında almadı. Hiçbir şeyin çalışmadığı kesinleşince olağan yoldan gönderilir.",
        ),
        (
            "uk",
            "Відкликано: Codex не прийняв продовження вчасно. Його буде надіслано звичайним шляхом, щойно стане ясно, що нічого не запустилося.",
        ),
        (
            "vi",
            "Đã rút lại: Codex không nhận tin nhắn tiếp tục kịp thời. Tin nhắn được gửi theo cách thông thường khi chắc chắn không có gì đã chạy.",
        ),
        (
            "zh-CN",
            "已撤回：Codex 未能及时接收续接消息。确认没有任何内容运行后，将按常规方式发送。",
        ),
        (
            "zh-TW",
            "已收回：Codex 未及時接收接續訊息。確認沒有任何內容執行後，會以一般方式送出。",
        ),
    ],
)];

/// The keys still to translate into the other 21 languages.
pub const UNTRANSLATED: &[&str] = &[];

/// A beta key's words in `locale` - its own sentence, English for `en` or a locale no table names - with `fields`
/// filled in.
pub fn text(key: &str, locale: &str, fields: &[(&str, String)]) -> Option<String> {
    let english = EN.iter().find(|(each, _)| *each == key)?.1;
    let own = OWN
        .iter()
        .find(|(each, _)| *each == key)
        .and_then(|(_, table)| table.iter().find(|(each, _)| *each == locale))
        .map_or(english, |(_, sentence)| *sentence);
    Some(fill(own, fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beta_key_is_in_no_catalog_and_has_its_own_words_in_every_language() {
        let english = crate::l10n::catalog("en");
        assert!(UNTRANSLATED.is_empty());
        for (key, sentence) in EN {
            assert!(!english.contains_key(*key), "{key} is in the tag's catalog");
            assert_eq!(text(key, "en", &[]).as_deref(), Some(*sentence));
            let (_, table) = OWN
                .iter()
                .find(|(each, _)| each == key)
                .expect("every beta key has its other languages");
            assert_eq!(table.len(), crate::l10n::LOCALES.len() - 1, "{key}");
            for locale in crate::l10n::LOCALES {
                let said = text(key, locale, &[]).expect("a sentence");
                assert!(!said.trim().is_empty(), "{key} {locale}");
                if *locale != "en" {
                    assert!(
                        table.iter().any(|(each, _)| each == locale),
                        "{key} has no {locale}"
                    );
                    assert_ne!(said, *sentence, "{key} is English in {locale}");
                    // The product's name stays as it is in every language, as each catalog keeps it.
                    assert!(said.contains("Codex"), "{key} {locale}");
                }
            }
        }
        assert_eq!(text("reason.usage_limit", "en", &[]), None);
        assert_eq!(text("reason.usage_limit", "ko", &[]), None);
    }
}
