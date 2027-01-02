/// Where code says it stands that a macro brings.
macro_rules! brought {
    () => {
        pub fn brought() -> &'static str {
            std::panic::Location::caller().file()
        }
    };
}
