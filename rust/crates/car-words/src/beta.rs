//! Words a beta added (v0.6.27 betas), English first: hand-written beside the catalogs in `locales/`, which stay
//! copies of the v0.6.26 tag's (`diffs_leaves_words` holds them to it).
//!
//! Two kinds:
//! * [`EN`] - a key with its English sentence and, in [`OWN`], its sentence in each of the other 21 languages, each
//!   language's own words, as the catalogs keep theirs; [`UNTRANSLATED`] lists a key that has only its English yet
//!   (none now: seat beta1 translated `reason.channel_not_taken`). The goal's keys are a beta feature's and nothing
//!   reads them with the NULL plug (the standard edition); `selfcheck.unknown_label` (NU5) is read by both editions,
//!   the `.pointer` form only where the edition has a capability that takes such conversations up.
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
    // NU5 (beta.2): the self-check's line for a label of Codex's this version does not know, and the advanced edition's,
    // which points to the capability that takes such conversations up.
    (
        "selfcheck.unknown_label",
        "Codex marks some of your conversations in a way this version does not know: {kind} {word} ({n} in the last day). They are not recovered.",
    ),
    (
        "selfcheck.unknown_label.pointer",
        "Codex marks some of your conversations in a way this version does not know: {kind} {word} ({n} in the last day). They are not recovered. To take them up, turn on “Recover every conversation but Codex's own” under Advanced.",
    ),
];

