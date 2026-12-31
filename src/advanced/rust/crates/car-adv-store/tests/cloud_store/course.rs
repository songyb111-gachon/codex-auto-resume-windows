//! The whole course from the closing to one message, over the real store, with a pretended Codex: what `Course::next` asks
//! for is done, and time passes. Every way a conversation can carry such a time is driven through it, and the process is
//! killed at every step.
use super::*;
use car_adv_policy::cloud_course::{Course, Found, Next, World};
use car_adv_policy::cloud_time::{Look, Owner, Reading, Shown, Usage};

const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const CLOSES: i64 = AT + 300;
const OPENS: i64 = AT + 2400;
const END: i64 = OPENS + 900;

#[derive(Clone, Copy, Debug)]
enum Event {
    Usage(Usage),
    /// The conversation changed.
    Touch(&'static str),
    Archive,
    /// Another account is signed in, or the first one again.
    Account(bool),
    Sleep(i64),
}
use Event::{Account, Archive, Sleep, Touch};
const CLOSED: Event = Event::Usage(Usage::Closed);
const OPEN: Event = Event::Usage(Usage::Open);
const PAID: Event = Event::Usage(Usage::Paid);

#[derive(Debug)]
struct Killed;

struct Codex {
    // Closed before its folder goes.
    state: AdvancedState,
    home: Home,
    course: Course,
    now: i64,
    events: Vec<(i64, Event)>,
    after_list: Option<Event>,
    usage: Usage,
    chats: Vec<(&'static str, i64)>,
    scopes: [Scope; 2],
    account: usize,
    /// What the picker prints beyond UTC. None: it prints ages alone.
    zone: Option<i64>,
    refuses: bool,
    /// The opening was a short one: the first message is refused by the limit, which opens again for good at this time.
    again: Option<i64>,
    sent: Vec<(i64, String)>,
    lists: usize,
    /// How many more steps the process lives.
    fuel: Option<usize>,
}

impl Codex {
    fn new(label: &str, events: &[(i64, Event)]) -> Self {
        let home = Home::new(label);
        let state = home.offered();
        arm(&state);
        let mut events = events.to_vec();
        events.sort_by_key(|(at, _)| *at);
        Codex {
            state,
            home,
            course: Course::default(),
            now: AT,
            events,
            after_list: None,
            usage: Usage::Open,
            chats: vec![(THREAD, AT - 40), (OTHER, AT - 50)],
            scopes: [scope(), Scope::new("viewer", "other").unwrap()],
            account: 0,
            zone: Some(0),
            refuses: false,
            again: None,
            sent: vec![],
            lists: 0,
            fuel: None,
        }
    }

    fn owner(&self) -> Owner {
        Owner::new(&self.scopes[self.account], "home").unwrap()
    }

    fn tick(&mut self) -> Result<(), Killed> {
        match &mut self.fuel {
            Some(0) => return Err(Killed),
            Some(left) => *left -= 1,
            None => {}
        }
        Ok(())
    }

    fn happen(&mut self, event: Event, at: i64) {
        match event {
            Event::Usage(usage) => self.usage = usage,
            Touch(thread) => {
                let chat = self.chats.iter_mut().find(|(id, _)| *id == thread).unwrap();
                chat.1 = at;
            }
            Archive => self.chats.retain(|(id, _)| *id != THREAD),
            Account(first) => self.account = usize::from(!first),
            Sleep(until) => self.now = self.now.max(until),
        }
    }

    fn pass(&mut self, until: i64) {
        self.now = self.now.max(until);
        while self.events.first().is_some_and(|(at, _)| *at <= self.now) {
            let (at, event) = self.events.remove(0);
            self.happen(event, at);
        }
    }

    fn shown(&self, at: i64) -> Vec<(&'static str, Shown)> {
        let shown = |updated: i64| {
            let age = at - updated;
            let unit = [86400, 3600, 60, 1]
                .into_iter()
                .find(|unit| age >= *unit)
                .unwrap_or(1);
            Shown {
                printed: self.zone.map(|zone| updated + zone),
                age: Some((age / unit * unit, (age / unit + 1) * unit)),
            }
        };
        self.chats
            .iter()
            .map(|(id, updated)| (*id, shown(*updated)))
            .collect()
    }

