use super::fixture;

#[test]
fn the_store_is_closed_before_the_scratch_home_is_removed() {
    for unwind in [false, true] {
        let w = fixture("cleanup");
        let root = w.codex(|home| home.root.parent().unwrap().to_owned());
        assert!(root.exists());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            assert!(!unwind, "exercise cleanup on unwind");
            drop(w);
        }));
        assert_eq!(result.is_err(), unwind);
        assert!(!root.exists(), "{}", root.display());
    }
}