/// Each beta key's sentence in every other language, in the words its catalog uses for the same things (`event.withdraw`
/// for "taken back", the continuation's own name).
pub const OWN: &[(&str, &[(&str, &str)])] = &[
    (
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
    ),
    (
        "selfcheck.unknown_label",
        &[
            (
                "ar",
                "يضع Codex علامة على بعض محادثاتك بطريقة لا يعرفها هذا الإصدار: {kind} {word} ({n} في آخر يوم). لا تُجرى لها استعادة.",
            ),
            (
                "cs",
                "Codex označuje některé z vašich konverzací způsobem, který tato verze nezná: {kind} {word} ({n} za poslední den). Neobnovují se.",
            ),
            (
                "de",
                "Codex kennzeichnet einige Ihrer Unterhaltungen auf eine Weise, die diese Version nicht kennt: {kind} {word} ({n} am letzten Tag). Sie werden nicht wiederhergestellt.",
            ),
            (
                "es",
                "Codex marca algunas de tus conversaciones de una forma que esta versión no conoce: {kind} {word} ({n} en el último día). No se recuperan.",
            ),
            (
                "fa",
                "Codex برخی از گفتگوهای شما را به شیوه‌ای نشان‌گذاری می‌کند که این نسخه نمی‌شناسد: {kind} {word} ({n} در روز گذشته). بازیابی نمی‌شوند.",
            ),
            (
                "fr",
                "Codex marque certaines de vos conversations d'une façon que cette version ne connaît pas : {kind} {word} ({n} au cours du dernier jour). Elles ne sont pas récupérées.",
            ),
            (
                "he",
                "Codex מסמן חלק מהשיחות שלך בדרך שהגרסה הזו לא מכירה: {kind} {word} ({n} ביום האחרון). הן לא משוחזרות.",
            ),
            (
                "hu",
                "A Codex a beszélgetései egy részét olyan módon jelöli meg, amelyet ez a verzió nem ismer: {kind} {word} ({n} az elmúlt napon). Ezek nem kerülnek helyreállításra.",
            ),
            (
                "id",
                "Codex menandai sebagian percakapan Anda dengan cara yang tidak dikenal versi ini: {kind} {word} ({n} dalam sehari terakhir). Percakapan ini tidak dipulihkan.",
            ),
            (
                "it",
                "Codex contrassegna alcune delle tue conversazioni in un modo che questa versione non conosce: {kind} {word} ({n} nell'ultimo giorno). Non vengono recuperate.",
            ),
            (
                "ja",
                "Codex が、このバージョンの知らない方法で一部の会話に印を付けています: {kind} {word}（過去 1 日で {n} 件）。復旧の対象にはなりません。",
            ),
            (
                "ko",
                "Codex가 이 버전이 모르는 방식으로 일부 대화에 표시를 했습니다: {kind} {word} (지난 하루 동안 {n}건). 복구하지 않습니다.",
            ),
            (
                "pl",
                "Codex oznacza niektóre z Twoich rozmów w sposób, którego ta wersja nie zna: {kind} {word} ({n} w ciągu ostatniego dnia). Nie są odzyskiwane.",
            ),
            (
                "pt-BR",
                "O Codex marca algumas das suas conversas de um jeito que esta versão não conhece: {kind} {word} ({n} no último dia). Elas não são recuperadas.",
            ),
            (
                "ru",
                "Codex помечает некоторые ваши беседы способом, которого эта версия не знает: {kind} {word} ({n} за последние сутки). Они не восстанавливаются.",
            ),
            (
                "th",
                "Codex ทำเครื่องหมายบางการสนทนาของคุณด้วยวิธีที่เวอร์ชันนี้ไม่รู้จัก: {kind} {word} ({n} ครั้งในหนึ่งวันที่ผ่านมา) จะไม่มีการกู้คืนให้",
            ),
            (
                "tr",
                "Codex bazı sohbetlerinizi bu sürümün bilmediği bir biçimde işaretliyor: {kind} {word} (son bir günde {n}). Kurtarılmazlar.",
            ),
            (
                "uk",
                "Codex позначає деякі ваші розмови способом, якого ця версія не знає: {kind} {word} ({n} за останню добу). Їх не відновлюють.",
            ),
            (
                "vi",
                "Codex đánh dấu một số cuộc trò chuyện của bạn theo cách mà phiên bản này không biết: {kind} {word} ({n} trong một ngày qua). Các cuộc này không được khôi phục.",
            ),
            (
                "zh-CN",
                "Codex 以此版本不了解的方式标记了您的部分对话：{kind} {word}（过去一天内 {n} 个）。不会对其进行恢复。",
            ),
            (
                "zh-TW",
                "Codex 以此版本不了解的方式標記了您的部分對話：{kind} {word}（過去一天內 {n} 個）。不會對其進行復原。",
            ),
        ],
    ),
    (
        "selfcheck.unknown_label.pointer",
        &[
            (
                "ar",
                "يضع Codex علامة على بعض محادثاتك بطريقة لا يعرفها هذا الإصدار: {kind} {word} ({n} في آخر يوم). لا تُجرى لها استعادة. لتشملها الاستعادة، فعّل «استعادة كل المحادثات عدا محادثات Codex نفسه» ضمن «متقدم».",
            ),
            (
                "cs",
                "Codex označuje některé z vašich konverzací způsobem, který tato verze nezná: {kind} {word} ({n} za poslední den). Neobnovují se. Aby se obnovovaly, zapněte „Obnovovat všechny konverzace kromě vlastních konverzací Codexu“ v části Upřesnit.",
            ),
            (
                "de",
                "Codex kennzeichnet einige Ihrer Unterhaltungen auf eine Weise, die diese Version nicht kennt: {kind} {word} ({n} am letzten Tag). Sie werden nicht wiederhergestellt. Damit sie aufgenommen werden, „Jede Unterhaltung außer denen von Codex selbst wiederherstellen“ unter „Erweitert“ einschalten.",
            ),
            (
                "es",
                "Codex marca algunas de tus conversaciones de una forma que esta versión no conoce: {kind} {word} ({n} en el último día). No se recuperan. Para incluirlas, activa «Recuperar todas las conversaciones menos las del propio Codex» en Avanzado.",
            ),
            (
                "fa",
                "Codex برخی از گفتگوهای شما را به شیوه‌ای نشان‌گذاری می‌کند که این نسخه نمی‌شناسد: {kind} {word} ({n} در روز گذشته). بازیابی نمی‌شوند. برای بازیابی آن‌ها، «بازیابی همهٔ گفتگوها به‌جز گفتگوهای داخلی Codex» را در بخش «پیشرفته» روشن کنید.",
            ),
            (
                "fr",
                "Codex marque certaines de vos conversations d'une façon que cette version ne connaît pas : {kind} {word} ({n} au cours du dernier jour). Elles ne sont pas récupérées. Pour les prendre en charge, activez « Récupérer toutes les conversations sauf celles de Codex lui-même » dans Avancé.",
            ),
            (
                "he",
                "Codex מסמן חלק מהשיחות שלך בדרך שהגרסה הזו לא מכירה: {kind} {word} ({n} ביום האחרון). הן לא משוחזרות. כדי שישוחזרו, הפעל את “לשחזר כל שיחה חוץ מאלה של Codex עצמו” תחת “מתקדם”.",
            ),
            (
                "hu",
                "A Codex a beszélgetései egy részét olyan módon jelöli meg, amelyet ez a verzió nem ismer: {kind} {word} ({n} az elmúlt napon). Ezek nem kerülnek helyreállításra. Ha helyre szeretné állítani őket, kapcsolja be a „Minden beszélgetés helyreállítása a Codex sajátjai kivételével” beállítást a Speciális részben.",
            ),
            (
                "id",
                "Codex menandai sebagian percakapan Anda dengan cara yang tidak dikenal versi ini: {kind} {word} ({n} dalam sehari terakhir). Percakapan ini tidak dipulihkan. Agar ikut dipulihkan, aktifkan “Pulihkan setiap percakapan kecuali milik Codex sendiri” di Tingkat lanjut.",
            ),
            (
                "it",
                "Codex contrassegna alcune delle tue conversazioni in un modo che questa versione non conosce: {kind} {word} ({n} nell'ultimo giorno). Non vengono recuperate. Per includerle, attiva «Recuperare ogni conversazione tranne quelle di Codex stesso» in Avanzate.",
            ),
            (
                "ja",
                "Codex が、このバージョンの知らない方法で一部の会話に印を付けています: {kind} {word}（過去 1 日で {n} 件）。復旧の対象にはなりません。対象にするには、詳細設定の「Codex 自身の会話以外のすべての会話を復旧する」をオンにしてください。",
            ),
            (
                "ko",
                "Codex가 이 버전이 모르는 방식으로 일부 대화에 표시를 했습니다: {kind} {word} (지난 하루 동안 {n}건). 복구하지 않습니다. 복구하려면 고급에서 “Codex 자체 대화를 뺀 모든 대화 복구하기”를 켜세요.",
            ),
            (
                "pl",
                "Codex oznacza niektóre z Twoich rozmów w sposób, którego ta wersja nie zna: {kind} {word} ({n} w ciągu ostatniego dnia). Nie są odzyskiwane. Aby je odzyskiwać, włącz „Odzyskuj każdą rozmowę oprócz tych należących do samego Codex” w sekcji Zaawansowane.",
            ),
            (
                "pt-BR",
                "O Codex marca algumas das suas conversas de um jeito que esta versão não conhece: {kind} {word} ({n} no último dia). Elas não são recuperadas. Para incluí-las, ative “Recuperar todas as conversas, menos as do próprio Codex” em Avançado.",
            ),
            (
                "ru",
                "Codex помечает некоторые ваши беседы способом, которого эта версия не знает: {kind} {word} ({n} за последние сутки). Они не восстанавливаются. Чтобы их восстанавливать, включите «Восстанавливать все беседы, кроме собственных бесед Codex» в разделе «Расширенные».",
            ),
            (
                "th",
                "Codex ทำเครื่องหมายบางการสนทนาของคุณด้วยวิธีที่เวอร์ชันนี้ไม่รู้จัก: {kind} {word} ({n} ครั้งในหนึ่งวันที่ผ่านมา) จะไม่มีการกู้คืนให้ หากต้องการให้กู้คืน ให้เปิด “กู้คืนทุกการสนทนายกเว้นของ Codex เอง” ใน “ขั้นสูง”",
            ),
            (
                "tr",
                "Codex bazı sohbetlerinizi bu sürümün bilmediği bir biçimde işaretliyor: {kind} {word} (son bir günde {n}). Kurtarılmazlar. Kurtarılmaları için Gelişmiş bölümünde “Codex'in kendi sohbetleri dışındaki her sohbeti kurtar” seçeneğini açın.",
            ),
            (
                "uk",
                "Codex позначає деякі ваші розмови способом, якого ця версія не знає: {kind} {word} ({n} за останню добу). Їх не відновлюють. Щоб їх відновлювати, увімкніть «Відновлювати всі розмови, окрім власних розмов Codex» у розділі «Додатково».",
            ),
            (
                "vi",
                "Codex đánh dấu một số cuộc trò chuyện của bạn theo cách mà phiên bản này không biết: {kind} {word} ({n} trong một ngày qua). Các cuộc này không được khôi phục. Để khôi phục chúng, hãy bật “Khôi phục mọi cuộc trò chuyện trừ những cuộc của chính Codex” trong Nâng cao.",
            ),
            (
                "zh-CN",
                "Codex 以此版本不了解的方式标记了您的部分对话：{kind} {word}（过去一天内 {n} 个）。不会对其进行恢复。如需恢复，请在“高级”中开启“恢复除 Codex 自己之外的所有对话”。",
            ),
            (
                "zh-TW",
                "Codex 以此版本不了解的方式標記了您的部分對話：{kind} {word}（過去一天內 {n} 個）。不會對其進行復原。如需復原，請在「進階」中開啟「復原除 Codex 自己之外的所有對話」。",
            ),
        ],
    ),
];

