/// A known failure in brand arithmetic, design data, or output encoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrandError {
    InvalidValue,
    MissingKey,
    IndexOutOfBounds,
    MissingPathCommand,
    NotANumber,
    InfiniteInteger,
    ZeroDivisor,
    BinaryEncoding,
}
