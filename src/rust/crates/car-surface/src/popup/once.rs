//! A row's words for this time: whether there are any, which every surface reads and says in the same way.
use car_machine::json::Value;
use car_machine::lax::Decode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnceWords {
    None,
    There,
    /// They cannot be read now, which is not to have none.
    Unread,
}
impl OnceWords {
    pub fn read(told: &Value) -> Self {
        match bool::decode(told) {
            Some(false) => Self::None,
            Some(true) => Self::There,
            None => Self::Unread,
        }
    }
    pub(super) fn told(self) -> Option<bool> {
        (self != Self::Unread).then_some(self == Self::There)
    }
    /// What the menu's entry for them says, by the sentences `say` has.
    pub fn entry(self, say: impl Fn(&str) -> String) -> String {
        match self {
            Self::None => say("menu.once_words_add"),
            Self::There => say("menu.once_words_change"),
            Self::Unread => Self::unread(say),
        }
    }
    pub fn unread(say: impl Fn(&str) -> String) -> String {
        format!("{} · {}", say("once.title"), say("pending.unavailable"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::row_menu;
    use super::*;
    use car_machine::json::{Map, from_str};

    #[test]
    fn words_that_cannot_be_read_are_neither_changed_nor_taken_off() {
        let menu = |held: &str| {
            let row = from_str(&format!(
                r#"{{"interruption_id":"a","thread_id":"a","waiting":true,"postponed":false,"held":false,"tier":null,"once_words":{held}}}"#
            ))
            .unwrap();
            let menu = row_menu(&row, &Map::new(), &Value::Null).unwrap();
            let Value::Array(menu) = &menu else { panic!() };
            menu.iter()
                .filter_map(|item| {
                    let Value::Object(item) = item else {
                        return None;
                    };
                    let text = car_machine::pyval::text(&item["text"])?.to_owned();
                    let on = item["enabled"] == Value::Bool(true);
                    text.contains("ords for this time").then_some((text, on))
                })
                .collect::<Vec<_>>()
        };
        let said = |text: &str, on| (text.to_owned(), on);
        assert_eq!(menu("false"), [said("Add words for this time...", true)]);
        assert_eq!(
            menu("true"),
            [
                said("Change words for this time...", true),
                said("Remove words for this time", true)
            ]
        );
        assert_eq!(
            menu("null"),
            [said(
                "Words for this time · This cannot be read right now",
                false
            )]
        );
    }
}
