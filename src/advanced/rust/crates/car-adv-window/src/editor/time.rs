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

pub(crate) fn choices() -> crate::work::Choices {
    (0..1440)
        .map(|n| (n.to_string(), format!("{:02}:{:02}", n / 60, n % 60)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
