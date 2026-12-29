use car_adv_policy::cloud_failure::{Decision, Latest, classify};

#[test]
fn only_structural_evidence_can_decide() {
    use Latest::*;
    for (input, expected) in [
        (Unknown, "insufficient_evidence"),
        (Running, "active"),
        (Finished, "completed"),
        (Cancelled, "person_stopped"),
        (Interrupted, "person_stopped"),
        (Approval, "different_failure"),
        (SignIn, "different_failure"),
        (SpendCap, "different_failure"),
        (CreditsDepleted, "different_failure"),
        (Failed, "insufficient_evidence"),
        (FailedDuringBlock, "insufficient_evidence"),
        (OwnAttempt, "insufficient_evidence"),
    ] {
        assert_eq!(classify(input).as_str(), expected);
    }
    assert_eq!(Decision::default(), Decision::InsufficientEvidence);
    for words in [
        "Could not load",
        "turn failed",
        "429",
        "service unavailable",
        "disconnected",
        "You've hit your usage limit.",
        "사용 한도에 도달했습니다.",
        "Se alcanzó el límite de uso.",
        "rate_limit_reached",
        "ordinary_limit",
    ] {
        for field in [
            Title(words),
            Response(words),
            Directory(words),
            Message(words),
            Error(words),
        ] {
            assert_eq!(classify(field), Decision::InsufficientEvidence);
        }
    }
}
