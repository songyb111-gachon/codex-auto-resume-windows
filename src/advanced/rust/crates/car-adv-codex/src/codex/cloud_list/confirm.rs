//! The second source of an id the walk read. The walk takes it from the row it stands on. Here a new picker is asked for
//! that id by its own search, and only one conversation, whose open row names the same id again, is a yes.
use super::*;

/// An id both sources name, with what its row showed. Only [`confirm`] makes one.
#[derive(PartialEq, Eq)]
pub struct Confirmed(Listed);

impl Confirmed {
    pub fn id(&self) -> &str {
        self.0.thread()
    }
    /// The conversation as this reading showed it: the second look, right before the claim.
    pub fn row(&self) -> &Listed {
        &self.0
    }

    #[cfg(test)]
    pub(crate) fn known(id: &str) -> Self {
        Self(Listed::new(id.into(), Times::default(), 1))
    }
}

impl std::fmt::Debug for Confirmed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Confirmed")
    }
}

/// The search looks at titles too: another conversation whose title holds the id is a second row, or the only one with
/// another id of its own.
fn sole(found: &Frame, mut opened: Frame, id: &str) -> Option<Times> {
    let times = std::mem::take(&mut opened.times);
    (matches!(opened.id.take(), Some(Named::Id(own)) if own == id)
        && (found.pos, found.total, found.rows.len()) == (1, 1, 1)
        && opened == *found)
        .then_some(times)
}

/// Reads only, like the walk. None is no answer about the conversation: nothing may be sent on it.
pub fn confirm(
    system: &dyn System,
    program: &str,
    home: &Path,
    id: &str,
    start: Start<'_>,
    stopped: &dyn Fn() -> bool,
) -> Option<Confirmed> {
    let deadline = Instant::now() + Duration::from_secs(60);
    if stopped() {
        return None;
    }
    let mut walk = Walk::open(system, program, home, start, stopped, deadline).ok()?;
    let answer = (|| {
        walk.frame(true)?;
        walk.check()?;
        walk.query = id;
        walk.console.search(id).map_err(|_| End(Partial))?;
        // As long as the first frame: the rows may follow the letters late.
        let found = walk.frame(true)?;
        walk.key(Key::Details)?;
        let mut opened = walk.frame(false)?;
        // The picker may draw over what stands there before the row opens. The frame of before the key is no answer.
        while opened == found {
            opened = walk.frame(false)?;
        }
        Ok::<_, Halt>(sole(&found, opened, id))
    })();
    if answer.is_ok() {
        let _ = walk.leave();
    }
    let times = answer.ok().flatten()?;
    Some(Confirmed(Listed::new(id.to_owned(), times, walk.at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "11111111-2222-8333-a444-555555555555";
    const OTHER: &str = "22222222-2222-8333-a444-555555555555";

    fn frame(rows: usize, id: Option<Named>) -> Frame {
        Frame {
            pos: 1,
            total: rows,
            loading: false,
            rows: (0..rows)
                .map(|index| Row {
                    selected: index == 0,
                    age: (45, 46),
                })
                .collect(),
            id,
            times: Times::default(),
        }
    }

    #[test]
    fn only_the_one_row_that_names_the_id_itself_confirms_it() {
        let named = |id: &str| Some(Named::Id(id.into()));
        assert!(sole(&frame(1, None), frame(1, named(ID)), ID).is_some());
        for (found, opened) in [
            (frame(1, None), frame(1, named(OTHER))),
            (frame(1, None), frame(1, Some(Named::Cut))),
            (frame(1, None), frame(1, None)),
            (frame(2, None), frame(2, named(ID))),
            (frame(1, None), frame(2, named(ID))),
        ] {
            assert!(sole(&found, opened, ID).is_none());
        }
    }

    #[test]
    fn a_half_typed_id_is_waited_for_and_another_one_is_not() {
        let lines = |typed: &str| {
            [
                "Resume a session",
                " Filter: All    Source:  Direct  Children    Sort:  Updated  Created",
                &format!(" Search: {typed}"),
                "  › 1h ago      ☁ title",
                "1 / 1 · 100%",
                "↑↓ browse · ctrl+e details",
                "enter resume · esc start new",
            ]
            .map(str::to_owned)
        };
        assert!(recognize(&lines(ID), ID).is_some());
        for typed in ["", "1111"] {
            assert!(recognize(&lines(typed), ID).is_none() && redrawing(&lines(typed), ID));
        }
        assert!(recognize(&lines(OTHER), ID).is_none() && !redrawing(&lines(OTHER), ID));
    }
}
