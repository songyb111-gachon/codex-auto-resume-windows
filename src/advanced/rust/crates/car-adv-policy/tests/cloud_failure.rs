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
        "Could not load transcript preview",
        "Updated: 45 seconds ago",
        "turn.failed",
        "Error: --cloud cannot enforce the local config override analytics.enabled",
        "사용 한도에 도달했습니다. 계속하려면 요금제를 업그레이드하거나 크레딧을 추가하세요. 또는 <date, time>에 다시 시도하세요.",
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
