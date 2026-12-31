//! The Cloud capability at the watcher's tick, over the real stores of both editions: one conversation stops while usage is
//! used up and gets its one message after the opening. Codex is a stand-in, and the switch goes off, the watcher ends and
//! recovery is paused at every point of the way.
//!
//! Run: `cargo test --locked -p car-adv --test cloud_plug` (in src/advanced/rust).

#[path = "cloud_plug/credit.rs"]
mod credit;
#[path = "cloud_plug/pairs.rs"]
mod pairs;
#[path = "cloud_plug/power.rs"]
mod power;
#[path = "cloud_plug/stand.rs"]
mod stand;

use stand::*;

fn ends(words: &[String]) -> usize {
    let ends = [
        "done",
        "given_up",
        "submission_unknown",
        "outcome_unverified",
        "failed_after_send",
    ];
    words
        .iter()
        .filter(|word| ends.contains(&word.as_str()))
        .count()
}

#[test]
fn a_stopped_conversation_gets_its_one_message_after_the_opening() {
    let folder = Folder::new("whole");
    let watcher = Watcher::armed(&folder);
    watcher.run(END);
    assert_eq!(watcher.words(), DONE);
    let sim = watcher.stand.sim();
    assert_eq!(sim.messages, 1);
    let of = |name: &str| sim.calls.iter().filter(|call| **call == name).count();
    assert_eq!((of("send"), of("look"), of("list")), (1, 1, 2));
    assert!((10..=40).contains(&of("usage")), "{:?}", sim.calls);
}

#[test]
fn while_usage_is_used_up_it_only_reads_and_seldom() {
    let folder = Folder::new("closed");
    let watcher = Watcher::armed(&folder);
    watcher.run(CLOSES + 120);
    let before = watcher.stand.sim().calls.len();
    watcher.run(OPENS - 60);
    let sim = watcher.stand.sim();
    let calls = &sim.calls[before..];
    let of = |name: &str| calls.iter().filter(|call| **call == name).count();
    // A reading in five minutes finds the opening. Nothing is searched for, and no message is tried.
    assert_eq!(
        (of("list"), of("look"), of("send"), sim.messages),
        (1, 0, 0, 0)
    );
    assert!((5..=8).contains(&of("usage")), "{calls:?}");
}

