use super::*;

const THREAD: &str = "11111111-2222-8333-a444-555555555555";
const OTHER: &str = "22222222-2222-8333-a444-555555555555";
const NOW: i64 = 1_800_000_000;

fn row(record: char) -> Recovery {
    Recovery {
        id: record.to_string().repeat(64),
        thread: THREAD.into(),
        failed_at: NOW - 900,
        blocked_at: NOW - 800,
        reset_at: Some(NOW - 60),
        state: Stage::Claimed,
        claimed_at: Some(NOW - 1),
        ended_at: None,
    }
}

#[test]
fn only_a_row_in_flight_and_confirmed_gives_a_claim_and_only_once() {
    let confirmed = Confirmed::known(THREAD);
    let mut stale = row('a');
    stale.claimed_at = Some(NOW - 61);
    let mut early = row('a');
    early.claimed_at = Some(NOW + 1);
    let mut unclaimed = row('a');
    unclaimed.claimed_at = None;
    let mut waiting = row('a');
    waiting.state = Stage::ResetKnown;
    let mut uncertain = row('a');
    uncertain.state = Stage::SubmissionUnknown;
    let mut ended = row('a');
    ended.ended_at = Some(NOW);
    let mut named = row('a');
    named.id = "a".into();
    for bad in [stale, early, unclaimed, waiting, uncertain, ended, named] {
        assert!(Claim::of(bad, &confirmed, NOW).is_none());
    }
    assert!(Claim::of(row('a'), &Confirmed::known(OTHER), NOW).is_none());
    // None of the refusals spent it.
    let claim = Claim::of(row('a'), &confirmed, NOW).unwrap();
    assert!(Claim::of(row('a'), &confirmed, NOW).is_none());
    assert!(
        claim
            .message(true)
            .ends_with("\n\n[codex-auto-resume:aaaaaaaaaaaaaaaa]\n")
    );
}

#[test]
fn the_message_leaves_a_finished_conversation_alone_and_consents_to_nothing() {
    for words in ["do nothing", "as no approval", "usage limit"] {
        assert!(MESSAGE.contains(words));
    }
    assert!(!MESSAGE.contains('\n') && MESSAGE.is_ascii() && !MESSAGE.contains("  "));
}

#[test]
fn the_settings_cloud_refuses_are_the_whole_of_what_every_other_start_is_given() {
    let ordinary = car_codex::transport::telemetry_off("codex.exe");
    let settings: Vec<_> = ordinary[1..]
        .chunks(2)
        .map(|pair| pair[1].as_str())
        .collect();
    assert_eq!(settings, car_adv_policy::cloud::NOT_CARRIED);
}

fn read(lines: &str, code: Option<i32>) -> (Answer, Vec<Seen>) {
    let mut whole = None;
    // The answer cannot depend on where the pipe cuts.
    for size in [1, 7, 65536] {
        let mut events = Events::new(THREAD);
        let mut told = Vec::new();
        for piece in lines.as_bytes().chunks(size) {
            events.feed(piece, &mut |seen| told.push(seen));
        }
        events.feed(b"\n", &mut |seen| told.push(seen));
        let answer = (events.answer(code), told);
        assert!(whole.is_none() || whole.as_ref() == Some(&answer));
        whole = Some(answer);
    }
    whole.unwrap()
}

