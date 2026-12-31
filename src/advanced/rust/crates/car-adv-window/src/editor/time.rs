use super::{Crt, LocalClock};

pub(super) fn next_time(now: f64, hour: i32, minute: i32) -> Option<i64> {
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    let tm = Crt.localtime(now).ok()?;
    let at = |day| {
        Crt.mktime(tm.year, tm.mon, day, hour.into(), minute.into(), 0)
            .ok()
    };
    let today = at(tm.mday)?;
    Some(if today <= now + 60. {
        at(tm.mday + 1)?
    } else {
        today
    } as i64)
}

/// Every quarter of an hour, and `chosen` in its place where a message has another minute.
pub(crate) fn choices(chosen: i32) -> crate::work::Choices {
    let mut minutes: Vec<i32> = (0..24 * 60).step_by(15).collect();
    if let Err(place) = minutes.binary_search(&chosen)
        && (0..24 * 60).contains(&chosen)
    {
        minutes.insert(place, chosen);
    }
    minutes
        .into_iter()
        .map(|n| (n.to_string(), format!("{:02}:{:02}", n / 60, n % 60)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_between_the_quarters_stays_a_choice() {
        let at = |chosen| choices(chosen).into_iter().map(|(_, said)| said);
        assert_eq!(at(9 * 60).count(), 96);
        let around: Vec<_> = at(9 * 60 + 7).skip(36).take(3).collect();
        assert_eq!(around, ["09:00", "09:07", "09:15"]);
        assert_eq!(at(-1).chain(at(24 * 60)).count(), 192);
    }

    #[test]
    fn minute_precision_keeps_the_one_minute_lead_and_local_day() {
        let now = Crt.mktime(2026, 12, 31, 23, 58, 0).unwrap();
        for (hour, minute, day) in [(23, 59, 1), (0, 0, 1), (0, 17, 1)] {
            let due = next_time(now, hour, minute).unwrap();
            let t = Crt.localtime(due as f64).unwrap();
            assert_eq!((t.mday, t.hour, t.min), (day, hour.into(), minute.into()));
        }
        assert!(next_time(now, 9, 60).is_none());
    }
}
