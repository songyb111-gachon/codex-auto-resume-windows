use super::*;

#[test]
fn receipt_chain_orders_ties_and_reports_only_the_best_evidence() {
    let row = |id: &str, time: i64, state: &str, fields: &[(&str, i64)]| {
        let mut row = Map::from([
            ("interruption_id".into(), id.into()),
            ("detected_at".into(), time.into()),
            ("state".into(), state.into()),
            ("recovery_turn_id".into(), "turn".into()),
        ]);
        for &(key, value) in fields {
            row.insert(key.into(), value.into());
        }
        Record::from_row(row)
    };
    let unknown = "submission_unknown";
    let rows = [
        row(
            "b",
            3,
            unknown,
            &[
                ("first_queued_at", 22),
                ("submitted_at", 23),
                ("turn_started_at", 24),
            ],
        ),
        row("c", 1, "queued", &[("first_queued_at", 11)]),
        row("x", 2, "waiting_reset", &[("first_queued_at", 0)]),
        row(
            "a",
            3,
            unknown,
            &[("submitted_at", 0), ("last_claim_at", 19)],
        ),
        row(
            "d",
            4,
            unknown,
            &[
                ("first_queued_at", 28),
                ("submitted_at", 27),
                ("last_claim_at", 26),
            ],
        ),
        row("e", 5, unknown, &[]),
    ];
    let shown = |id: &str, kind: &str, at: Value| {
        object(vec![
            ("interruption_id", id.into()),
            ("kind", kind.into()),
            ("at", at),
        ])
    };
    assert_eq!(
        receipts(&rows),
        [
            shown("c", "queued", 11.into()),
            shown("a", "uncertain", 19.into()),
            shown("b", "seen", 24.into()),
            shown("d", "uncertain", 27.into()),
            shown("e", "uncertain", Value::Null),
        ]
    );
}
