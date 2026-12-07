//! `encodings.idna` as `socket.getaddrinfo` encodes a host name (seat advhost, AUDIT-LEFT W3, row 396).

/// `name.encode("idna")` as text, or None where the codec raises. Not yet: the name as it is.
pub fn encode(name: &str) -> Option<String> {
    Some(name.to_owned())
}