/// The keys still to translate into the other 21 languages.
pub const UNTRANSLATED: &[&str] = &[];

/// NU5: the self-check's line for a label of Codex's this version does not know, in `locale`: `kind` (`thread_source` or
/// `originator`) and `word` kept one run each, and `count` (how many conversations in the last day). With `pointer`, the
/// advanced edition's, which says which capability takes such conversations up. The product's own words only: a word
/// is a kind and a plain word `domain/skips.py` made, never a conversation's text.
pub fn label_text(locale: &str, kind: &str, word: &str, count: i64, pointer: bool) -> String {
    let key = if pointer {
        "selfcheck.unknown_label.pointer"
    } else {
        "selfcheck.unknown_label"
    };
    let run = |text: &str| crate::l10n::embedded(&car_machine::json::Value::from(text), locale);
    text(
        key,
        locale,
        &[
            ("kind", run(kind)),
            ("word", run(word)),
            ("n", run(&count.to_string())),
        ],
    )
    .unwrap_or_default()
}

/// A beta word in every shipped language: its key, the catalog key it is laid in after, and each locale's sentence
/// (English first, then `l10n::LOCALES`' order).
pub struct Word {
    pub key: &'static str,
    pub after: &'static str,
    pub texts: &'static [(&'static str, &'static str)],
}

