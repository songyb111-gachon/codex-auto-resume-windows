use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::engine) enum State {
    Counting,
    Ready,
    Held,
    Done,
    Other,
}

impl State {
    pub fn read(rule: &Row) -> Self {
        match car_machine::pyval::text(get(rule, "state")) {
            Some("counting") => Self::Counting,
            Some("ready") => Self::Ready,
            Some("held") => Self::Held,
            Some("done") => Self::Done,
            _ => Self::Other,
        }
    }
}

pub(in crate::engine) struct Counter<'a> {
    pub state: State,
    pub ordinal: &'a Value,
    pub base: &'a Value,
    pub fills: bool,
}

impl<'a> Counter<'a> {
    pub fn read(rule: &'a Row) -> Self {
        Self {
            state: State::read(rule),
            ordinal: get(rule, "ordinal"),
            base: get(rule, "base"),
            fills: is_word(get(rule, "capability"), CREDIT),
        }
    }
    pub fn count<'r>(&self, row: &'r Row) -> &'r Value {
        get(row, if self.fills { "hits" } else { "resets" })
    }
    pub fn due(&self, row: Option<&Row>) -> Result<bool, Raised> {
        if self.state != State::Counting || matches!(self.base, Value::Null) {
            return Ok(false);
        }
        let Some(row) = row else { return Ok(false) };
        Ok(num(self.count(row))? >= num(self.base)? + num(self.ordinal)?)
    }
}
