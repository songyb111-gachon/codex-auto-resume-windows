//! A list whose headings order its rows: up at the first press, down at the second, and at the third the order it came in.
use super::{List, Row, Where};
use std::cmp::Ordering;

/// The column pressed and whether it runs down. None is the order the rows came in.
pub type Order = Option<(usize, bool)>;

/// What a press on the heading of `column` makes of it.
pub fn press(order: Order, column: usize) -> Order {
    match order {
        Some((was, down)) if was == column => (!down).then_some((column, true)),
        _ => Some((column, false)),
    }
}
pub fn turned(cmp: Ordering, down: bool) -> Ordering {
    if down { cmp.reverse() } else { cmp }
}
/// By a value that a row may lack: such a row stands last in both directions.
pub fn known<T>(
    a: Option<T>,
    b: Option<T>,
    down: bool,
    cmp: impl FnOnce(&T, &T) -> Ordering,
) -> Ordering {
    match (&a, &b) {
        (Some(a), Some(b)) => turned(cmp(a, b), down),
        _ => b.is_some().cmp(&a.is_some()),
    }
}
impl List {
    /// The arrow at the heading the order is of.
    pub fn mark(&mut self, order: Order) {
        for (i, col) in self.columns.iter_mut().enumerate() {
            col.descending = order.filter(|&(j, _)| i == j).map(|(_, down)| down);
        }
    }
    /// The same rows as a press on a heading has put them. The row that stood first stays there, and the start stays the
    /// start; a chosen row is in view.
    pub fn reorder(&mut self, at: Where<'_>, order: Order, rows: Vec<Row>) {
        let start = self.first_row() == 0;
        self.mark(order);
        self.replace(at, rows);
        if start {
            self.set_first_row(at, 0);
        }
        self.reveal_selection(at);
    }
}

#[test]
fn three_presses_come_back_and_what_is_missing_stands_last() {
    let mut order = None;
    for next in [Some((2, false)), Some((2, true)), None, Some((2, false))] {
        order = press(order, 2);
        assert_eq!(order, next);
    }
    assert_eq!(press(order, 0), Some((0, false)));
    for (down, sorted) in [
        (false, [Some(0.), Some(3.), Some(7.), None, None]),
        (true, [Some(7.), Some(3.), Some(0.), None, None]),
    ] {
        let mut values = [None, Some(3.), None, Some(7.), Some(0.)];
        values.sort_by(|a, b| known(*a, *b, down, f64::total_cmp));
        assert_eq!(values, sorted);
    }
}
