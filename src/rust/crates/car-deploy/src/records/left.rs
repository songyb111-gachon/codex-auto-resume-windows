//! Optional reinstall notes. Never infer "off" from silence or a warning.
use super::{Fault, Result, Store};
use crate::home::{Data, marked};
use crate::request::Edition;

pub const SIGN_IN: &str = r"config\sign-in-left.txt";
pub const EDITION: &str = r"config\edition-left.txt";

fn note(bytes: &[u8]) -> Result<&str> {
    if bytes.len() > 64 {
        return Err(Fault::Damaged);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    std::str::from_utf8(bytes)
        .map(str::trim)
        .map_err(|_| Fault::Damaged)
}

pub fn edition(bytes: &[u8]) -> Result<Edition> {
    match note(bytes)? {
        "advanced" => Ok(Edition::Advanced),
        "standard" => Ok(Edition::Standard),
        _ => Err(Fault::Damaged),
    }
}
pub fn sign_in(bytes: &[u8]) -> Result<bool> {
    match note(bytes)? {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Fault::Damaged),
    }
}
pub fn removed(lines: &[&str]) -> Option<bool> {
    let mut answer = None;
    for line in lines.iter().map(|s| s.trim()) {
        if line.starts_with("warning: Cannot read the current user's Run key")
            || line.starts_with("kept the login autostart value")
        {
            return None;
        }
        if line.starts_with("removed: ") {
            answer = Some(
                answer.unwrap_or(false)
                    || line.to_ascii_lowercase().contains("login autostart value"),
            );
        }
    }
    answer
}

impl Store<'_> {
    pub fn previous_sign_in(&self) -> Option<bool> {
        let (bytes, _) = self.home.read(SIGN_IN, 64).ok()??;
        sign_in(&bytes).ok()
    }
    pub fn previous_edition(&self) -> Option<Edition> {
        let (bytes, _) = self.home.read(EDITION, 64).ok()??;
        edition(&bytes).ok()
    }
    pub fn note_sign_in(&self, lines: &[&str]) {
        if let Some(on) = removed(lines)
            && matches!(self.home.read(SIGN_IN, 64), Ok(None))
        {
            let bytes: &[u8] = if on { b"on\r\n" } else { b"off\r\n" };
            let _ = self.home.write(SIGN_IN, bytes, false);
        }
    }
    pub fn note_edition(&self, edition: Edition) {
        if marked(self.home, Data::Config) == Ok(true) {
            let _ = self
                .home
                .write(EDITION, format!("{edition}\r\n").as_bytes(), true);
        }
    }
    pub fn forget_notes(&self) {
        let _ = self.home.retire(SIGN_IN);
        let _ = self.home.retire(EDITION);
    }
}
