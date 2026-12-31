use super::*;

#[test]
fn close_waits_across_save_and_startup_lookup() {
    for (tag, command) in [
        ("save", "update"),
        ("startup.read", "status"),
        ("startup", "startup"),
    ] {
        let (mut b, mut d) = (Book::default(), Data::new());
        b.submit("settings", tag, Call::read(command), Work::Beside, &mut d);
        b.close = true;
        b.flush(&mut d, 0);
        assert!(!b.close && b.stopping(), "{tag}");
        b.reply(b.next, Err(crate::bridge::Error::Lost), &mut d);
        b.flush(&mut d, 0);
        assert!(!b.closes());
    }
}

/// Whether a close waits for `call` behind a read, and what it does once `answer` is there.
fn closed_behind_a_read(call: Call, work: Work, answer: Answer) -> (bool, bool) {
    let (mut b, mut d) = (Book::default(), Data::default());
    d.f5();
    b.effects
        .push_back(("pending", Effect::Call("record", call, work)));
    b.close = true;
    b.flush(&mut d, 0);
    let waits = !b.close;
    let id = b.next;
    b.reply(id, answer, &mut d);
    b.flush(&mut d, 1);
    (waits, b.closes())
}
fn said(raw: &str) -> Answer {
    crate::data::tests::good(raw)
}
#[test]
fn close_waits_for_whatever_stops_delays_or_takes_back() {
    let edition = |command: &str| Call {
        mode: Mode::Edition { action: true },
        ..Call::read(command)
    };
    for call in [
        Call::read("postpone"),
        Call::read("once-words"),
        Call::read("home-dismiss"),
        Call::read("update"),
        edition("advanced-prompt-cancel"),
        edition("advanced-reset-cancel"),
        edition("advanced-disarm"),
        edition("advanced-disarm-all"),
    ] {
        let name = call.command.clone();
        let done = r#"{"ok":true,"result":{"done":true}}"#;
        let ended = closed_behind_a_read(call.clone(), Work::Beside, said(done));
        assert_eq!(ended, (true, true), "{name}");
        // A no is said in the window, which stays for it.
        let ended = closed_behind_a_read(
            call.clone(),
            Work::Action,
            Err(crate::bridge::Error::Timeout),
        );
        assert_eq!(ended, (true, false), "{name}");
        if matches!(call.mode, Mode::Edition { .. }) {
            let no = r#"{"ok":true,"result":{"done":false,"refusal":"stale_generation"}}"#;
            let ended = closed_behind_a_read(call, Work::Action, said(no));
            assert_eq!(ended, (true, false), "{name}");
        }
    }
    for command in ["retry-now", "clear-history", "timeline"] {
        let ended = closed_behind_a_read(Call::read(command), Work::Action, said(r#"{"ok":true}"#));
        assert_eq!(ended, (false, true), "{command}");
    }
}
#[test]
fn the_edition_says_which_of_its_orders_closing_waits_for() {
    struct Says;
    impl WindowPlug for Says {
        fn closing(&self) -> Option<fn(&str) -> bool> {
            Some(|command| command == "stop")
        }
        fn pages(&self) -> &[PageSpec] {
            &crate::pages::STANDARD[..1]
        }
    }
    for (command, waits) in [("stop", true), ("start", false)] {
        let (mut b, mut d) = (Book::default(), Data::default());
        b.start_edition(&Says, "overview", &mut d, "en");
        let call = Call {
            mode: Mode::Edition { action: true },
            ..Call::read(command)
        };
        b.submit("pending", "record", call, Work::Action, &mut d);
        assert_eq!(b.stopping(), waits);
    }
}
