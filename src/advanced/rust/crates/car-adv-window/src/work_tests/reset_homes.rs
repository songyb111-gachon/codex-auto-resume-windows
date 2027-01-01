use super::*;

#[test]
fn other_home_has_a_reason_and_cancel_only() {
    let mut f = feature(
        "reset_credit",
        "advanced-resets",
        r#"{"rules":[{"rule_id":3,"capability":"reset_credit","state":"ready","reason":"ask_first","minutes":300,"reason_key":"homes.state.other_home"}]}"#,
    );
    view(&Data::default(), &Advanced::default(), |v| {
        f.build(v);
        v.tree.arrange(v.room, v.measure);
        assert!(v.nodes.id("rule.now.0").is_none());
        assert!(spoken(v, "rule.cancel.0").contains(&v.word("homes.state.other_home")));
    });
}

#[test]
fn parked_progress_and_missing_observations_on_the_card() {
    for (observed, known) in [
        (r#""counted":1,"next_reset":1800000000"#, true),
        (r#""counted":null,"next_reset":null"#, false),
    ] {
        let mut f = feature(
            "reset_credit",
            "advanced-resets",
            &format!(
                r#"{{"rules":[{{"rule_id":1,"capability":"reset_credit","state":"counting","ordinal":2,"minutes":300,"reason_key":"homes.state.other_home",{observed}}}]}}"#
            ),
        );
        view(&Data::default(), &Advanced::default(), |v| {
            f.build(v);
            v.tree.arrange(v.room, v.measure);
            let name = spoken(v, "rule.cancel.0");
            assert_eq!(name.contains("1 of 2 counted"), known, "{name}");
            assert_eq!(name.contains("the window open now resets"), known, "{name}");
        });
    }
}
