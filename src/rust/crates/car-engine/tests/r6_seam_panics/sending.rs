use super::*;
use car_engine::seam::WorkerSend;
use car_machine::lax::Lax;
use std::cell::Cell;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

type Answer = Result<Value, &'static str>;
fn answers() -> Vec<Answer> {
    vec![
        Err("ForeignFailure"),
        Ok(Value::Null),
        Ok(Value::Bool(false)),
        Ok(Value::Bool(true)),
        Ok(Value::from(1)),
        Ok(Value::lit("foreign")),
        Ok(Value::Array(vec![Value::Null])),
        Ok(Value::Object(Row::from([
            ("available".into(), true.into()),
            ("extra".into(), Value::Null),
        ]))),
    ]
}

struct Permission(Option<Answer>, Cell<usize>);
impl LaunchGuard for Permission {
    fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Answer {
        self.1.set(self.1.get() + 1);
        match &self.0 {
            Some(Ok(Value::Bool(b))) => Ok(body(*b)),
            Some(Err("after")) => {
                body(true);
                Err("after")
            }
            Some(reply) => reply.clone(),
            None => Err("missing"),
        }
    }
}

struct Sender {
    answer: Option<Answer>,
    lookups: AtomicUsize,
    sends: Arc<AtomicUsize>,
}
impl Sender {
    fn new(answer: Option<Answer>) -> Self {
        Self {
            answer,
            lookups: AtomicUsize::new(0),
            sends: Arc::default(),
        }
    }
    fn answer(&self) -> Answer {
        self.answer.clone().unwrap_or(Err("missing"))
    }
}
impl Backend for Sender {
    fn seek_writer(&self, thread: &str) -> Result<(), &'static str> {
        assert_eq!(thread, "id");
        self.answer().map(drop)
    }
    fn app_with_writer(&self, thread: &str) -> Result<(Value, bool), &'static str> {
        self.answer().map(|id| (id, thread == "proved"))
    }
    fn usage_image(&self) -> Option<car_engine::seam::UsageImage> {
        self.answer
            .as_ref()
            .map(|_| car_engine::seam::UsageImage::File(("program".into(), 1, 2)))
    }
    fn usage(&self) -> Answer {
        self.answer()
    }
    fn holder(&self, _: &str) -> Option<Answer> {
        self.answer.clone()
    }
    fn app_identity(&self) -> Answer {
        self.answer()
    }
    fn loaded(&self, _: &str, _: &Value) -> Answer {
        self.answer()
    }
    fn delete_queue(&self, _: &str, _: &str) -> Answer {
        self.answer()
    }
    fn queue_ready(&self) -> bool {
        false
    }
    fn send(&self, _: &str, _: &Str, guard: &dyn LaunchGuard) -> Answer {
        guard.enter(&mut |allowed| {
            if allowed {
                self.sends.fetch_add(1, SeqCst);
            }
            Value::Bool(allowed)
        })
    }
    fn worker_send(&self) -> Option<WorkerSend> {
        self.lookups.fetch_add(1, SeqCst);
        let result = self.answer.clone()?;
        let starts = self.sends.clone();
        Some(Arc::new(move |id, words, guard| {
            assert_eq!((id, words), ("thread", &Str::lit("message")));
            let mut response = Ok(Value::Bool(false));
            guard.enter(&mut |allowed| {
                if allowed {
                    starts.fetch_add(1, SeqCst);
                    response = result.clone();
                }
                Value::Bool(allowed)
            })?;
            response
        }))
    }
}

