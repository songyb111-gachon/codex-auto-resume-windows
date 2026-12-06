//! `interface.py` and `messages.py`: the words the two settings surfaces put on screen, in one table.
//!
//! The standalone window and the Codex panel are handed the resolved language's strings whole, never choosing for
//! themselves. `STRINGS` of the Python (every shipped language's catalog) is [`strings`]; `messages.text` of the
//! Python (a script-compatibility alias of `l10n.message`) is [`crate::l10n::message`].

use crate::l10n::{self, Catalog, Environ};

/// `STRINGS[locale]`: a shipped language's catalog; a locale this product does not ship is a KeyError (`None`).
pub fn strings(locale: &str) -> Option<Catalog> {
    l10n::LOCALES
        .contains(&locale)
        .then(|| l10n::catalog(locale))
}

/// `resolve(preference, environ)`: an explicit choice, else the process's stored one.
pub fn resolve(
    preference: Option<&str>,
    environ: Environ,
    windows: &dyn Fn() -> Vec<String>,
) -> &'static str {
    match preference {
        Some(_) => l10n::resolve(preference, environ, windows),
        None => l10n::resolve(Some(&l10n::preference()), environ, windows),
    }
}

/// `language(environ)`: the locale this process speaks.
pub fn language(environ: Environ, windows: &dyn Fn() -> Vec<String>) -> &'static str {
    resolve(None, environ, windows)
}

/// `catalog(environ)`: the strings for the language this machine resolves to, with the beta's translated words laid in
/// (`beta::lay_in`; from the v0.6.27 betas, an intended difference).
pub fn catalog(environ: Environ, windows: &dyn Fn() -> Vec<String>) -> Catalog {
    let locale = language(environ, windows);
    let mut found = l10n::catalog(locale);
    crate::beta::lay_in(locale, &mut found);
    found
}
