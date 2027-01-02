//! Notice links accept the spelling used by previous releases. Validate the authority
//! before decoding query fields, even for links whose scheme is unknown.

use car_machine::lax::FaultKind;
use indexmap::IndexMap;
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

const SCHEME_CHARS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+-.";

pub const NFKC_DELIMITERS: &[u32] = &[
    0x2047, 0x2048, 0x2049, 0x2100, 0x2101, 0x2105, 0x2106, 0x2A74, 0xFE13, 0xFE16, 0xFE55, 0xFE56,
    0xFE5F, 0xFE6B, 0xFF03, 0xFF0F, 0xFF1A, 0xFF1F, 0xFF20,
];

pub fn split(url: &str) -> Result<Split, &'static str> {
    split_notice_link(url).map_err(FaultKind::class)
}

fn split_notice_link(input: &str) -> Result<Split, FaultKind> {
    let input = input.trim_start_matches(|c: char| c <= ' ');
    let cleaned = if input.contains(['\t', '\r', '\n']) {
        Cow::Owned(input.replace(['\t', '\r', '\n'], ""))
    } else {
        Cow::Borrowed(input)
    };
    let mut url = cleaned.as_ref();
    let mut scheme = String::new();
    if let Some((prefix, tail)) = url.split_once(':')
        && prefix
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
        && prefix.chars().all(|c| SCHEME_CHARS.contains(c))
    {
        scheme = prefix.to_ascii_lowercase();
        url = tail;
    }
    let mut netloc = "";
    if let Some(rest) = url.strip_prefix("//") {
        (netloc, url) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        match (netloc.contains('['), netloc.contains(']')) {
            (true, true) => check_bracketed_netloc(netloc)?,
            (false, false) => {}
            _ => return Err(FaultKind::InvalidValue),
        }
    }
    let (url, fragment) = url.split_once('#').unwrap_or((url, ""));
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    check_netloc(netloc)?;
    Ok(Split {
        scheme,
        netloc: netloc.into(),
        path: path.into(),
        query: query.into(),
        fragment: fragment.into(),
    })
}

fn check_netloc(netloc: &str) -> Result<(), FaultKind> {
    if netloc.is_ascii() {
        return Ok(());
    }
    let refused = netloc
        .chars()
        .filter(|c| !matches!(c, '@' | ':' | '#' | '?'))
        .any(|c| NFKC_DELIMITERS.contains(&(c as u32)));
    if refused {
        Err(FaultKind::InvalidValue)
    } else {
        Ok(())
    }
}

fn check_bracketed_netloc(netloc: &str) -> Result<(), FaultKind> {
    let host_and_port = netloc.rsplit_once('@').map_or(netloc, |(_, after)| after);
    let hostname = match host_and_port.split_once('[') {
        Some((before, bracketed)) => {
            if !before.is_empty() {
                return Err(FaultKind::InvalidValue);
            }
            let (hostname, port) = bracketed.split_once(']').unwrap_or((bracketed, ""));
            if !port.is_empty() && !port.starts_with(':') {
                return Err(FaultKind::InvalidValue);
            }
            hostname
        }
        None => host_and_port
            .split_once(':')
            .map_or(host_and_port, |(host, _)| host),
    };
    check_bracketed_host(hostname)
}

fn check_bracketed_host(hostname: &str) -> Result<(), FaultKind> {
    if hostname.starts_with(['v', 'V']) {
        // `\A[vV][a-fA-F0-9]+\..+\Z`, where `.` is anything but a line feed (none is left by now).
        let rest = &hostname[1..];
        let digits = rest.chars().take_while(char::is_ascii_hexdigit).count();
        let after = &rest[digits..];
        let ok = digits > 0
            && after.starts_with('.')
            && !after[1..].is_empty()
            && !after[1..].contains('\n');
        return if ok {
            Ok(())
        } else {
            Err(FaultKind::InvalidValue)
        };
    }
    if ipv4(hostname).is_some() {
        return Err(FaultKind::InvalidValue);
    }
    if ipv6(hostname) {
        Ok(())
    } else {
        Err(FaultKind::InvalidValue)
    }
}

fn ipv4(text: &str) -> Option<u32> {
    if text.is_empty() || text.contains('/') {
        return None;
    }
    let octets: Vec<&str> = text.split('.').collect();
    if octets.len() != 4 {
        return None;
    }
    let mut value: u32 = 0;
    for octet in octets {
        if octet.is_empty() || !octet.bytes().all(|b| b.is_ascii_digit()) || octet.len() > 3 {
            return None;
        }
        if octet != "0" && octet.starts_with('0') {
            return None;
        }
        let number: u32 = octet.parse().ok()?;
        if number > 255 {
            return None;
        }
        value = (value << 8) | number;
    }
    Some(value)
}

