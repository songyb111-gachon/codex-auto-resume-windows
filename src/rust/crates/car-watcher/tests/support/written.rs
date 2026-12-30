//! Answers written down before a reader changed, compared line by line.

/// `said` is the table's answers now, `written` the file they were written to. A difference names its line, and the
/// answers now are left beside the temporary files for a look.
pub fn hold(name: &str, said: &[String], written: &str) {
    // An answer that ends in nothing says so: a file of ours has no space at a line's end.
    let now: String = said
        .iter()
        .flat_map(|line| line.split('\n'))
        .map(|line| {
            format!(
                "{line}{}\n",
                if line.ends_with(' ') { "(nothing)" } else { "" }
            )
        })
        .collect();
    let written = written.replace("\r\n", "\n");
    if now == written {
        return;
    }
    let left = std::env::temp_dir().join(format!("car-written-{name}.txt"));
    std::fs::write(&left, &now).unwrap();
    for (number, (was, is)) in written.lines().zip(now.lines()).enumerate() {
        assert_eq!(is, was, "{name}, line {}", number + 1);
    }
    panic!(
        "{name}: {} lines were written, {} are said; {}",
        written.lines().count(),
        now.lines().count(),
        left.display()
    );
}
