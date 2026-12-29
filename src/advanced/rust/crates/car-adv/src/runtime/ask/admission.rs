use super::*;

impl Runtime {
    /// `_takes(definition, point, answer, arguments, admission)`: whether an answer is one to take at all.
    pub(super) fn takes(
        &self,
        definition: &CapabilityDef,
        point: Point,
        said: &Said,
        args: &[&Value],
        admission: Option<&Admission<'_>>,
    ) -> Py<bool> {
        if !taken(point, said) {
            return Ok(false);
        }
        if point == Point::Delivery && args.first().is_some_and(|record| route_ask(record)) {
            // v0.6.17 (#47 P-6): a route's P15 takes SILENT alone.
            return Ok(said.is(Alternative::Silent));
        }
        if point == Point::Admission {
            let facts = args.first().copied().unwrap_or(&NULL);
            let offered = match object(facts).and_then(|map| map.get("takes")) {
                Some(Value::Array(takes)) => said
                    .text()
                    .is_some_and(|word| takes.iter().any(|each| each.as_str_value() == Some(word))),
                _ => false,
            };
            return Ok(offered && self.since_armed(definition, facts));
        }
        if point == Point::Gates && relaxes(said) {
            let Some(admission) = admission else {
                return Ok(false);
            };
            let (row, _failed) = admission.get(self)?;
            let Some(row) = row else {
                return Ok(false);
            };
            let same = row.get("capability").and_then(|value| value.as_str_value())
                == Some(definition.id.as_str())
                && row.get("answer").and_then(|value| value.as_str_value()) == said.text();
            return Ok(same && self.on_since_taken(definition, row));
        }
        Ok(true)
    }

    /// `_since_armed(definition, facts)`: the failure completed once `definition` stood where it stands now.
    fn since_armed(&self, definition: &CapabilityDef, facts: &Value) -> bool {
        let since = self.since_of(&definition.id).flatten();
        let completed = number(field(facts, "completed_at"));
        matches!((since, completed), (Some(since), Some(completed)) if completed >= since)
    }

    /// `_on_since_taken(definition, row)`: on ever since it took the failure up, and never read down since.
    fn on_since_taken(&self, definition: &CapabilityDef, row: &Row) -> bool {
        let since = self.since_of(&definition.id).flatten();
        let taken = row.get("created_at").and_then(number);
        let down = self
            .down_at
            .borrow()
            .get(&definition.id)
            .copied()
            .unwrap_or(f64::NEG_INFINITY);
        matches!((since, taken), (Some(since), Some(taken)) if taken >= since && taken >= down)
    }

    /// `_unsure(record, admission)`: a record core never recovers alone that this runtime could not look at.
    pub(super) fn unsure(&self, record: &Value, admission: &Admission<'_>) -> Py<bool> {
        let category = field(record, "category").as_str_value();
        if !category.is_some_and(|category| ADMISSIBLE.contains(&category)) {
            return Ok(false);
        }
        Ok(self.unreadable.get() || admission.get(self)?.1)
    }

    /// `_remember(definition, facts, answer)`: P17's answer taken - which capability took the failure up, with which
    /// word, and the rule or the shape. A write that fails takes nothing up.
    pub(super) fn remember(
        &self,
        definition: &CapabilityDef,
        facts: &Value,
        answer: &Said,
    ) -> Py<bool> {
        let mut rule = Value::Null;
        match self.call_own(definition, |code| {
            code.rule_for(facts, &answer.to_value().unwrap_or(Value::Null))
        }) {
            Ok(Some(Ok(found))) => {
                if matches!(found, Value::Int(_)) {
                    rule = found;
                }
            }
            Ok(Some(Err(raised))) | Err(raised) => {
                self.tripped(definition, Some(facts), &raised);
                return Ok(false);
            }
            Ok(None) => {}
        }
        let Some(map) = object(facts) else {
            return Err(Raise("AttributeError"));
        };
        let shape = if definition.samples {
            let mut shape = car_machine::json::Map::new();
            for name in ["code", "status", "form", "has_message"] {
                shape.insert(name.into(), map.get(name).cloned().unwrap_or(Value::Null));
            }
            Value::Object(shape)
        } else {
            Value::Null
        };
        Ok(caught(self.faulted("admit").and_then(|()| {
            self.state.admit(
                map.get("interruption_id").unwrap_or(&Value::Null),
                &Value::Str(definition.id.as_str().into()),
                &answer.to_value().unwrap_or(Value::Null),
                &rule,
                &shape,
                &Value::Float(self.now()),
            )
        }))?
        .unwrap_or(false))
    }
}
