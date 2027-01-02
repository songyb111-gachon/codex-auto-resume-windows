//! Only the record language of Open-ClosedDashboard can request a restart.
//! The window applies its stricter coordinate ranges after launch.
use super::protocol::{DESIGNS, SECTIONS, focus, four, page, theme};
pub(super) fn known(s: &str) -> bool {
    page(s) || matches!(s, "advanced" | "chat")
}
fn digits(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
fn word(s: &str) -> bool {
    if matches!(s, "--settings" | "--maximized" | "--outside") {
        return true;
    }
    let Some((k, v)) = s.split_once('=') else {
        return false;
    };
    match k {
        "--page" => known(v),
        "--section" => SECTIONS.contains(&v),
        "--theme" => theme(v),
        "--design" => DESIGNS.contains(&v),
        "--focus" => focus(v) || v.strip_prefix("page.").is_some_and(known),
        "--frame" => four(v, true).is_some(),
        "--bounds" => four(v, false).is_some() && !v.split(',').skip(2).any(|n| n.starts_with('-')),
        "--reopened" => matches!(v.as_bytes(), [b'1'..=b'9']),
        _ => false,
    }
}
pub(crate) fn fresh(name: &str, bytes: &[u8]) -> Option<Vec<String>> {
    let pid = name
        .strip_prefix("reopen-after-update-")?
        .strip_suffix(".txt")?;
    let line = std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
        .ok()?
        .trim();
    if !digits(pid, 10) || !line.split(' ').all(word) {
        return None;
    }
    Some(
        line.split(' ')
            .chain(["--after-update"])
            .map(String::from)
            .collect(),
    )
}
