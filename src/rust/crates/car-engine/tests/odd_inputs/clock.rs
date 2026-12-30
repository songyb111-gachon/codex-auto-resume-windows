//! The local clock of the test.
use car_machine::pyval::Py;
use car_policy::classify::clock::{LocalClock, Tm};

/// A place whose clock is UTC, and which knows no moment past the year 9999.
pub struct Clock;
impl LocalClock for Clock {
    fn localtime(&self, seconds: f64) -> Py<Tm> {
        if !seconds.is_finite() || !(0.0..253_402_300_800.0).contains(&seconds) {
            return Err("OverflowError");
        }
        let whole = seconds as i64;
        let (day, left) = (whole / 86_400, whole % 86_400);
        // Days since 1 March of year 0, in eras of 400 years.
        let past = day + 719_468;
        let (era, in_era) = (past / 146_097, past % 146_097);
        let years = (in_era - in_era / 1460 + in_era / 36_524 - in_era / 146_096) / 365;
        let in_year = in_era - (365 * years + years / 4 - years / 100);
        let month = (5 * in_year + 2) / 153;
        let mon = if month < 10 { month + 3 } else { month - 9 };
        Ok(Tm {
            year: years + era * 400 + i64::from(mon <= 2),
            mon,
            mday: in_year - (153 * month + 2) / 5 + 1,
            hour: left / 3600,
            min: left / 60 % 60,
            sec: left % 60,
            wday: (day + 3) % 7,
        })
    }
    fn mktime(&self, _: i64, _: i64, _: i64, _: i64, _: i64, _: i64) -> Py<f64> {
        panic!("unexpected mktime")
    }
}
