//! Former names, for the crates that still call them; a new caller names [`crate::files`] itself.

pub use crate::files::{
    FileFault, extended, log_path, open, options, ordinary, read, replace, sole, unlink, write,
};

/// [`FileFault::class`] of an error.
pub fn os_error_class(error: &std::io::Error) -> &'static str {
    FileFault::of(error).class()
}