#[test]
fn each_answer_has_its_own_proof() {
    use Answer::*;
    let opened = format!(r#"{{"type":"thread.started","thread_id":"{THREAD}"}}"#);
    let foreign = format!(r#"{{"type":"thread.started","thread_id":"{OTHER}"}}"#);
    let turn = r#"{"type":"turn.started"}"#;
    let done = r#"{"type":"turn.completed","usage":{"input_tokens":0}}"#;
    let failed = |text: &str| format!(r#"{{"type":"turn.failed","error":{{"message":"{text}"}}}}"#);
    let limited = failed("Usage limit reached. Add credits or try again later.");
    let unfinished = Admitted { finished: false };
    let by_codex = Refused(Refusal::ByCodex);
    for (lines, code, answer) in [
        (
            vec![&*opened, turn, done],
            Some(0),
            Admitted { finished: true },
        ),
        (vec![&opened, turn, done], Some(1), unfinished),
        (vec![&opened, turn, done], None, unfinished),
        (vec![&opened, turn], Some(1), unfinished),
        (
            vec![&opened, turn, "{", done],
            Some(0),
            Admitted { finished: true },
        ),
        (vec![&opened, turn, &limited], Some(1), LimitAgain),
        // The first end counts, whatever is printed after it.
        (vec![&opened, turn, &limited, done], Some(0), LimitAgain),
        (
            vec![&opened, turn, &failed("usage limit")],
            Some(1),
            FailedAfterAdmission,
        ),
        (
            vec![&opened, turn, &failed("Your workspace is out of credits.")],
            Some(1),
            FailedAfterAdmission,
        ),
        (
            vec![&opened, turn, r#"{"type":"turn.failed"}"#],
            Some(1),
            FailedAfterAdmission,
        ),
        (vec![&foreign, turn, done], Some(0), WrongConversation),
        (vec![&opened, turn, &foreign], Some(0), WrongConversation),
        (vec![], Some(1), by_codex),
        (vec![], Some(2), by_codex),
        (
            vec![r#"{"type":"error","message":"busy"}"#],
            Some(1),
            by_codex,
        ),
        (vec![], Some(0), Unknown),
        (vec![], None, Unknown),
        (vec![], Some(0xC000_0005_u32 as i32), Unknown),
        (vec![&opened], Some(1), Unknown),
        (vec![&opened, &limited], Some(1), Unknown),
        (vec![&opened, done], Some(0), Unknown),
        (vec![turn, done], Some(0), Unknown),
        (vec![turn, &opened], Some(1), Unknown),
        (vec!["{"], Some(1), Unknown),
        (vec!["[]"], Some(1), Unknown),
        (vec![r#"{"type":"thread.started"}"#, turn], Some(1), Unknown),
        (vec![r#"{"type":"something.new"}"#], Some(1), Unknown),
    ] {
        assert_eq!(
            read(&lines.join("\r\n"), code).0,
            answer,
            "{lines:?} {code:?}"
        );
    }
}

#[test]
fn admission_and_the_first_answer_are_told_once_as_they_come() {
    let item = |kind: &str| {
        format!(
            r#"{{"type":"item.completed","item":{{"type":"{kind}","text":"usage limit credits try again"}}}}"#
        )
    };
    let lines = [
        item("agent_message"),
        format!(r#"{{"type":"thread.started","thread_id":"{THREAD}"}}"#),
        r#"{"type":"turn.started"}"#.into(),
        item("command_execution"),
        r#"{"type":"turn.started"}"#.into(),
        item("agent_message"),
        item("agent_message"),
    ];
    let (answer, told) = read(&lines.join("\n"), Some(1));
    assert_eq!(answer, Answer::Admitted { finished: false });
    assert_eq!(told, [Seen::Admitted, Seen::Answering]);
}

#[test]
fn a_line_without_an_end_is_never_kept() {
    let mut events = Events::new(THREAD);
    for _ in 0..40 {
        events.feed(&[b'x'; 65536], &mut |_| panic!("nothing was said"));
        assert!(events.line.len() <= LINE);
    }
    events.feed(b"\n", &mut |_| ());
    assert_eq!(events.answer(Some(1)), Answer::Unknown);
    // What follows is read as before.
    let rest = format!(
        "{{\"type\":\"thread.started\",\"thread_id\":\"{THREAD}\"}}\n{{\"type\":\"turn.started\"}}\n"
    );
    events.feed(rest.as_bytes(), &mut |_| ());
    assert_eq!(events.answer(Some(1)), Answer::Admitted { finished: false });
}
