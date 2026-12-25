//! InstallerNotes.FileFor, Section and the plain-text notes the person accepts.
use std::path::Path;
pub(super) fn read(docs: &Path, language: &str, version: &str) -> Option<String> {
    if !docs.is_absolute() {
        return None;
    }
    let local = docs.join(format!("CHANGELOG.{language}.md"));
    let path = if language != "en" && local.is_file() {
        local
    } else {
        docs.join("CHANGELOG.md")
    };
    let body = std::fs::read_to_string(path).ok()?;
    section(body.trim_start_matches('\u{feff}'), version)
}
pub(super) fn section(body: &str, version: &str) -> Option<String> {
    if version.is_empty() {
        return None;
    }
    let heading = format!("## v{version}");
    let mut lines = body.lines();
    let first = lines.find(|s| {
        s.strip_prefix(&heading)
            .is_some_and(|s| s.is_empty() || s.starts_with(' '))
    })?;
    let mut out = first[3..].trim().to_owned();
    let mut block = String::new();
    let mut list = false;
    let mut previous = false;
    let mut close = |block: &mut String, list: bool| {
        let text = plain(block);
        block.clear();
        if !text.is_empty() {
            out.push_str(if list && previous { "\r\n" } else { "\r\n\r\n" });
            if list {
                out.push_str("• ")
            }
            out.push_str(&text);
            previous = list;
        }
    };
    for raw in lines.take_while(|s| !s.starts_with("## ")) {
        let s = raw.trim();
        let after = s.trim_start_matches('#');
        let title = s.starts_with('#') && after.starts_with(' ');
        let item = (raw.len() - raw.trim_start().len() <= 3)
            .then(|| item(s))
            .flatten();
        if s.is_empty() || title || item.is_some() {
            close(&mut block, list);
            list = item.is_some();
            if title {
                block.push_str(after.trim());
                close(&mut block, false)
            } else if let Some(i) = item {
                block.push_str(i)
            }
        } else if !block.is_empty() || !link(s) {
            if !block.is_empty() {
                block.push(' ')
            }
            block.push_str(s)
        }
    }
    close(&mut block, list);
    Some(out)
}
fn item(line: &str) -> Option<&str> {
    for prefix in ["- ", "* ", "+ "] {
        if let Some(t) = line.strip_prefix(prefix) {
            return Some(t.trim());
        }
    }
    let tail = line.trim_start_matches(|c: char| c.is_ascii_digit());
    (tail != line)
        .then(|| tail.strip_prefix(". "))
        .flatten()
        .map(str::trim)
}
fn link(s: &str) -> bool {
    s.starts_with('[') && s.ends_with(')') && s.find("](") == s.rfind("](")
}
fn plain(mut s: &str) -> String {
    if link(s) {
        return String::new();
    }
    let mut out = String::new();
    while let Some(c) = s.chars().next() {
        s = &s[c.len_utf8()..];
        if c == '['
            && let Some((label, url)) = s.split_once("](")
            && let Some((_, rest)) = url.split_once(')')
        {
            out.push_str(&plain(label));
            s = rest;
        } else if c == '\u{60}'
            && let Some((code, rest)) = s.split_once('\u{60}')
        {
            out.push_str(code);
            s = rest;
        } else if c != '*' {
            out.push(c)
        }
    }
    out.trim().to_owned()
}
