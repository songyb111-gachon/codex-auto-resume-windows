use super::*;
use car_policy::plug::{Answer, Hook, Plug, QueuedRoute, Route, Unloaded, UnloadedQuestion};
use std::sync::atomic::AtomicU64;

#[test]
fn an_unwritten_session_binding_refunds_the_reservation() {
    struct Session(world::Sim);
    impl Plug for Session {
        fn unloaded_question(&self, _: UnloadedQuestion<'_>) -> Hook<Unloaded> {
            Ok(Answer::Is(Unloaded::Queued(QueuedRoute::ToSession)))
        }
    }
    impl Backend for Session {
        fn app_identity(&self) -> Py<Value> {
            self.0.app_identity()
        }
        fn loaded(&self, _: &str, _: &Value) -> Py<Value> {
            Ok("elsewhere".into())
        }
        fn usage(&self) -> Py<Value> {
            self.0.usage()
        }
        fn session_holder(&self) -> Value {
            Value::Array(vec![42.into(), 11.into(), "1.0.0".into()])
        }
        fn send(&self, t: &str, p: &Str, g: &dyn LaunchGuard) -> Py<Value> {
            self.0.send(t, p, g)
        }
        fn delete_queue(&self, t: &str, q: &str) -> Py<Value> {
            self.0.delete_queue(t, q)
        }
    }
    let mut w = scratch("session-binding");
    w.engine.plug = Arc::new(Guarded::new(Box::new(Session(w.sim.clone()))));
    w.engine.backend = Box::new(Session(w.sim.clone()));
    let (_, id) = due(&mut w, world::QUEUED);
    let db = Connection::open(&w.store.path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER refuse BEFORE UPDATE OF gate_eval ON interruptions
        WHEN NEW.gate_eval LIKE '%session_owner%' BEGIN SELECT RAISE(ABORT,'busy'); END",
    )
    .unwrap();
    w.tick(130.);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    let row = w.store.get(&id).unwrap().unwrap();
    assert_eq!(row["attempt_count"], 0.into());
    assert_eq!(row["last_claim_at"], Value::Null);
    db.execute_batch("DROP TRIGGER refuse").unwrap();
    w.tick(130.);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
}

struct Opening(bool, Arc<AtomicU64>, world::Clock);
impl Plug for Opening {
    fn unloaded_question(&self, _: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        Ok(Answer::Is(if self.0 {
            Unloaded::Queued(QueuedRoute::QueueForOpen)
        } else {
            Unloaded::Route(Box::new(Opening(false, self.1.clone(), self.2.clone())))
        }))
    }
}
impl Route for Opening {
    fn resume(
        &self,
        _: &str,
        still: Option<&dyn Fn() -> bool>,
        _: Option<&Str>,
        _: Option<&str>,
    ) -> Value {
        self.2.turn(31.);
        let ok = still.unwrap()();
        if ok {
            self.1.fetch_add(1, Ordering::SeqCst);
        }
        Value::Object(Map::from([(
            "outcome".into(),
            if ok { "unknown" } else { "not_started" }.into(),
        )]))
    }
}
#[test]
fn usage_is_dated_when_the_read_finishes() {
    let mut w = scratch("usage-finished");
    w.engine.backend = Box::new(Slow(w.sim.clone(), w.clock.clone()));
    w.engine.clear_usage_cache();
    w.engine.usage().unwrap();
    assert_eq!(w.engine.usage_cached().unwrap().0, w.clock.now());
}

fn slow_open(queued: bool) {
    let calls = Arc::new(AtomicU64::new(0));
    let mut w = World::new(&format!("slow-route-{queued}"), &|_, _, clock| {
        Arc::new(Guarded::new(Box::new(Opening(
            queued,
            calls.clone(),
            clock,
        ))))
    });
    let (thread, id) = due(&mut w, world::QUEUED);
    w.sim.unloaded.lock().unwrap().insert(thread);
    w.engine.backend = Box::new(Slow(w.sim.clone(), w.clock.clone()));
    let clock = w.clock.clone();
    w.engine.presend_problem_replaced = Some(Box::new(move |_, _| {
        clock.turn(31.);
        Ok(None)
    }));
    w.tick(130.);
    assert_eq!(
        calls.load(Ordering::SeqCst) + w.sim.sends.load(Ordering::SeqCst),
        1,
        "{:?}",
        w.store.get(&id).unwrap().unwrap()["state"]
    );
}

