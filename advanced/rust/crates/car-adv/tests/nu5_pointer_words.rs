//! v0.6.27 beta.2 (seat nu-a2; NO-UPKEEP-PLAN NU5): the advanced edition's line for a label of Codex's this version does
//! not know points to the capability that takes such conversations up (`every_conversation`), by the name its own
//! catalog gives it in the same language - the standard crate holds the sentence, so this holds the two together.

use std::path::PathBuf;

fn name_of(locale: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../src/codex_auto_resume_advanced/locales")
        .join(format!("{locale}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    match car_machine::json::from_str(&text).expect("a catalog") {
        car_machine::json::Value::Object(map) => match map.get("name.every_conversation") {
            Some(car_machine::json::Value::Str(name)) => name.as_str().expect("text").to_owned(),
            other => panic!("{locale}: {other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_pointer_line_names_the_capability_as_its_own_catalog_does_in_every_language() {
    for locale in car_words::l10n::LOCALES {
        let name = name_of(locale);
        let pointer = car_words::beta::label_text(locale, "originator", "codex_next", 2, true);
        assert!(pointer.contains(&name), "{locale}: {pointer}");
        let standard = car_words::beta::label_text(locale, "originator", "codex_next", 2, false);
        assert!(!standard.contains(&name), "{locale}: {standard}");
    }
}
