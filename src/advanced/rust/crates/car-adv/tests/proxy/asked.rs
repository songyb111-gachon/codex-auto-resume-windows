//! [`Asked`]: any code asked with values, a script's own hooks or a shipped code's typed ones.

use super::*;

/// Any code asked as a script asks it.
pub struct Asked<'a>(pub &'a mut dyn Code);

pub(crate) fn said<D: Into<Alternative>>(reply: Reply<D>) -> Spoke {
    Ok(match reply? {
        Answer::Is(word) => Said::Word(word.into()),
        Answer::Defer => Said::Defer,
    })
}

/// An errand a shipped code answered, as a script's own answer.
pub fn spoken(reply: Reply<Box<dyn Errand>>) -> Spoke {
    Ok(match reply? {
        Answer::Is(errand) => Said::Errand(errand),
        Answer::Defer => Said::Defer,
    })
}

/// `ask` with `value` as a record, an empty one where it is none.
pub(crate) fn on_record<R>(value: &Value, ask: impl FnOnce(RecordRef<'_>) -> R) -> R {
    let none = Value::Object(Map::new());
    let record = RecordRef::from_value(value).or_else(|| RecordRef::from_value(&none));
    ask(record.expect("an object is a record"))
}

fn on_gate<R>(args: &[&Value], ask: impl FnOnce(GateQuestion<'_>) -> R) -> R {
    let arg = |index: usize| args.get(index).copied().unwrap_or(&NULL);
    let gates: Vector = GateQuestion::read_gates(arg(2)).unwrap_or_default();
    let name = text(Some(arg(0))).unwrap_or_else(|| Str::from(""));
    on_record(arg(1), |record| {
        ask(GateQuestion::new(
            name.as_str().unwrap_or_default(),
            record,
            &gates,
        ))
    })
}

impl Asked<'_> {
    pub fn gate(&mut self, name: &Value, record: &Value, facts: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.gate(name, record, facts),
            None => said(on_gate(&[name, record, facts], |q| self.0.gate(q))),
        }
    }
    pub fn text(&mut self, record: &Value, words: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.text(record, words);
        }
        let Some(words) = text(Some(words)) else {
            return Ok(Said::Defer);
        };
        let said = on_record(record, |record| {
            self.0.text(TextQuestion::new(record, &words))
        })?;
        Ok(match said {
            Answer::Is(words) => Said::Value(Value::Str(words)),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn sender(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.sender(record);
        }
        Ok(
            match on_record(record, |record| self.0.sender(record.into()))? {
                Answer::Is(channel) => Said::Channel(channel),
                Answer::Defer => Said::Defer,
            },
        )
    }
    pub fn outcome(&mut self, record: &Value, outcome: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.outcome(record, outcome);
        }
        let word = text(Some(outcome)).unwrap_or_else(|| Str::from(""));
        let word = word.as_str().unwrap_or_default();
        said(on_record(record, |record| {
            self.0.outcome(OutcomeQuestion::new(record, word))
        }))
    }
    pub fn schedule(&mut self, record: &Value, due: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.schedule(record, due),
            None => said(on_record(record, |record| {
                self.0.schedule(ScheduleQuestion::from_due(record, due))
            })),
        }
    }
    pub fn start_route(&mut self, request: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.start_route(request);
        }
        Ok(match self.0.start_route(request.into())? {
            Answer::Is(route) => Said::StartRoute(route),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn partition(&mut self, records: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.partition(records);
        }
        let Value::Array(items) = records else {
            return Ok(Said::Defer);
        };
        let none = Value::Object(Map::new());
        let none = RecordRef::from_value(&none).expect("an object is a record");
        let rows: Vec<RecordRef<'_>> = items
            .iter()
            .map(|item| RecordRef::from_value(item).unwrap_or(none))
            .collect();
        Ok(match self.0.partition(PartitionQuestion::new(&rows))? {
            Answer::Is(count) => Said::Value(count.into()),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn records(&mut self, view: &dyn View) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.records(view);
        }
        Ok(match self.0.records(view)? {
            Answer::Is(rows) => Said::Value(Value::Array(rows.into_values())),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn tick(&mut self, view: &dyn View) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.tick(view),
            None => spoken(self.0.tick(view)),
        }
    }
    pub fn resident(&mut self, view: &dyn View) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.resident(view),
            None => spoken(self.0.resident(view)),
        }
    }
    pub fn tend(&mut self, view: &dyn View) -> Option<Spoke> {
        match self.0.any_code() {
            Some(code) => code.tend(view),
            None => self.0.tend(view).map(spoken),
        }
    }
    pub fn sessions(&mut self) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.sessions();
        }
        Ok(match self.0.sessions()? {
            Answer::Is(words) => Said::Set(session_values(&words)),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn eligibility(&mut self) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.eligibility();
        }
        Ok(match self.0.eligibility()? {
            Answer::Is(words) => Said::Set(widening_values(&words)),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn watched_due(&mut self, view: &dyn View) -> Option<Spoke> {
        if let Some(code) = self.0.any_code() {
            return code.watched_due(view);
        }
        let keys = self.0.watched_due(view)?;
        Some(keys.map(|keys| Said::Value(Value::Array(keys.into_iter().map(Value::Str).collect()))))
    }
    pub fn supervise(&mut self, facts: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.supervise(facts),
            None => said(self.0.supervise(facts.into())),
        }
    }
    pub fn delivery(&mut self, record: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.delivery(record),
            None => said(on_record(record, |record| self.0.delivery(record.into()))),
        }
    }
    pub fn unloaded(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.unloaded(record);
        }
        Ok(
            match on_record(record, |record| self.0.unloaded(record.into()))? {
                Answer::Is(Unloaded::Route(route)) => Said::Route(route),
                Answer::Is(Unloaded::Queued(word)) => Said::Word(word.into()),
                Answer::Defer => Said::Defer,
            },
        )
    }
    pub fn admission(&mut self, failure: &Value) -> Spoke {
        match self.0.any_code() {
            Some(code) => code.admission(failure),
            None => said(on_record(failure, |facts| self.0.admission(facts.into()))),
        }
    }
    pub fn notice(&mut self, facts: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.notice(facts);
        }
        Ok(match self.0.notice(facts.into())? {
            Answer::Is(()) => Said::Value(Point::Notice.as_str().into()),
            Answer::Defer => Said::Defer,
        })
    }
    pub fn power(&mut self, facts: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.power(facts);
        }
        Ok(match self.0.power(facts.into())? {
            Answer::Is(answer) => Said::Value(answer.into_value()),
            Answer::Defer => Said::Defer,
        })
    }
    /// A record with no clock of its own is asked with this moment.
    pub fn verify(&mut self, record: &Value) -> Spoke {
        if let Some(code) = self.0.any_code() {
            return code.verify(record);
        }
        let now = VerifyQuestion::from_told(record).map_or_else(
            || {
                std::time::UNIX_EPOCH
                    .elapsed()
                    .map_or(0.0, |since| since.as_secs_f64())
            },
            |q| q.now,
        );
        said(on_record(record, |record| {
            self.0.verify(VerifyQuestion::new(record, now))
        }))
    }

    pub fn rule_for(&mut self, facts: &Value, answer: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.rule_for(facts, answer);
        }
        let word = text(Some(answer))?;
        let word = AdmissionDecision::try_from(Alternative::parse(word.as_str()?)?).ok()?;
        let rule = on_record(facts, |facts| self.0.rule_for(facts.into(), word))?;
        Some(rule.map(|rule| rule.map_or(Value::Null, Value::Int)))
    }
    pub fn taken(
        &mut self,
        point: Point,
        answer: &Value,
        arguments: &[&Value],
    ) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.taken(point, answer, arguments);
        }
        let word = text(Some(answer))?;
        let word = GateDecision::try_from(Alternative::parse(word.as_str()?)?).ok()?;
        let taken = on_gate(arguments, |q| self.0.taken(q, word))?;
        Some(taken.map(|taken| {
            let mut kept = Map::new();
            if let Some(code) = taken.code {
                kept.insert("code".into(), Value::Str(code));
            }
            if let Some(sample) = taken.sample {
                kept.insert("sample".into(), Value::Object(sample));
            }
            Value::Object(kept)
        }))
    }
    pub fn not_taken(&mut self, record: &Value) -> Told {
        match self.0.any_code() {
            Some(code) => code.not_taken(record),
            None => on_record(record, |record| self.0.not_taken(record)),
        }
    }
    pub fn holds(&mut self, record: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.holds(record);
        }
        let held = on_record(record, |record| self.0.holds(record))?;
        Some(held.map(Value::Bool))
    }

    pub fn carries(&mut self, word: &Value) -> Option<Result<Value, Raised>> {
        if let Some(code) = self.0.any_code() {
            return code.carries(word);
        }
        let route = QueuedRoute::try_from(Alternative::parse(text(Some(word))?.as_str()?)?).ok()?;
        Some(self.0.carries(route)?.map(|carried| match carried {
            Carried::Together => Value::Bool(true),
            Carried::Apart(why) => why.map_or(Value::Null, |why| Value::Str(why.as_str().into())),
        }))
    }
    pub fn images_of(&mut self, record: &Value) -> Option<Spoke> {
        if let Some(code) = self.0.any_code() {
            return code.images_of(record);
        }
        let pictured = on_record(record, |record| self.0.pictured(record))?;
        Some(pictured.map(|pictured| Said::Value(Value::Bool(pictured))))
    }
    pub fn words_sent(&mut self, record: &Value) -> Told {
        match self.0.any_code() {
            Some(code) => code.words_sent(record),
            None => on_record(record, |record| self.0.words_sent(record)),
        }
    }

    /// The hook of `point`, called with the point's arguments.
    pub fn hook(&mut self, point: Point, args: &[&Value]) -> Spoke {
        let arg = |index: usize| args.get(index).copied().unwrap_or(&NULL);
        match point {
            Point::Gates => self.gate(arg(0), arg(1), arg(2)),
            Point::Text => self.text(arg(0), arg(1)),
            Point::Sender => self.sender(arg(0)),
            Point::Outcome => self.outcome(arg(0), arg(1)),
            Point::Schedule => self.schedule(arg(0), arg(1)),
            Point::Delivery => self.delivery(arg(0)),
            Point::Unloaded => self.unloaded(arg(0)),
            Point::Admission => self.admission(arg(0)),
            Point::StartRoute => self.start_route(arg(0)),
            Point::Supervision => self.supervise(arg(0)),
            Point::Notice => self.notice(arg(0)),
            Point::Power => self.power(arg(0)),
            Point::Verify => self.verify(arg(0)),
            _ => Err(Raised::missing()),
        }
    }
}