#[test]
fn nothing_is_asked_and_no_program_is_started_while_it_is_off_or_not_offered() {
    // The product's own hands, which find Codex before every start and can start nothing without it.
    let found = Arc::new(AtomicUsize::new(0));
    for (n, (offered, armed)) in [(false, false), (true, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        let folder = Folder::new(&format!("off-{n}"));
        let clock = Arc::new(AtomicI64::new(AT));
        let (counted, rests) = (Arc::clone(&found), Arc::new(Mutex::new(None)));
        let told = Arc::clone(&rests);
        let of = if offered { vec![definition()] } else { vec![] };
        let made = options(&clock, of, move |_, paths| {
            let counted = Arc::clone(&counted);
            let codex = Codex::over(
                paths,
                Arc::new(move |_| {
                    counted.fetch_add(1, SeqCst);
                    None
                }),
            );
            let code = CloudContinue::new(paths, Box::new(codex));
            *told.lock().unwrap() = Some(code.resting());
            Box::new(code)
        });
        let shared = Shared::new(folder.paths(), made);
        let home = PathBuf::from(folder.paths().state_dir);
        let store = Store::open(&home, Arc::new(car_watcher::app::Probe)).unwrap();
        store.set_enabled(true, AT as f64).unwrap();
        let state = shared.enter(|runtime| Arc::clone(&runtime.state));
        if armed {
            switch(&state, "armed", AT - 60);
        }
        let mut asked = 0;
        for _ in 0..50 {
            tick(&shared, &store, || asked += 1);
            while rests.lock().unwrap().as_ref().is_some_and(|rests| !rests()) {
                std::thread::yield_now();
            }
            clock.fetch_add(60, SeqCst);
        }
        assert_eq!(asked, 0);
        // The last one is armed: what stays at none before is counted here.
        assert_eq!(found.load(SeqCst) > 10, armed, "{offered} {armed}");
        drop(shared);
    }
}

#[test]
fn the_switch_going_off_anywhere_ends_it_with_one_line() {
    for place in PLACES {
        let folder = Folder::new(&format!("switch-{place:?}"));
        let watcher = Watcher::armed(&folder);
        // The second reading and the list after the opening are the ones with something to lose.
        let later = match place {
            Usage => 8,
            List => 1,
            _ => 0,
        };
        watcher.stand.sim().off = Some((place, later));
        watcher.run(END);
        assert!(
            watcher.stand.sim().off.is_none(),
            "{place:?} was not reached"
        );
        let left = matches!(place, Admitted | Answering);
        assert_eq!(watcher.stand.sim().messages, usize::from(left), "{place:?}");
        let words = watcher.words();
        let end = match place {
            Launch | Guard => Some("given_up"),
            Admitted | Answering => Some("done"),
            _ => None,
        };
        assert_eq!(
            ends(&words),
            usize::from(end.is_some()),
            "{place:?} {words:?}"
        );
        if let Some(end) = end {
            assert_eq!(words.last().unwrap(), end, "{place:?}");
        }
        let claimed = |row: &Recovery| row.claimed_at.is_some();
        assert!(
            watcher
                .rows()
                .iter()
                .all(|row| !claimed(row) || row.ended_at.is_some())
        );
        // Off, nothing more is asked. On again, what was seen before it counts for nothing.
        let calls = watcher.stand.sim().calls.len();
        watcher.run(END + 600);
        assert_eq!(watcher.stand.sim().calls.len(), calls, "{place:?}");
        switch(&watcher.state(), "armed", watcher.now());
        watcher.run(END + 3000);
        assert!(watcher.stand.sim().calls.len() > calls, "{place:?}");
        assert_eq!(watcher.stand.sim().messages, usize::from(left), "{place:?}");
    }
}

#[test]
fn a_watcher_that_ends_in_the_middle_leaves_a_claim_the_next_one_never_sends() {
    for (place, word, left) in [
        (Launch, "submission_unknown", 0),
        (Guard, "submission_unknown", 0),
        (Admitted, "submission_unknown", 1),
        (Answering, "outcome_unverified", 1),
    ] {
        let folder = Folder::new(&format!("ends-{place:?}"));
        let (reached, held) = channel();
        let (go, on) = channel();
        let (tell, told) = channel();
        std::thread::scope(|scope| {
            // The whole old watcher is on this thread: its store's connection stays on one.
            let folder = &folder;
            scope.spawn(move || {
                let old = Watcher::armed(folder);
                old.stand.sim().hold = Some((place, reached, on));
                tell.send(Arc::clone(&old.stand)).unwrap();
                while !old.stand.sim().calls.contains(&"send") && old.now() < END {
                    old.run(old.now() + 1);
                }
                old.rest();
            });
            let old = told.recv().unwrap();
            let minute = std::time::Duration::from_secs(60);
            held.recv_timeout(minute).unwrap();
            // What the watcher asks of the plug at its start, then its ticks.
            let later = old.clock.load(SeqCst) + 5;
            let clock = Arc::new(AtomicI64::new(later));
            let start = AdvancedPlug::new(
                folder.paths(),
                Box::new(move || {
                    options(&clock, vec![definition()], |_, _| {
                        panic!("no code is needed for it")
                    })
                }),
                Box::new(|| car_config::Os::here(false, Arc::new(Links))),
            );
            start.before_handover().unwrap();
            let new = Watcher::new(folder, later);
            assert_eq!(new.words().last().unwrap(), word, "{place:?}");
            new.run(END);
            assert_eq!(new.stand.sim().messages, 0, "{place:?}");
            assert!(!new.stand.sim().calls.contains(&"send"), "{place:?}");
            assert_eq!(ends(&new.words()), 1, "{place:?} {:?}", new.words());
            // What the old one could still say finds the claim ended.
            old.sim().dead = true;
            go.send(()).unwrap();
            while Arc::strong_count(&old) > 1 {
                std::thread::yield_now();
            }
            assert_eq!(ends(&new.words()), 1, "{place:?}");
            assert_eq!(old.sim().messages, left, "{place:?}");
        });
    }
}

#[test]
fn a_paused_recovery_claims_nothing_and_goes_on_later() {
    let folder = Folder::new("paused");
    let watcher = Watcher::armed(&folder);
    watcher.run(OPENS - 60);
    watcher
        .store
        .set_enabled(false, watcher.now() as f64)
        .unwrap();
    watcher.run(OPENS + 600);
    // Nothing is searched for either while no message may go.
    assert_eq!(watcher.stand.sim().looks, 0);
    assert!(!watcher.words().contains(&"claimed".to_owned()));
    watcher
        .store
        .set_enabled(true, watcher.now() as f64)
        .unwrap();
    watcher.run(OPENS + 3000);
    assert_eq!(watcher.stand.sim().messages, 1);
    assert_eq!(ends(&watcher.words()), 1);
}

#[test]
fn every_answer_of_the_sender_ends_the_claim_with_its_word() {
    for (n, (answer, word)) in [
        (Answer::Admitted { finished: false }, "outcome_unverified"),
        (Answer::WrongConversation, ""),
        (Answer::LimitAgain, ""),
        (Answer::FailedAfterAdmission, "failed_after_send"),
        (Answer::Unknown, "submission_unknown"),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = Folder::new(&format!("answer-{n}"));
        let watcher = Watcher::armed(&folder);
        watcher.stand.sim().ends = Some(answer);
        watcher.run(END);
        let words = watcher.words();
        assert_eq!(ends(&words), 1, "{answer:?} {words:?}");
        assert!(words.last().unwrap().contains(word), "{answer:?} {words:?}");
        assert_eq!(watcher.stand.sim().messages, 1);
    }
}
