use super::*;

#[test]
fn keep_going_explains_only_an_answer_in_another_home() {
    for (key, expected) in [("", false), ("homes.state.other_home", true)] {
        let mut f = feature(
            "keep_going",
            "advanced-keep-going",
            &format!(
                r#"{{"rows":[{{"state":"on","thread_id":"example","used":1,"allowed":3,"reason_key":"{key}"}}]}}"#
            ),
        );
        f.c.open = "keep_going".into();
        view(&Data::new(), &Advanced::default(), |v| {
            let reason = v.word("homes.state.other_home");
            assert!(!reason.is_empty());
            f.special_cards(v, v.host, &map(r#"{"state":"armed"}"#));
            let mut shown = false;
            v.tree.walk(|n| {
                shown |= n.widget.is_some_and(|w| w.name().contains(&reason));
            });
            assert_eq!(shown, expected);
        });
    }
}
