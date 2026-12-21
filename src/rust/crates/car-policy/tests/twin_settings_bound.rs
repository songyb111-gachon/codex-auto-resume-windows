//! Rust twin of tests/test_settings_size.py BoundTests `test_a_save_past_the_bound_is_refused_and_writes_nothing`
//! (docs/rust/LEDGER-DIFFS-REVIEW.md C10), which the core proxy cannot carry: it patches `settings.MAX_SETTINGS_BYTES` down
//! to 4096, a Python constant car-policy's bound never meets. No value `coerce` keeps reaches 4 MiB (every field is
//! bounded: 50 conversations of 2,000 characters are about 300 KB), and car-policy has no test hook for its bound, so
//! the refusal cannot be reached from outside. Held here instead on what makes it the reference's: the bound is 4 MiB,
//! the window reads under the same one (src/gui/SoftTheme.cs `MaxSettingsBytes`), and `save` refuses past it, in the
//! reference's words, before it makes the temporary file - so a refused save writes nothing and leaves no `.tmp`.

use car_policy::settings::MAX_SETTINGS_BYTES;

fn source(relative: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn the_bound_is_four_mebibytes_and_the_windows_too() {
    assert_eq!(MAX_SETTINGS_BYTES, 4 * 1024 * 1024);
    let window = source("../../../gui/SoftTheme.cs");
    let line = window
        .lines()
        .find(|line| line.contains("const int MaxSettingsBytes = "))
        .expect("the window's bound");
    let product: u64 = line
        .split('=')
        .nth(1)
        .unwrap()
        .trim()
        .trim_end_matches(';')
        .split('*')
        .map(|factor| factor.trim().parse::<u64>().unwrap())
        .product();
    assert_eq!(product, MAX_SETTINGS_BYTES);
}

#[test]
fn a_save_past_the_bound_is_refused_before_anything_is_written() {
    let text = source("src/settings/mod.rs");
    let at = text
        .find("pub fn save(os: &dyn Os, path: &Path, values: &Value)")
        .expect("save");
    let body = &text[at..];
    let body = &body[..body.find("\n}").expect("save's end")];
    let bound = body
        .find("if data.len() as u64 > MAX_SETTINGS_BYTES {")
        .unwrap_or_else(|| panic!("save checks the bound: {body}"));
    let refusal = &body[bound..];
    assert!(
        refusal.contains("return Err(SettingsError::refused(format!(")
            && refusal.contains(
                "\"the settings would be {} bytes, past the {MAX_SETTINGS_BYTES} allowed\""
            ),
        "refused in the reference's words: {refusal}"
    );
    let temporary = body
        .find("temporary_named(")
        .expect("save writes through a temporary file");
    let replaced = body.find("os.replace(").expect("and replaces the file");
    assert!(
        bound < temporary && temporary < replaced,
        "the bound is checked before the temporary file is made"
    );
}
