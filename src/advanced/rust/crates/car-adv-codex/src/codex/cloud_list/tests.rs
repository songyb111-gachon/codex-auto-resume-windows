use super::*;
const ID: &str = "11111111-2222-8333-a444-555555555555";

#[test]
fn only_a_single_canonical_session_in_the_selected_rows_details_counts() {
    for (candidate, valid) in [
        (ID, true),
        ("id", false),
        ("11111111-2222-8333-A444-555555555555", false),
        ("11111111-2222-8333-a444-555555555555 extra", false),
    ] {
        let detail = format!("    │ Session:    ☁ private ({candidate})");
        assert_eq!(session(&detail), valid.then(|| Named::Id(ID.into())));
    }
}

#[test]
fn measured_footer_bounds() {
    for (text, expected) in [
        ("1 / 2 · 50%", Some((1, 2, false))),
        ("0/0… · 0%", Some((0, 0, true))),
        ("1/0 · 0%", None),
        ("1/1 · 120%", None),
        ("1 / 2 · 50% extra", None),
    ] {
        assert_eq!(footer(text), expected);
    }
}

#[test]
fn a_title_is_opaque_and_cannot_replace_structural_evidence() {
    let mut lines = [
        "Resume a session",
        " Filter: All    Source:  Direct  Children    Sort:  Updated  Created",
        " Search:",
        "  › 1h ago      ☁ Sign in Session: 1 / 1 · 100% ☁",
        "1 / 1 · 100%",
        "↑↓ browse · ctrl+e details",
        "enter resume · esc start new",
    ]
    .map(str::to_owned);
    let expected = Frame {
        pos: 1,
        total: 1,
        loading: false,
        rows: vec![Row {
            selected: true,
            age: (3600, 7200),
        }],
        id: None,
        times: Times::default(),
    };
    assert!(recognize(&lines, "") == Some(expected));
    assert!(recognize(&lines, ID).is_none());
    for (slot, replacement) in [
        (1, "Source: All other"),
        (3, "    1h ago      ☁ unselected"),
        (3, "  › 1h ago     ☁ misplaced"),
        (3, "  › 1h ago      local ☁"),
        (5, "ctrl browse"),
        (6, "Sign in enter resume · esc start new"),
    ] {
        let old = std::mem::replace(&mut lines[slot], replacement.into());
        assert!(recognize(&lines, "").is_none());
        lines[slot] = old;
    }
}

fn names(rows: &[Listed]) -> Vec<&str> {
    rows.iter().map(Listed::thread).collect()
}

fn page(pos: usize, details: Option<&str>) -> Frame {
    let mut screen = Screen::default();
    let mut text = String::from(
        "Resume a session\r\n Filter: All    Source:  Direct  Children    Sort:  Updated  Created\r\n Search:\r\n",
    );
    for index in if pos == 3 { 3..=3 } else { 1..=2 } {
        let marker = if pos == index { "›" } else { " " };
        text.push_str(&format!(
            "  {marker} 45s ago     ☁️ Session: private ({ID})\r\n"
        ));
        if pos == index
            && let Some(id) = details
        {
            text.push_str(&format!("    │ Session:    ☁️ title… ({id})\r\n    │ Created:    4 hours ago · 2026-12-29 5:07:53 PM\r\n    │ Updated:    45 seconds ago · 2026-12-29 9:45:45 PM\r\n    │ Directory:  /private\r\n    │ Branch:     no branch\r\n    │ Conversation:\r\n    └ Could not load transcript preview\r\n"));
        }
    }
    text.push_str(&format!(
        "{pos} / 3 · {}%\r\n↑↓ browse · ctrl+e details\r\nenter resume · esc start new",
        pos * 100 / 3
    ));
    for piece in text.as_bytes().chunks(7) {
        screen.feed(piece).unwrap();
    }
    recognize(&screen.lines().unwrap(), "").unwrap()
}

#[test]
fn details_are_owned_until_collapse_and_duplicates_across_pages_count_once() {
    use Key::{Details, Down};
    let other = "22222222-2222-8333-a444-555555555555";
    let mut replies = [
        (Details, page(1, Some(other))),
        (Details, page(1, None)),
        (Down, page(2, None)),
        (Details, page(2, Some(ID))),
        (Details, page(2, None)),
        (Down, page(3, None)),
        (Details, page(3, Some(other))),
        (Details, page(3, None)),
    ]
    .into_iter();
    let mut ids = vec![];
    let outcome = visit(page(1, None), 7, &mut ids, |key| {
        let (expected, answer) = replies.next().unwrap();
        assert_eq!(key, expected);
        Ok(answer)
    });
    assert_eq!(
        (outcome, replies.len(), names(&ids)),
        (Ok(true), 0, vec![other, ID])
    );
    // The first row of a conversation keeps its times, and all of them the time of the reading.
    let updated = ids[1].updated().unwrap();
    assert_eq!(updated.printed, Some(1_798_580_745));
    assert_eq!(updated.age, Some((45, 46)));
    assert_eq!(ids[1].created().unwrap().printed, Some(1_798_564_073));
    assert!(ids.iter().all(|row| row.at() == 7));
}

/// A title may hold an id of its own. Where the line fills the screen, that id could stand last in it.
#[test]
fn a_row_that_fills_the_line_names_no_conversation_and_the_list_is_not_whole() {
    let id = format!("({ID})");
    for (columns, named) in [
        (168, Some(Named::Id(ID.into()))),
        (169, Some(Named::Cut)),
        (170, Some(Named::Cut)),
    ] {
        let start = "    │ Session:    ☁ ";
        let pad = columns - start.chars().count() - id.len() - 1;
        let line = format!("{start}{} {id}", "x".repeat(pad));
        assert_eq!(line.chars().count(), columns);
        assert_eq!(session(&line), named, "{columns}");
    }
    use Key::Details;
    let mut open = page(3, Some(ID));
    open.pos = 1;
    open.total = 1;
    open.id = Some(Named::Cut);
    let mut base = page(3, None);
    base.pos = 1;
    base.total = 1;
    let mut shut = page(3, None);
    shut.pos = 1;
    shut.total = 1;
    let mut replies = [open, shut].into_iter();
    let mut ids = vec![];
    let outcome = visit(base, 7, &mut ids, |key| {
        assert_eq!(key, Details);
        Ok(replies.next().unwrap())
    });
    assert_eq!((outcome, names(&ids)), (Ok(false), vec![]));
}

#[test]
fn changed_selection_discards_the_open_row() {
    let mut ids = vec![];
    let mut replies = [page(1, Some(ID)), page(2, None)].into_iter();
    let outcome = visit(page(1, None), 7, &mut ids, |key| {
        assert_eq!(key, Key::Details);
        Ok(replies.next().unwrap())
    });
    assert_eq!((outcome, names(&ids)), (Err(Changed), vec![]));
}
