//! Both downgrade displays read the same result. A count can print more
//! digits than the range used to decide whether to show its detail line.
use super::{Map, get, int_of, percent_d, pyval};

pub(super) struct Count {
    pub shown: String,
    pub nonzero: bool,
}

pub(super) struct Downgrade {
    pub changed: bool,
    pub rows: String,
    pub made_final: Count,
    pub extra_home_rows: Count,
    pub conversations_off: Count,
    pub unfollowed_off: Count,
    pub paused: bool,
}

impl Downgrade {
    pub fn read(result: &Map) -> Self {
        let count = |key: &str| {
            let value = get(result, key);
            Count {
                shown: percent_d(value),
                nonzero: int_of(value) != 0,
            }
        };
        Self {
            changed: pyval::truthy(get(result, "changed")),
            rows: percent_d(get(result, "rows")),
            made_final: count("made_final"),
            extra_home_rows: count("extra_home_rows"),
            conversations_off: count("conversations_off"),
            unfollowed_off: count("unfollowed_off"),
            paused: pyval::truthy(get(result, "observe_only_paused")),
        }
    }
}
