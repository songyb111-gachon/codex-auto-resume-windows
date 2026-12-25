use crate::page::{Empty, Page};
pub fn create() -> Box<dyn Page> {
    Box::new(Empty)
}
