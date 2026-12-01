//! Words a beta added (v0.6.27 betas), English first: hand-written beside the catalogs in `locales/`, which stay
//! copies of the v0.6.26 tag's (`diffs_leaves_words` holds them to it).
//!
//! A key here has no sentence in any other language yet: [`text`] answers English for every locale until a translation
//! seat moves the keys into the catalogs (all 22 at once, as every key is), and [`UNTRANSLATED`] lists what that seat
//! has to do. Nothing reads a key here with the NULL plug (the standard edition): each is a word of a beta feature.

use crate::l10n::fill;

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

/// A beta key's words in `locale` - English in every locale until it is translated - with `fields` filled in.
pub fn text(key: &str, _locale: &str, fields: &[(&str, String)]) -> Option<String> {
    EN.iter()
        .find(|(each, _)| *each == key)
        .map(|(_, sentence)| fill(sentence, fields))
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
}
