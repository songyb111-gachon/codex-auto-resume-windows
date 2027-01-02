/// Where code says it stands that is included as it is.
pub fn plain() -> &'static str {
    std::panic::Location::caller().file()
}