#[test]
fn backend_answers_preserve_an_absent_holder_and_an_opaque_usage_reply() {
    for reply in std::iter::once(None).chain(answers().into_iter().map(Some)) {
        let inner = Arc::new(Sender::new(reply.clone()));
        let backend: Caught<dyn Backend> = Caught(Box::new(inner.clone()));
        assert!(backend.usage_image() == inner.usage_image());
        assert_eq!(
            backend.try_seek_writer("id"),
            inner.seek_writer("id").map_err(Fault::from_class)
        );
        for id in ["proved", "unproved"] {
            let old = inner.app_with_writer(id);
            assert_eq!(backend.app_with_writer(id), old);
            assert_eq!(
                backend.try_app_with_writer(id),
                old.map_err(Fault::from_class)
            );
        }
        assert!(backend.queue_ready());
        assert_eq!(
            backend.try_usage().map(|r| r.0),
            reply
                .clone()
                .unwrap_or(Err("missing"))
                .map_err(Fault::from_class)
        );
        assert_eq!(
            backend.try_holder("id"),
            backend.holder("id").map(|v| v.map_err(Fault::from_class))
        );
        assert_eq!(
            backend.try_app_identity(),
            backend.app_identity().map_err(Fault::from_class)
        );
        assert_eq!(
            backend.try_app_for_thread("id"),
            backend.app_for_thread("id").map_err(Fault::from_class)
        );
        assert_eq!(
            backend.try_loaded("id", &Value::Null),
            backend
                .loaded("id", &Value::Null)
                .map_err(Fault::from_class)
        );
        assert_eq!(
            backend.try_delete_queue("id", "queue"),
            backend
                .delete_queue("id", "queue")
                .map_err(Fault::from_class)
        );
    }
}

#[test]
fn pooled_backend_lookup_count_is_two_and_invocation_is_one() {
    for reply in std::iter::once(None).chain(answers().into_iter().map(Some)) {
        for permission in std::iter::once(None)
            .chain(answers().into_iter().map(Some))
            .chain([Some(Err("after"))])
        {
            let run = |typed: bool, wrapped: bool| {
                let inner = Arc::new(Sender::new(reply.clone()));
                let backend: Caught<dyn Backend> = Caught(Box::new(inner.clone()));
                let guard = Permission(permission.clone(), Cell::new(0));
                let words = Str::lit("message");
                let backend: &dyn Backend = if wrapped { &backend } else { inner.as_ref() };
                let answer = if typed {
                    backend
                        .try_worker_send()
                        .and_then(|_| backend.try_worker_send())
                        .map(|send| send("thread", &words, &guard))
                } else {
                    backend
                        .worker_send()
                        .and_then(|_| backend.worker_send())
                        .map(|send| send("thread", &words, &guard).map_err(Fault::from_class))
                };
                (
                    answer,
                    inner.lookups.load(SeqCst),
                    guard.1.get(),
                    inner.sends.load(SeqCst),
                )
            };
            let old = run(false, false);
            assert_eq!(run(false, true), old);
            assert_eq!(run(true, true), old);
            let present = reply.is_some();
            assert_eq!(
                (old.1, old.2, old.3),
                (
                    if present { 2 } else { 1 },
                    usize::from(present),
                    usize::from(
                        present && matches!(permission, Some(Ok(Value::Bool(true)) | Err("after")))
                    )
                )
            );
        }
    }
}

#[test]
fn permission_is_the_callback_not_the_receipt() {
    for permission in std::iter::once(None)
        .chain(answers().into_iter().map(Some))
        .chain([Some(Err("after"))])
    {
        let guard = Permission(permission, Cell::new(0));
        let mut old = vec![];
        let mut new = vec![];
        let first = guard.enter(&mut |b| {
            old.push(b);
            Value::lit("receipt")
        });
        let second = guard.try_enter(&mut |b| {
            new.push(b);
            Value::lit("receipt")
        });
        assert_eq!(
            (second, new, guard.1.get()),
            (first.map_err(Fault::from_class), old, 2)
        );
        let backend: Caught<dyn Backend> = Caught(Box::new(Sender::new(None)));
        assert_eq!(
            backend.try_send("thread", &Str::lit("text"), &guard),
            backend
                .send("thread", &Str::lit("text"), &guard)
                .map_err(Fault::from_class)
        );
    }
}

