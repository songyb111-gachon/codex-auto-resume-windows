//! Compatibility exports for existing link readers.
pub use crate::notifier::link::{
    NFKC_DELIMITERS, Split, query_fields as parse_qs, split as urlsplit, unquote_plus,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_as_cpython() {
        let found = urlsplit(" codex-auto-resume:cancel?i=ab#x").unwrap();
        assert_eq!(found.scheme, "codex-auto-resume");
        assert_eq!(found.path, "cancel");
        assert_eq!(found.query, "i=ab");
        assert_eq!(found.fragment, "x");
        let found = urlsplit("Codex-Auto-Resume://open/?page=history").unwrap();
        assert_eq!(found.netloc, "open");
        assert_eq!(found.path, "/");
        assert!(urlsplit("x://[::1/").is_err());
        assert!(urlsplit("x://[::1]/a").is_ok());
        assert!(urlsplit("x://[1.2.3.4]/a").is_err());
        assert!(urlsplit("x://a\u{2100}b/c").is_err());
    }

    #[test]
    fn queries() {
        let found = parse_qs("i=a+b&i=%41&j=&k", false);
        assert_eq!(found["i"], vec!["a b", "A"]);
        assert!(!found.contains_key("j"));
        let blank = parse_qs("j=&k", true);
        assert_eq!(blank["j"], vec![""]);
        assert_eq!(blank["k"], vec![""]);
        assert_eq!(unquote_plus("%e2%82"), "\u{fffd}");
    }
}