fn ipv6(text: &str) -> bool {
    if text.contains('/') {
        return false;
    }
    let address = match text.split_once('%') {
        Some((address, scope)) => {
            if scope.is_empty() || scope.contains('%') {
                return false;
            }
            address
        }
        None => text,
    };
    if address.is_empty() || address.chars().count() > 45 {
        return false;
    }
    const HEXTETS: usize = 8;
    let most = HEXTETS + 1;
    // `split(':', maxsplit=9)`: at most ten parts, the last one keeping its colons.
    let mut parts: Vec<String> = Vec::new();
    let mut rest = address;
    while parts.len() < most {
        match rest.split_once(':') {
            Some((part, after)) => {
                parts.push(part.to_owned());
                rest = after;
            }
            None => break,
        }
    }
    parts.push(rest.to_owned());
    if parts.len() < 3 {
        return false;
    }
    if parts.last().is_some_and(|last| last.contains('.')) {
        let Some(tail) = parts.pop().as_deref().and_then(ipv4) else {
            return false;
        };
        parts.push(format!("{:x}", (tail >> 16) & 0xFFFF));
        parts.push(format!("{:x}", tail & 0xFFFF));
    }
    if parts.len() > most {
        return false;
    }
    let mut skip = None;
    for (i, part) in parts.iter().enumerate().take(parts.len() - 1).skip(1) {
        if part.is_empty() {
            if skip.is_some() {
                return false;
            }
            skip = Some(i);
        }
    }
    let (high, low) = match skip {
        Some(at) => {
            let mut high = at;
            let mut low = parts.len() - at - 1;
            if parts[0].is_empty() {
                high -= 1;
                if high > 0 {
                    return false;
                }
            }
            if parts[parts.len() - 1].is_empty() {
                low -= 1;
                if low > 0 {
                    return false;
                }
            }
            if HEXTETS < high + low + 1 {
                return false;
            }
            (high, low)
        }
        None => {
            if parts.len() != HEXTETS || parts[0].is_empty() || parts[HEXTETS - 1].is_empty() {
                return false;
            }
            (parts.len(), 0)
        }
    };
    let hextet = |part: &str| {
        !part.is_empty() && part.len() <= 4 && part.bytes().all(|b| b.is_ascii_hexdigit())
    };
    parts[..high].iter().all(|part| hextet(part))
        && parts[parts.len() - low..].iter().all(|part| hextet(part))
}

pub fn unquote_plus(text: &str) -> String {
    let text = text.replace('+', " ");
    if !text.contains('%') {
        return text;
    }
    let mut out = String::new();
    let mut run = String::new();
    for c in text.chars() {
        if c.is_ascii() {
            run.push(c);
        } else {
            if !run.is_empty() {
                out.push_str(&unquote_run(&run));
                run.clear();
            }
            out.push(c);
        }
    }
    if !run.is_empty() {
        out.push_str(&unquote_run(&run));
    }
    out
}

fn unquote_run(run: &str) -> String {
    let bytes = run.as_bytes();
    let mut bits = bytes.split(|b| *b == b'%');
    let mut found: Vec<u8> = bits.next().unwrap_or_default().to_vec();
    for item in bits {
        if item.len() >= 2 && item[0].is_ascii_hexdigit() && item[1].is_ascii_hexdigit() {
            let high = (item[0] as char).to_digit(16).unwrap_or(0) as u8;
            let low = (item[1] as char).to_digit(16).unwrap_or(0) as u8;
            found.push(high * 16 + low);
            found.extend_from_slice(&item[2..]);
        } else {
            found.push(b'%');
            found.extend_from_slice(item);
        }
    }
    String::from_utf8_lossy(&found).into_owned()
}

pub fn query_fields(query: &str, keep_blank: bool) -> IndexMap<String, Vec<String>> {
    let mut parsed: IndexMap<String, Vec<String>> = IndexMap::new();
    if query.is_empty() {
        return parsed;
    }
    for field in query.split('&') {
        if field.is_empty() {
            continue;
        }
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        if !value.is_empty() || keep_blank {
            parsed
                .entry(unquote_plus(name))
                .or_default()
                .push(unquote_plus(value));
        }
    }
    parsed
}