struct Draft(Answer, Rc<Cell<usize>>);
impl OnceWords for Draft {
    fn words(&self, _: &str) -> Answer {
        self.1.set(self.1.get() + 1);
        self.0.clone()
    }
    fn unchanged(&self, _: &str, _: &Value) -> Answer {
        self.0.clone()
    }
    fn remove(&self, _: &str, _: &Value) -> Answer {
        self.0.clone()
    }
    fn restore(&self, _: &str, _: &Value) -> Result<(), &'static str> {
        self.0.clone().map(drop)
    }
    fn prune(
        &self,
        keep: &mut dyn FnMut(&str) -> Result<bool, &'static str>,
    ) -> Result<(), &'static str> {
        keep("item").map(drop)
    }
}
fn text(value: Option<Lax<Str>>) -> Value {
    value.map_or(Value::Null, |v| v.to_value())
}

#[test]
fn preparing_keeps_decline_plain_draft_and_failure_separate() {
    for reply in answers() {
        for folder in ["", "folder"] {
            for proof in [Ok(true), Ok(false), Err("foreign")] {
                let reads = Rc::new(Cell::new(0));
                let words: Caught<dyn OnceWords> =
                    Caught(Box::new(Draft(reply.clone(), reads.clone())));
                let proofs = Cell::new(0);
                let prove = || {
                    proofs.set(proofs.get() + 1);
                    proof
                };
                let old = Draft(reply.clone(), reads.clone())
                    .preparing("key", folder, &prove)
                    .map_err(Fault::from_class);
                let before = (reads.take(), proofs.take());
                let legacy = words
                    .preparing("key", folder, &prove)
                    .map_err(Fault::from_class);
                assert_eq!(
                    (&legacy, reads.take(), proofs.take()),
                    (&old, before.0, before.1)
                );
                let new = words
                    .try_preparing("key", folder, &|| prove().map_err(Fault::from_class))
                    .map(|p| p.map(text));
                assert_eq!(
                    (new, reads.take(), proofs.take()),
                    (old, before.0, before.1)
                );
                assert_eq!(
                    before,
                    (
                        1,
                        usize::from(
                            !folder.is_empty() && matches!(&reply,Ok(v) if *v!=Value::Null)
                        )
                    )
                );
                assert_eq!(
                    words.try_words("key").map(text),
                    reply.clone().map_err(Fault::from_class)
                );
            }
        }
    }
}
#[test]
fn word_updates_and_callback_failures_survive() {
    let seen = Str::lit("seen");
    for reply in answers() {
        let d: Caught<dyn OnceWords> = Caught(Box::new(Draft(reply, Rc::default())));
        let value = Value::Str(seen.clone());
        assert_eq!(
            d.try_unchanged("key", Some(&seen))
                .map(|r| r.map_or(Value::Null, |v| v.to_value())),
            d.unchanged("key", &value).map_err(Fault::from_class)
        );
        assert_eq!(
            d.try_remove("key", &seen).map(|v| v.to_value()),
            d.remove("key", &value).map_err(Fault::from_class)
        );
        assert_eq!(
            d.try_restore("key", &seen),
            d.restore("key", &value).map_err(Fault::from_class)
        );
        assert_eq!(d.try_forget("key"), Ok(()));
        assert_eq!(d.try_ready("key", true), Ok(true));
        let failure = Fault::of("Foreign", "reason");
        assert_eq!(
            d.try_prune(&mut |key| {
                assert_eq!(key, "item");
                Err(failure.clone())
            }),
            Err(failure.clone())
        );
        assert_eq!(d.try_prune(&mut |_| Ok(true)), Ok(()));
    }
    let d: Caught<dyn OnceWords> = Caught(Box::new(Draft(Ok(Value::lit("words")), Rc::default())));
    let fault = Fault::of("Foreign", "proof");
    assert_eq!(
        d.try_preparing("key", "home", &|| Err(fault.clone())),
        Err(fault)
    );
}

#[test]
fn worker_invocation_is_caught_and_lookup_is_not() {
    let backend: Caught<dyn Backend> = Caught(Box::new(World::default()));
    let send = backend.try_worker_send().unwrap();
    for _ in 0..2 {
        assert_eq!(
            send("", &Str::lit(""), &Guard),
            Err(Fault::from_class("Exception"))
        );
    }
    let exploding: Caught<dyn Backend> = Caught(Box::new(World {
        explode: true,
        ..World::default()
    }));
    assert!(catch(|| exploding.try_worker_send()).is_err());
    assert_eq!(
        exploding.try_holder("id"),
        Some(Err(Fault::from_class("Exception")))
    );
    assert_eq!(exploding.try_usage(), Err(Fault::from_class("Exception")));
}

