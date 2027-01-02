use super::*;
use car_adv_store::state::sql::Row;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Queue(Arc<Mutex<Vec<Row>>>);

impl Code for Queue {
    fn recall(&mut self, rows: &[Row]) {
        *self.0.lock().unwrap() = rows.to_vec();
    }
}

#[test]
fn a_wrapped_queue_remembers_the_prompt_for_an_in_flight_picture() {
    let queue = Queue::default();
    let remembered = queue.0.clone();
    let mut wrapped = wrap("prompt_queue", 1, Some(Box::new(queue))).unwrap();
    let rows = [Row::from([
        ("record_id".into(), "occurrence".into()),
        ("prompt_id".into(), "pictured".into()),
    ])];
    wrapped.recall(&rows);
    assert_eq!(*remembered.lock().unwrap(), rows);
    wrapped.recall(&[]);
    assert!(remembered.lock().unwrap().is_empty());
}