    fn world<T>(&self, answer: impl FnOnce(&World<'_>) -> T) -> T {
        let rows = self.state.cloud_rows(&self.scopes[self.account]).unwrap();
        let rows: Vec<_> = rows.iter().map(Recovery::row).collect();
        answer(&World {
            armed: true,
            owner: Some(&self.owner()),
            history: &self.state.cloud_usage().unwrap(),
            rows: &rows,
            now: self.now,
        })
    }

    fn keep(&mut self, found: Vec<Found>) -> Result<(), Killed> {
        for each in found {
            match each {
                Found::Keep(stopped) => {
                    self.state.observe_stopped(&stopped, self.now).unwrap();
                }
                Found::Cancel { id, .. } => {
                    assert!(self.state.cancel_cloud(&id, self.now).unwrap());
                }
            }
            self.tick()?;
        }
        Ok(())
    }

    fn step(&mut self) -> Result<(), Killed> {
        self.pass(self.now);
        let next = self.world(|world| self.course.next(world));
        let now = self.now;
        match next {
            Next::Nothing => panic!("it is armed"),
            Next::Recover => {
                assert_ne!(self.state.recover_cloud(now).unwrap(), 0);
                self.tick()?;
            }
            Next::Read => {
                self.pass(now + 2);
                let reading = Reading {
                    owner: self.owner(),
                    usage: self.usage,
                    at: self.now,
                };
                self.state.note_cloud_usage(reading, 0).unwrap();
                self.tick()?;
                self.course.read(self.now, true, Some(99.0));
            }
            Next::List => {
                let (owner, shown) = (self.owner(), self.shown(now));
                self.lists += 1;
                self.pass(now + 12);
                let seen: Vec<_> = shown
                    .into_iter()
                    .map(|(id, updated)| (id, look(&owner, id, updated, now)))
                    .collect();
                let mut course = self.course.clone();
                let found = self.world(|world| course.listed(world, now, true, &seen));
                self.course = course;
                self.keep(found)?;
                if self.usage == Usage::Open
                    && let Some(event) = self.after_list.take()
                {
                    self.happen(event, self.now);
                }
            }
            Next::Look { thread, .. } => {
                let (owner, shown) = (self.owner(), self.shown(now));
                self.pass(now + 10);
                let look = shown
                    .into_iter()
                    .find(|(id, _)| *id == thread)
                    .and_then(|(id, updated)| look(&owner, id, updated, now));
                let mut course = self.course.clone();
                let found = self.world(|world| course.looked(world, &thread, look.as_ref()));
                self.course = course;
                self.keep(found)?;
            }
            Next::Claim { id, due } => {
                self.state.observe_stopped(due.stopped(), now).unwrap();
                self.tick()?;
                let armed = self.state.cloud_armed().unwrap().unwrap();
                let mut db = Connection::open_in_memory().unwrap();
                db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,submitted_at,last_claim_at,attempt_count)").unwrap();
                assert!(self.state.attach(&db).unwrap());
                let tx = db.transaction().unwrap();
                let done = self.state.claim_stopped(&tx, &due, &armed, now).unwrap();
                tx.commit().unwrap();
                assert!(done);
                self.tick()?;
                self.course.claimed(&id, due.stopped().thread(), done);
            }
            Next::Send { id } => {
                self.course.handed(&id);
                self.tick()?;
                self.pass(now + 3);
                if self.refuses {
                    assert!(
                        self.state
                            .move_cloud(&id, Stage::NotSent, self.now)
                            .unwrap()
                    );
                    return self.tick();
                }
                let rows = self.state.cloud_rows(&self.scopes[self.account]).unwrap();
                let row = rows.into_iter().find(|row| row.id == id).unwrap();
                let chat = self.chats.iter_mut().find(|(id, _)| *id == row.thread);
                chat.unwrap().1 = self.now;
                self.sent.push((self.now, row.thread));
                self.tick()?;
                let mut ways = [Stage::Sent, Stage::Answering, Stage::Finished];
                if let Some(at) = self.again.take() {
                    self.usage = Usage::Closed;
                    self.events.push((at, OPEN));
                    ways = [Stage::Sent, Stage::Answering, Stage::LimitAgain];
                }
                for stage in ways {
                    assert!(self.state.move_cloud(&id, stage, self.now).unwrap());
                    self.tick()?;
                    self.pass(self.now + 20);
                }
            }
            Next::Settle { .. } => panic!("it is handed over at once"),
            Next::Wait { until } => {
                assert!(until > now, "it would ask for ever");
                self.pass(until);
            }
        }
        Ok(())
    }

    /// Runs to the end. Whether the process was killed on the way.
    fn run(&mut self, end: i64) -> bool {
        let mut killed = false;
        let mut steps = 0;
        while self.now < end {
            steps += 1;
            assert!(steps < 2000, "it does not come to rest");
            if self.step().is_err() {
                killed = true;
                break;
            }
        }
        killed
    }

    fn revive(&mut self) {
        self.state.close();
        self.state = self.home.offered();
        self.course = Course::default();
        self.fuel = None;
        self.now += 5;
    }