#[test]
fn queue_for_open_refreshes_after_a_slow_last_look() {
    slow_open(true)
}
#[test]
fn a_route_refreshes_both_before_and_after_opening() {
    slow_open(false)
}

/// Something that happens to the conversation once its continuation is on the way.
type Meanwhile = Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>>;

/// A conversation the app does not hold: its continuation queued for opening, or a route of the edition's own.
#[derive(Clone)]
struct Away {
    queued: bool,
    act: Meanwhile,
    sent: Arc<AtomicU64>,
}
impl Plug for Away {
    fn unloaded_question(&self, _: UnloadedQuestion<'_>) -> Hook<Unloaded> {
        Ok(Answer::Is(if self.queued {
            Unloaded::Queued(QueuedRoute::QueueForOpen)
        } else {
            Unloaded::Route(Box::new(self.clone()))
        }))
    }
}
impl Route for Away {
    fn resume(
        &self,
        _: &str,
        still: Option<&dyn Fn() -> bool>,
        _: Option<&Str>,
        _: Option<&str>,
    ) -> Value {
        if let Some(act) = self.act.lock().unwrap().take() {
            act();
        }
        let ok = still.unwrap()();
        if ok {
            self.sent.fetch_add(1, Ordering::SeqCst);
        }
        Value::Object(Map::from([(
            "outcome".into(),
            if ok { "unknown" } else { "not_started" }.into(),
        )]))
    }
}

/// The queue as the product sends to it: the last look is asked for before the item is written.
struct Prepares(world::Sim);
impl Backend for Prepares {
    fn app_identity(&self) -> Py<Value> {
        self.0.app_identity()
    }
    fn loaded(&self, thread: &str, app: &Value) -> Py<Value> {
        self.0.loaded(thread, app)
    }
    fn usage(&self) -> Py<Value> {
        self.0.usage()
    }
    fn send(&self, t: &str, p: &Str, g: &dyn LaunchGuard) -> Py<Value> {
        if !g.prepared() {
            return Ok(Value::Object(Map::from([
                ("outcome".into(), "not_started".into()),
                ("error_code".into(), "queue_consent_refused".into()),
            ])));
        }
        self.0.send(t, p, g)
    }
    fn delete_queue(&self, t: &str, q: &str) -> Py<Value> {
        self.0.delete_queue(t, q)
    }
}

#[test]
fn what_a_person_does_while_a_routed_send_is_prepared_stops_it() {
    for queued in [true, false] {
        for change in ["nothing", "turn", "message"] {
            let name = format!("away-{queued}-{change}");
            let mut w = scratch(&name);
            let away = Away {
                queued,
                act: Arc::default(),
                sent: Arc::default(),
            };
            w.engine.plug = Arc::new(Guarded::new(Box::new(away.clone())));
            w.engine.backend = Box::new(Prepares(w.sim.clone()));
            let (thread, id) = due(&mut w, world::QUEUED);
            w.sim.unloaded.lock().unwrap().insert(thread.clone());
            let (sim, clock) = (w.sim.clone(), w.clock.clone());
            *away.act.lock().unwrap() = Some(Box::new(move || match change {
                "turn" => sim.home().complete(&thread, clock.now()),
                "message" => {
                    let queue = sim.home().root.join("queue_1.sqlite");
                    Connection::open(queue)
                        .unwrap()
                        .execute(
                            "INSERT INTO queued_items(id,thread_id,payload_json,queue_order)
                             VALUES('other',?1,'{}',1)",
                            [&thread],
                        )
                        .unwrap();
                }
                _ => {}
            }));
            if queued {
                let act = away.act.clone();
                w.engine.log_sink = Box::new(move |_, event, _| {
                    if event == "queue_submission_started"
                        && let Some(act) = act.lock().unwrap().take()
                    {
                        act();
                    }
                });
            }
            w.tick(130.);
            assert!(away.act.lock().unwrap().is_none(), "{name}");
            let sent = away.sent.load(Ordering::SeqCst) + w.sim.sends.load(Ordering::SeqCst);
            assert_eq!(sent, u64::from(change == "nothing"), "{name}");
            if change != "nothing" {
                let row = w.store.get(&id).unwrap().unwrap();
                assert_eq!(row["attempt_count"], 0.into(), "{name}");
                assert_eq!(row["last_claim_at"], Value::Null, "{name}");
            }
        }
    }
}
