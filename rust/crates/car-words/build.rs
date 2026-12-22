//! Compiles the canonical catalogs into ordered tables with a lookup index.

mod build_support;
#[path = "src/catalog_data.rs"]
mod catalog_data;
#[rustfmt::skip]
#[path = "src/vocab_gen.rs"]
mod vocab_gen;

use std::path::PathBuf;

macro_rules! sources {
    ($($locale:literal),* $(,)?) => {
        &[$(($locale, include_bytes!(concat!("locales/", $locale, ".json")) as &[u8])),*]
    };
}

// The raw inputs belong to the build executable only. The locale order is checked against
// the generated vocabulary before any table is emitted.
const SOURCES: &[(&str, &[u8])] = sources![
    "en", "ko", "ja", "zh-CN", "zh-TW", "es", "de", "fr", "pt-BR", "ru", "it", "tr", "pl", "uk",
    "vi", "id", "ar", "he", "fa", "cs", "hu", "th"
];

fn main() {
    println!("cargo:rerun-if-changed=src/catalog_data.rs");
    println!("cargo:rerun-if-changed=src/vocab_gen.rs");
    println!("cargo:rerun-if-changed=build_support.rs");
    assert!(
        SOURCES
            .iter()
            .map(|&(locale, _)| locale)
            .eq(vocab_gen::l10n::LOCALES.iter().copied())
    );
    let mut catalogs = Vec::new();
    for &(locale, bytes) in SOURCES {
        let name = format!("{locale}.json");
        println!("cargo:rerun-if-changed=locales/{name}");
        catalogs.push((
            locale,
            build_support::parse(&name, bytes).unwrap_or_else(|error| panic!("{error}")),
        ));
    }
    let generated = build_support::render(&catalogs).unwrap_or_else(|error| panic!("{error}"));
    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(output.join("catalogs.rs"), generated).expect("write compiled catalogs");
}