    fn words(&self) -> Vec<String> {
        let rows = self.state.journal(&Value::lit(ID), &500.into()).unwrap();
        rows.iter()
            .map(|row| {
                let line = format!("{row:?}");
                for secret in [THREAD, OTHER, self.scopes[0].digest(), "viewer"] {
                    assert!(!line.contains(secret));
                }
                let word = line.split("\"cloud.").nth(1);
                word.map_or(String::new(), |word| {
                    word.split('"').next().unwrap().to_owned()
                })
            })
            .filter(|word| !word.is_empty())
            .collect()
    }
}

fn look<'a>(owner: &'a Owner, thread: &'a str, updated: Shown, at: i64) -> Option<Look<'a>> {
    updated.printed?;
    Some(Look {
        owner,
        thread,
        updated,
        witness: None,
        running: None,
        at,
    })
}

fn usual(more: &[(i64, Event)]) -> Vec<(i64, Event)> {
    [&[(CLOSES, CLOSED), (OPENS, OPEN)], more].concat()
}

#[test]
fn every_way_to_carry_such_a_time_ends_in_one_message_or_none() {
    let touch = Touch(THREAD);
    let one = |at: i64| usual(&[(at, touch)]);
    let ways = [
        ("way 01 ran on and finished", one(AT + 900), None, 1),
        ("way 02 finished just before", one(CLOSES - 1), None, 0),
        ("way 03 stopped by the person", one(AT + 905), None, 1),
        ("way 04 stopped before the closing", one(AT + 100), None, 0),
        (
            "way 05 renamed while closed",
            usual(&[(AT + 900, touch), (AT + 1000, touch)]),
            None,
            1,
        ),
        ("way 05 renamed after it", one(AT + 900), Some(touch), 0),
        (
            "way 06 archived",
            usual(&[(AT + 900, touch), (AT + 2000, Archive)]),
            None,
            0,
        ),
        (
            "way 06 archived between the looks",
            one(AT + 900),
            Some(Archive),
            0,
        ),
        (
            "way 07 answered while closed",
            usual(&[(AT + 900, touch), (AT + 1500, touch)]),
            None,
            1,
        ),
        (
            "way 08 answered after the opening",
            usual(&[(AT + 900, touch), (OPENS + 1, touch)]),
            None,
            0,
        ),
        ("way 09 touched from elsewhere", one(AT + 1200), None, 1),
        (
            "way 10 continued by another PC",
            one(AT + 900),
            Some(touch),
            0,
        ),
        (
            "way 13 late reading, before it",
            usual(&[(AT + 200, Sleep(AT + 900)), (AT + 600, touch)]),
            None,
            0,
        ),
        (
            "way 13 late reading, after it",
            usual(&[(AT + 200, Sleep(AT + 900)), (AT + 1300, touch)]),
            None,
            1,
        ),
        (
            "way 14 nobody read",
            usual(&[(AT + 200, Sleep(OPENS + 9)), (AT + 900, touch)]),
            None,
            0,
        ),
        (
            "way 15 credits",
            usual(&[(AT + 900, touch), (OPENS - 400, PAID)]),
            None,
            0,
        ),
        ("way 16 another allowance", vec![(AT + 900, touch)], None, 0),
        (
            "way 17 another account",
            usual(&[
                (AT + 900, touch),
                (AT + 1000, Account(false)),
                (AT + 1700, Account(true)),
            ]),
            None,
            0,
        ),
        ("way 18 failed otherwise", one(AT + 910), None, 1),
    ];
    for (n, (way, events, after_list, sent)) in ways.into_iter().enumerate() {
        let mut codex = Codex::new(&format!("course-{n}"), &events);
        codex.after_list = after_list;
        assert!(!codex.run(END), "{way}");
        assert_eq!(codex.sent.len(), sent, "{way}");
        assert!(codex.lists <= 4, "{way}: {}", codex.lists);
        if way.starts_with("way 14") || way.starts_with("way 16") {
            assert_eq!(codex.lists, 0, "{way}");
        }
        let mut rows = codex.state.cloud_rows(&codex.scopes[0]).unwrap();
        if way == "way 06 archived between the looks" {
            // The search finds nothing any more and no list says why. A day after the opening the row ends by itself.
            assert!(rows[0].ended_at.is_none());
            codex.now = OPENS + 86400;
            assert!(!codex.run(OPENS + 88000));
            rows = codex.state.cloud_rows(&codex.scopes[0]).unwrap();
        }
        assert!(rows.iter().all(|row| row.ended_at.is_some()), "{way}");
        assert_eq!(
            rows.iter().filter(|row| row.claimed_at.is_some()).count(),
            sent,
            "{way}"
        );
    }
}

#[test]
fn a_time_that_cannot_be_trusted_and_a_running_turn_get_no_message() {
    // way 11: ages alone. way 12: another zone, and a clock ten minutes slow.
    for (n, zone) in [None, Some(9 * 3600), Some(600)].into_iter().enumerate() {
        let mut codex = Codex::new(&format!("zone-{n}"), &usual(&[(AT + 900, Touch(THREAD))]));
        codex.zone = zone;
        assert!(!codex.run(END));
        assert_eq!(codex.sent, []);
        assert_eq!(codex.state.cloud_rows(&codex.scopes[0]).unwrap(), []);
    }
    // way 19: the sender is the one that sees it, and one refusal is the end.
    let mut codex = Codex::new("running", &usual(&[(AT + 900, Touch(THREAD))]));
    codex.refuses = true;
    assert!(!codex.run(END));
    assert_eq!(codex.sent, []);
    let rows = codex.state.cloud_rows(&codex.scopes[0]).unwrap();
    assert_eq!((rows.len(), rows[0].state), (1, Stage::NotSent));
    assert_eq!(codex.words(), ["reset_known", "claimed", "given_up"]);
}

#[test]
fn a_message_that_a_short_opening_refused_is_not_followed_by_another() {
    let events = usual(&[(AT + 900, Touch(THREAD)), (AT + 1000, Touch(OTHER))]);
    let mut codex = Codex::new("short", &events);
    codex.again = Some(OPENS + 1800);
    assert!(!codex.run(OPENS + 3000));
    // The other conversation was still waiting and gets its one message at the true opening.
    let threads: Vec<_> = codex.sent.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(threads, [THREAD, OTHER]);
    assert!(codex.sent[1].0 > OPENS + 1800);
    let rows = codex.state.cloud_rows(&codex.scopes[0]).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].blocked_at, rows[1].blocked_at);
}

