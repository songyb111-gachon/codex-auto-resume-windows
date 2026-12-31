//! The edition's plug and its route, as the same script.
use crate::byvalue::{Values, queued};
use crate::world::{Reply, Script, array, fields, said, shown};
use car_machine::json::{Str, Value, Value::Null};
use car_policy::plug::{
    Alternative, Answer, Channel, Edition, Hook, HookFailed, Point, Still, Unloaded, View,
};

struct Resumed(Script);
impl Resumed {
    fn script(&self) -> &Script {
        &self.0
    }
}
impl car_policy::plug::Route for Resumed {
    fn resume(
        &self,
        thread: &str,
        still: Option<&dyn Fn() -> bool>,
        words: Option<&Str>,
        client: Option<&str>,
    ) -> Value {
        let still = still.map(|look| look());
        let words = words
            .and_then(Str::as_str)
            .and_then(|text| text.lines().last());
        said!(
            self.script(),
            "RESUME",
            thread,
            format!("{still:?} {words:?} {client:?}")
        )
        .unwrap_or(Null)
    }
    fn takes_words(&self) -> Result<bool, HookFailed> {
        Ok(true)
    }
}

impl Script {
    fn answer(&self, hook: &'static str) -> Hook<Alternative> {
        let told = self.plug.lock().unwrap();
        Ok(told
            .as_ref()
            .and_then(|told| told.get(hook))
            .map_or(Answer::Defer, |word| Answer::Is(*word)))
    }
}

/// The plug's channel: the launch guard is asked again before the words are handed over.
impl Channel for Script {
    fn send(&self, thread: &str, words: &Str, client: Option<&str>, still: Still) -> Value {
        let words = words.as_str().and_then(|text| text.lines().last());
        self.note(format!("CHANNEL({thread},{words:?},{client:?})"));
        if !still() {
            return Null;
        }
        self.note("LAUNCH".into());
        if let Some(sent) = self.sent.lock().unwrap().take() {
            self.current.lock().unwrap().replace(sent);
        }
        self.answered("send").unwrap_or(Ok(Null)).unwrap_or(Null)
    }
}

impl Script {
    fn answered(&self, name: &str) -> Option<Reply> {
        self.answers.lock().unwrap().get(name).cloned()
    }
}

impl Values for Script {
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(match point {
            Point::Resident => false,
            Point::Records => self.answered("plug records").is_some(),
            _ => true,
        })
    }
    fn edition(&self) -> Edition {
        match self.answered("plug records") {
            Some(_) => Edition::Advanced,
            None => Edition::Standard,
        }
    }
    fn records(&self, _: &dyn View) -> Hook<Vec<Value>> {
        Ok(match self.answered("plug records") {
            Some(Ok(records)) => Answer::Is(array(records)),
            _ => Answer::Defer,
        })
    }
    fn sender(&self, _: &Value) -> Hook<Box<dyn Channel>> {
        Ok(match self.answered("plug channel") {
            Some(_) => Answer::Is(Box::new(self.clone())),
            None => Answer::Defer,
        })
    }
    fn resumes_after_pause(&self, _: &str) -> Result<bool, HookFailed> {
        Ok(self.answered("plug keeps no words").is_none())
    }
    fn gate(&self, name: &str, record: &Value, _: &Value) -> Hook<Alternative> {
        if name != "known_failure" {
            return Ok(Answer::Defer);
        }
        let started = fields(record).get("chain_started_at");
        self.note(format!(
            "plug.gate({name},{})",
            shown(started.unwrap_or(&Null))
        ));
        self.answer("gate")
    }
    fn schedule(&self, _: &Value, due: &Value) -> Hook<Alternative> {
        self.note(format!("plug.schedule({})", shown(due)));
        self.answer("schedule")
    }
    fn admission(&self, failure: &Value) -> Hook<Alternative> {
        self.note(format!("plug.admission({})", shown(failure)));
        self.answer("admission")
    }
    fn moved(&self, _: &Value, state: &str) -> Hook<()> {
        self.note(format!("plug.moved({state})"));
        Ok(Answer::Defer)
    }
    fn outcome(&self, record: &Value, state: &str) -> Hook<Alternative> {
        self.note(format!("plug.outcome({},{state})", shown(record)));
        Ok(Answer::Defer)
    }
    fn delivery(&self, _: &Value) -> Hook<Alternative> {
        self.note("plug.delivery".into());
        self.answer("delivery")
    }
    fn unloaded(&self, record: &Value) -> Hook<Unloaded> {
        let told: Vec<String> = [
            "holder",
            "app",
            "agent_host_version",
            "loaded",
            "queued_since",
        ]
        .iter()
        .filter_map(|name| Some(format!("{name}={}", shown(fields(record).get(*name)?))))
        .collect();
        self.note(format!("plug.unloaded({})", told.join(" ")));
        Ok(match self.answer("unloaded")? {
            Answer::Defer => Answer::Defer,
            Answer::Is(Alternative::Hold) => {
                Answer::Is(Unloaded::Route(Box::new(Resumed(self.clone()))))
            }
            Answer::Is(word) => queued(word),
        })
    }
}
