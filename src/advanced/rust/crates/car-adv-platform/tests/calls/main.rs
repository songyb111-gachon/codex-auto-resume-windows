//! A Windows call of the wake timer or the stop event that fails: the answer, and the calls made in their order.
//! No timer is set and no event made.

mod stop;
mod timer;

type Calls = std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>;
