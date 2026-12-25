//! W2e receives Message::Tool from any page and may issue ordinary effects.
use crate::page::{Empty, Page};
pub fn create() -> Box<dyn Page> {
    Box::new(Empty)
}