#[test]
fn two_conversations_and_two_closed_times_are_each_continued_once() {
    let events = usual(&[
        (AT + 900, Touch(THREAD)),
        (AT + 1000, Touch(OTHER)),
        (AT + 3600, CLOSED),
        (AT + 3900, Touch(THREAD)),
        (AT + 4500, OPEN),
    ]);
    let mut codex = Codex::new("two", &events);
    assert!(!codex.run(AT + 5400));
    let threads: Vec<_> = codex.sent.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(threads, [THREAD, OTHER, THREAD]);
    assert!(codex.sent.windows(2).all(|two| two[1].0 - two[0].0 >= 150));
    let words = ["claimed", "sent", "seen_answered", "done"];
    let seen = codex.words();
    for word in words.iter().chain(&["reset_known"]) {
        assert_eq!(seen.iter().filter(|w| w == word).count(), 3, "{word}");
    }
    let start = seen.iter().position(|word| word == "claimed").unwrap();
    assert_eq!(seen[start..start + 4], words);
}

#[test]
fn a_process_killed_at_any_step_sends_no_second_message() {
    let events = usual(&[(AT + 900, Touch(THREAD))]);
    let (mut fuel, mut lost) = (0, [0, 0]);
    loop {
        let mut codex = Codex::new("killed", &events);
        codex.fuel = Some(fuel);
        if !codex.run(END) {
            assert_eq!(codex.sent.len(), 1);
            break;
        }
        let rows = codex.state.cloud_rows(&codex.scopes[0]).unwrap();
        let flying = rows
            .iter()
            .any(|row| row.claimed_at.is_some() && row.ended_at.is_none());
        let before = codex.sent.len();
        codex.revive();
        if flying {
            // The dead process's row is settled first, and as what is known of it.
            assert_eq!(codex.world(|w| Course::default().next(w)), Next::Recover);
            let began = rows[0].state != Stage::Claimed;
            assert!(codex.step().is_ok());
            let word = ["submission_unknown", "outcome_unverified"][usize::from(began)];
            assert_eq!(codex.words().last().unwrap(), word);
            lost[usize::from(began)] += 1;
        }
        assert!(!codex.run(END));
        let expected = if flying { before } else { 1 };
        assert_eq!(codex.sent.len(), expected, "after {fuel} steps");
        fuel += 1;
    }
    assert!(fuel > 20 && lost[0] >= 2 && lost[1] >= 2, "{fuel} {lost:?}");
}

#[test]
fn every_stage_has_a_word_of_the_capability_s_journal() {
    let definition = car_adv_policy::cloud::definition();
    let steps = [
        Next::Look {
            id: String::new(),
            thread: String::new(),
        },
        Next::Send { id: String::new() },
    ];
    let words = Stage::ALL.map(Stage::word);
    let words = words
        .into_iter()
        .chain(steps.iter().filter_map(Next::word))
        .chain(["coverage_limited"]);
    let words: std::collections::BTreeSet<_> = words.collect();
    let codes = definition.codes.iter().map(String::as_str).collect();
    assert_eq!(words, codes);
}
