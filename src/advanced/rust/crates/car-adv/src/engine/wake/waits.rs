use super::*;
use std::cell::Cell;

#[test]
fn every_deadline_in_an_idle_hour_and_the_first_stale_look() {
    for end in [180, 3600] {
        let now = Cell::new(Duration::ZERO);
        let mut inspected = Vec::new();
        supervise(
            || {
                inspected.push(now.get());
                assert!(inspected.len() <= 241);
                Ok(now.get() < Duration::from_secs(end))
            },
            |limit| {
                now.set(now.get() + limit);
                true
            },
        )
        .unwrap();
        assert_eq!(
            inspected,
            (0..=end)
                .step_by(15)
                .map(Duration::from_secs)
                .collect::<Vec<_>>()
        );
    }
}