struct Worker;
impl car_engine::launches::WorkerStore for Worker {
    fn submission_guard(&self, key: &str, body: &mut dyn FnMut(bool) -> Value) -> Answer {
        match key {
            "broken" => Err("Foreign"),
            _ => Ok(body(key == "grant")),
        }
    }
    fn close(&self) -> Result<(), &'static str> {
        Err("Close")
    }
}
#[test]
fn worker_open_permission_and_close_preserve_failures() {
    use car_engine::launches::{LaunchPool, TryCall, TryOpener, WorkerStore};
    for key in ["grant", "broken", "foreign", ""] {
        let old = Worker.submission_guard(key, &mut Value::Bool);
        assert_eq!(
            Worker.try_submission_guard(key, &mut Value::Bool),
            old.map_err(Fault::from_class)
        );
        assert_eq!(Worker.try_close(), Err(Fault::from_class("Close")));
        let open: TryOpener = Arc::new(|| Ok(Box::new(Worker)));
        let mut pool =
            LaunchPool::with_opener(1, open, Box::new(|| 0.), Box::new(|_| unreachable!()));
        let slot = pool.take(&mut |_, _| unreachable!());
        let call: TryCall = Box::new(|guard| {
            guard.try_enter(&mut |b| Value::Object(Row::from([("allowed".into(), b.into())])))
        });
        pool.try_launch(slot, call, Some(key.to_string()), ());
        let mut replies = vec![];
        pool.close(&mut |(), reply| replies.push(reply));
        let expected = if key == "broken" {
            ("outcome", Value::lit("unknown"))
        } else {
            ("allowed", Value::Bool(key == "grant"))
        };
        assert_eq!(replies, [Row::from([(expected.0.into(), expected.1)])]);
    }
}

// The file may explicitly decline even though the payload reader exists.
struct Prepared(World, Option<Answer>);
impl OnceWords for Prepared {
    fn preparing(
        &self,
        _: &str,
        _: &str,
        _: &dyn Fn() -> Result<bool, &'static str>,
    ) -> Result<Option<Value>, &'static str> {
        self.0.calls.borrow_mut().push("prepare".into());
        self.1.clone().transpose()
    }
    fn words(&self, _: &str) -> Answer {
        unreachable!()
    }
    fn unchanged(&self, id: &str, seen: &Value) -> Answer {
        self.0.unchanged(id, seen)
    }
    fn remove(&self, id: &str, seen: &Value) -> Answer {
        self.0.remove(id, seen)
    }
    fn restore(&self, id: &str, seen: &Value) -> Result<(), &'static str> {
        self.0.restore(id, seen)
    }
    fn prune(
        &self,
        keep: &mut dyn FnMut(&str) -> Result<bool, &'static str>,
    ) -> Result<(), &'static str> {
        self.0.prune(keep)
    }
}

#[test]
fn preparing_keeps_the_whole_tick_including_the_launch() {
    for reply in std::iter::once(None).chain(answers().into_iter().map(Some)) {
        let run = |typed: bool| {
            let w = World::default();
            w.current.replace(Some(r6_world::record()));
            w.once.replace(reply.clone().and_then(Result::ok));
            let mut engine = w.engine();
            let file: Box<dyn OnceWords> = Box::new(Prepared(w.clone(), reply.clone()));
            engine.once_words = Some(if typed { Box::new(Caught(file)) } else { file });
            let result = engine.tick();
            (
                result,
                w.calls.take(),
                w.current.take(),
                w.sent.take(),
                w.once.take(),
            )
        };
        let old = run(false);
        assert_eq!(run(true), old, "{reply:?}");
        assert_eq!(old.1.iter().filter(|c| *c == "prepare").count(), 1);
        let launches = old.1.iter().filter(|c| *c == "launch").count();
        match reply {
            None | Some(Err(_)) => assert_eq!(launches, 0),
            Some(Ok(Value::Null | Value::Str(_))) => assert_eq!(launches, 1),
            _ => (),
        }
    }
}