/// The beta words every shipped language has.
pub const TRANSLATED: &[Word] = &[
    // O4 (the maintainer's audit answer, 2026-11-28): the Dashboard's power card while CAR_NO_POWER_ACTION is set, whose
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

/// A beta key's words in `locale` - a [`TRANSLATED`] word's own sentence (English where `locale` is not shipped), an
/// [`EN`] key's sentence from [`OWN`] (English for `en` or a locale no table names) - with `fields` filled in.
pub fn text(key: &str, locale: &str, fields: &[(&str, String)]) -> Option<String> {
    if let Some(word) = TRANSLATED.iter().find(|word| word.key == key) {
        let found = word.texts.iter().find(|(each, _)| *each == locale);
        let (_, sentence) = found.unwrap_or(&word.texts[0]);
        return Some(fill(sentence, fields));
    }
    let english = EN.iter().find(|(each, _)| *each == key)?.1;
    let own = OWN
        .iter()
        .find(|(each, _)| *each == key)
        .and_then(|(_, table)| table.iter().find(|(each, _)| *each == locale))
        .map_or(english, |(_, sentence)| *sentence);
    Some(fill(own, fields))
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

    #[test]
    fn the_unknown_label_line_is_filled_in_every_language_and_embeds_its_runs() {
        for locale in crate::l10n::LOCALES {
            let plain = label_text(locale, "thread_source", "brand_new", 12, false);
            for pointer in [false, true] {
                let said = label_text(locale, "thread_source", "brand_new", 12, pointer);
                assert!(
                    !said.contains('{') && !said.contains('}'),
                    "{locale}: {said}"
                );
                assert!(
                    said.contains("brand_new") && said.contains("thread_source"),
                    "{locale}: {said}"
                );
                assert!(said.contains("12"), "{locale}: {said}");
                if pointer {
                    assert!(
                        said.chars().count() > plain.chars().count() + 20,
                        "{locale}"
                    );
                }
            }
        }
        // A right-to-left language keeps each run in its own direction.
        let arabic = label_text("ar", "thread_source", "brand_new", 3, false);
        assert!(arabic.contains('\u{202a}'), "{arabic}");
        assert_eq!(
            label_text("en", "originator", "codex_next", 2, false),
            "Codex marks some of your conversations in a way this version does not know: originator codex_next (2 in the last day). They are not recovered."
        );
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
