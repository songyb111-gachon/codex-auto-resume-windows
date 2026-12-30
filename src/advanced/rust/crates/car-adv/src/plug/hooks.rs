use super::*;

impl Plug for AdvancedPlug {
    fn edition(&self) -> Edition {
        Edition::Advanced
    }

    fn badge(&self) -> &'static str {
        "Advanced"
    }

    fn records(&self, view: &dyn View) -> Hook<Vec<Value>> {
        let found = failed(self.runtime().enter(|runtime| runtime.records(view)))?;
        Ok(if found.is_empty() {
            Answer::Defer
        } else {
            Answer::Is(found)
        })
    }

    fn gate(&self, name: &str, record: &Value, facts: &Value) -> Hook<Alternative> {
        Ok(decided(self.ask(
            Point::Gates,
            &[&Value::Str(name.into()), record, facts],
        )?))
    }

    fn text(&self, record: &Value, text: &Str) -> Hook<Str> {
        let said = self.ask(Point::Text, &[record, &Value::Str(text.clone())])?;
        Ok(match said {
            Said::Word(word) => Answer::Is(word.as_str().into()),
            Said::Value(value) => value.into_text().map_or(Answer::Defer, Answer::Is),
            _ => Answer::Defer,
        })
    }

    fn sender(&self, record: &Value) -> Hook<Box<dyn Channel>> {
        Ok(match self.ask(Point::Sender, &[record])? {
            Said::Channel(channel) => Answer::Is(channel),
            _ => Answer::Defer,
        })
    }

    fn outcome(&self, record: &Value, outcome: &str) -> Hook<Alternative> {
        Ok(decided(self.ask(
            Point::Outcome,
            &[record, &Value::Str(outcome.into())],
        )?))
    }

    fn schedule(&self, record: &Value, due: &Value) -> Hook<Alternative> {
        Ok(decided(self.ask(Point::Schedule, &[record, due])?))
    }

    fn tick(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        let errands = failed(self.runtime().enter(|runtime| runtime.tick(view)))?;
        Ok(match errands {
            Some(errands) => Answer::Is(Box::new(errands)),
            None => Answer::Defer,
        })
    }

    fn resident(&self, view: &dyn View) -> Hook<Box<dyn Errand>> {
        let errands = failed(self.runtime().enter(|runtime| runtime.resident(view)))?;
        Ok(match errands {
            Some(errands) => Answer::Is(Box::new(errands)),
            None => Answer::Defer,
        })
    }

    fn start_route(&self, request: &Value) -> Hook<Box<dyn StartRoute>> {
        let said = failed(self.runtime().enter(|runtime| runtime.start_route(request)))?;
        Ok(match said {
            Said::StartRoute(route) => Answer::Is(route),
            _ => Answer::Defer,
        })
    }

    fn surface(&self, name: Surface, facts: &Value) -> Hook<Value> {
        // `surfaces.answer(self.runtime, name, facts)` (seat S7.3a); what it lets out is a hook that raised.
        match self
            .runtime()
            .enter(|runtime| crate::surfaces::answer(runtime, name, facts))
        {
            Ok(Some(found)) => Ok(Answer::Is(found)),
            Ok(None) => Ok(Answer::Defer),
            Err(_) => Err(HookFailed),
        }
    }

    fn claim_ledger(
        &self,
        connection: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> Hook<Alternative> {
        let answer = failed(
            self.runtime()
                .enter(|runtime| runtime.claim(connection, record, now, carried)),
        )?;
        Ok(answer.map_or(Answer::Defer, Answer::Is))
    }

    fn partition(&self, records: &[Value]) -> Hook<Value> {
        let records = Value::Array(records.to_vec());
        let answer = failed(self.runtime().enter(|runtime| runtime.partition(&records)))?;
        Ok(answer.map_or(Answer::Defer, Answer::Is))
    }

    fn supervise(&self, facts: &Value) -> Hook<Alternative> {
        // v0.6.23 (python_choice): which Python the watcher runs under. D8 retired the picker, the maintainer's Q1 (a): DEFER.
        if let Value::Object(map) = facts
            && matches!(map.get("phase"), Some(Value::Str(phase)) if matches!(phase.as_str(), Some("runtime" | "runtime_failed")))
        {
            return Ok(Answer::Defer);
        }
        Ok(decided(failed(
            self.runtime().enter(|runtime| runtime.supervise(facts)),
        )?))
    }

    fn moved(&self, record: &Value, state: &str) -> Hook<()> {
        failed(self.runtime().enter(|runtime| runtime.moved(record, state)))?;
        Ok(Answer::Defer)
    }

    fn delivery(&self, record: &Value) -> Hook<Alternative> {
        Ok(decided(self.ask(Point::Delivery, &[record])?))
    }

    fn unloaded(&self, record: &Value) -> Hook<Unloaded> {
        Ok(match self.ask(Point::Unloaded, &[record])? {
            Said::Route(route) => Answer::Is(Unloaded::Route(route)),
            said => match said.text().and_then(Alternative::parse) {
                Some(word) => Answer::Is(Unloaded::Queued(word)),
                None => Answer::Defer,
            },
        })
    }

    fn admission(&self, failure: &Value) -> Hook<Alternative> {
        Ok(decided(self.ask(Point::Admission, &[failure])?))
    }

    fn sessions(&self) -> Hook<Vec<Value>> {
        let found = failed(self.runtime().enter(|runtime| runtime.sessions()))?;
        Ok(found.map_or(Answer::Defer, |words| {
            Answer::Is(
                words
                    .into_iter()
                    .map(|word| Value::Str(word.into()))
                    .collect(),
            )
        }))
    }

    fn eligibility(&self) -> Hook<Vec<Value>> {
        let found = failed(self.runtime().enter(|runtime| runtime.eligibility()))?;
        Ok(found.map_or(Answer::Defer, |words| {
            Answer::Is(
                words
                    .into_iter()
                    .map(|word| Value::Str(word.into()))
                    .collect(),
            )
        }))
    }

    fn notice(&self, facts: &Value) -> Hook<()> {
        // P20 (v0.6.20): told to push_notices only while the plug wants it, as Guarded.notice asks first; not read.
        self.ask(Point::Notice, &[facts])?;
        Ok(Answer::Defer)
    }

    fn power(&self, facts: &Value) -> Hook<Value> {
        Ok(match self.ask(Point::Power, &[facts])? {
            Said::Defer => Answer::Defer,
            said => said.to_value().map_or(Answer::Defer, Answer::Is),
        })
    }

    fn verify(&self, record: &Value) -> Hook<Alternative> {
        // P23 (v0.6.27 beta, seat GF2): core asks it only while this plug wants it (goal_continuation on or watched).
        // The record carries core's clock as `now`; the window, the goal's digest and the engine are the code's to judge.
        Ok(decided(self.ask(Point::Verify, &[record])?))
    }

    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(self.runtime().enter(|runtime| runtime.wants(point)))
    }

    fn before_handover(&self) -> Result<(), HookFailed> {
        self.runtime()
            .enter(|runtime| runtime.state.recover_cloud(runtime.now() as i64))
            .map(|_| ())
            .map_err(|_| HookFailed)
    }

    fn edition_changed(&self, _previous: Edition) -> Result<(), HookFailed> {
        // Entering from the standard edition turns every capability off; where no advanced state was ever written,
        // nothing can be on, and nothing is written now.
        self.runtime()
            .enter(|runtime| runtime.arming().edition_entered())
            .map(|_| ())
            .map_err(|_| HookFailed)
    }

    fn codex(&self, codex_exe: &str, codex_home: &str) -> Result<(), HookFailed> {
        // The Codex this installation's watcher drives, kept for the capabilities' own sessions (codex/inuse.py).
        let os = (self.os)();
        crate::codex::inuse::tell(&self.paths.home, codex_exe, codex_home, &os)
            .map_err(|_| HookFailed)
    }

    fn conversation_off(&self, thread_id: &str) -> Result<(), HookFailed> {
        failed(
            self.runtime()
                .enter(|runtime| runtime.conversation_off(&Value::Str(thread_id.into()))),
        )
    }

    fn start_held(&self) -> Result<Value, HookFailed> {
        Ok(self.runtime().enter(|runtime| runtime.start_held()))
    }

    fn supervise_held(&self) -> Result<Value, HookFailed> {
        Ok(self.runtime().enter(|runtime| runtime.supervise_held()))
    }

    fn served_elsewhere(&self) -> Result<Vec<String>, HookFailed> {
        // v0.6.26 final (S5): what a capability's own look last found the app main running instead (codex/inuse.py
        // `elsewhere`); nothing is opened or read here, and anything that goes wrong is the empty set.
        Ok(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::codex::inuse::elsewhere(Some(&self.paths.home))
        }))
        .map(|found| found.into_iter().collect())
        .unwrap_or_default())
    }
}
