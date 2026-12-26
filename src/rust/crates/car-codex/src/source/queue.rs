//! Following our own continuation: the marker rows, the queued rows, foreign queued turns and `later_turns`.

use super::*;

impl LocalSource {
    // ------------------------------------------------------------------------------------------------------
    // Following our own continuation.
    //
    // Every query below that returns stored content is bounded by `instr(...,marker)>0`, so the only message text
    // that can ever leave SQL is our own continuation. Every query over anyone else's rows returns counts, booleans
    // and ids - never content.
    //
    // `marker` is what proves a continuation is ours (`ids::is_delivery_proof`): the marker at the end of its words,
    // or - for one the advanced edition sent with none (P15) - the client id it was queued under, which Codex keeps
    // on the message. Either is looked for the same way, so the bound is the same: a row that holds our proof.
    // ------------------------------------------------------------------------------------------------------
    fn identity_of(thread_id: &str, marker: &str) -> Result<()> {
        if !is_uuid(thread_id) || !proof(marker) || marker == thread_id {
            return Err(Error::source("Invalid delivery identity"));
        }
        Ok(())
    }

    /// `_following(thread_id, marker)`: `identity_of`, then every id the conversation's turns are recorded under,
    /// none the marker.
    pub(super) fn following(&self, thread_id: &str, marker: &str) -> Result<Vec<String>> {
        Self::identity_of(thread_id, marker)?;
        let chain = self.ids(thread_id)?;
        if chain.iter().any(|each| each == marker) {
            return Err(Error::source("Invalid delivery identity"));
        }
        Ok(chain)
    }

    /// `marker_rows(thread_id, marker)`: every history row that holds our marker, with the facts about its own turn:
    /// the turn a continuation started is that row's, never "the latest turn" - a person may already have started
    /// another.
    pub fn marker_rows(&self, thread_id: &str, marker: &str) -> Result<Vec<Map>> {
        let chain = self.following(thread_id, marker)?;
        let rows = self.with_db("history", |connection| {
            let mut parameters = texts(&chain);
            parameters.push(Param::Text(marker));
            Ok(sql::query(
                connection,
                &format!(
                    "SELECT i.thread_id, i.turn_id, i.item_id, i.item_json, t.rollout_ordinal, t.status, \
                     t.first_user_item_id IS NULL AS first_unset, \
                     coalesce(t.first_user_item_id = i.item_id, 0) AS starts_turn \
                     FROM thread_items i LEFT JOIN thread_turns t \
                     ON t.thread_id=i.thread_id AND t.turn_id=i.turn_id \
                     WHERE {} AND i.item_type='userMessage' AND instr(i.item_json,?)>0",
                    of(&chain, "i.thread_id")
                ),
                &parameters,
            )?)
        })?;
        let mut found = Vec::new();
        for row in &rows {
            let index = row
                .get("thread_id")
                .text()
                .and_then(|id| chain.iter().position(|each| each == id))
                .ok_or(Error::Python("ValueError"))?;
            let placed = rollout::placed(&row.dict(), &Value::from(thread_id), index);
            if let Some(one) = marker_row(&placed, marker)? {
                found.push(one);
            }
        }
        Ok(found)
    }

    /// `queued_rows(thread_id, marker)`: our own queued items: ids and client ids only.
    pub fn queued_rows(&self, thread_id: &str, marker: &str) -> Result<Vec<Map>> {
        self.queued_items(thread_id, marker, false)
    }

    /// The watch also compares the one text item with what it sent. No
    /// message content leaves this reader, even if the marker survived an edit.
    pub fn queued_fingerprints(&self, thread_id: &str, marker: &str) -> Result<Vec<Map>> {
        self.queued_items(thread_id, marker, true)
    }

    fn queued_items(&self, thread_id: &str, marker: &str, fingerprint: bool) -> Result<Vec<Map>> {
        Self::identity_of(thread_id, marker)?;
        self.with_db("queue", |connection| {
            let rows = sql::query(
                connection,
                "SELECT id,payload_json FROM queued_items WHERE thread_id=? AND instr(payload_json,?)>0",
                &[Param::Text(thread_id), Param::Text(marker)],
            )?;
            let mut found = Vec::new();
            for row in &rows {
                let payload = json_of(&row.value("payload_json")).unwrap_or(Value::Null);
                let queue_id = row.value("id");
                if ids::is_uuid(&queue_id) && queue_has_marker(&payload, marker) {
                    let client = match &payload {
                        Value::Object(map) => match map.get("UserInput") {
                            Some(Value::Object(input)) => input.get("client_id").cloned().unwrap_or(Value::Null),
                            _ => Value::Null,
                        },
                        _ => Value::Null,
                    };
                    let mut item = obj(vec![
                        ("id", queue_id),
                        ("client_id", if ids::is_client_id(&client) { client } else { Value::Null }),
                    ]);
                    if fingerprint {
                        item.insert("words_hash".into(), crate::payload::queue_words_hash(&payload));
                    }
                    found.push(item);
                }
            }
            Ok(found)
        })
    }

    /// `queue_row(thread_id, queue_id, marker)`: whether the queued item with this exact id still exists, and still
    /// is ours: one with our id but not our marker is one somebody edited in Codex, and only that fact is returned.
    pub fn queue_row(&self, thread_id: &str, queue_id: &str, marker: &str) -> Result<Map> {
        Self::identity_of(thread_id, marker)?;
        if !is_uuid(queue_id) {
            return Err(Error::source("Invalid queue identity"));
        }
        let row = self.with_db("queue", |connection| {
            Ok(sql::first(
                connection,
                "SELECT instr(payload_json,?)>0 AS has_marker FROM queued_items WHERE thread_id=? AND id=?",
                &[Param::Text(marker), Param::Text(thread_id), Param::Text(queue_id)],
            )?)
        })?;
        Ok(obj(vec![
            ("exists", Value::Bool(row.is_some())),
            (
                "has_marker",
                Value::Bool(
                    row.as_ref()
                        .is_some_and(|each| each.get("has_marker").truthy()),
                ),
            ),
        ]))
    }

    /// `foreign_queued(thread_id, marker)`: how many items on this thread's queue are not ours. A number only.
    pub fn foreign_queued(&self, thread_id: &str, marker: &str) -> Result<i64> {
        Self::identity_of(thread_id, marker)?;
        self.with_db("queue", |connection| {
            let row = sql::first(
                connection,
                "SELECT count(*) FROM queued_items WHERE thread_id=? AND instr(payload_json,?)=0",
                &[Param::Text(thread_id), Param::Text(marker)],
            )?;
            Ok(match row.as_ref().map(|each| each.at(0)) {
                Some(Cell::Int(count)) => *count,
                _ => 0,
            })
        })
    }

    /// `later_turns(thread_id, after_ordinal, marker)`: turns after the failed one, each ours, someone else's, or not
    /// yet knowable - booleans and ids only. One whose first user message is not projected yet is "undetermined" while
    /// it runs (it cannot have started our item); finished without any user message (a hook blocked it, or Codex
    /// started it), someone else's.
    pub fn later_turns(
        &self,
        thread_id: &str,
        after_ordinal: &Value,
        marker: &str,
    ) -> Result<Vec<Map>> {
        let chain = self.following(thread_id, marker)?;
        if !pyval::is_int(after_ordinal) {
            return Err(Error::source("Invalid ordinal"));
        }
        let (condition, values) = Self::after(&chain, after_ordinal, "t.")?;
        let rows = self.with_db("history", |connection| {
            let mut parameters = vec![Param::Text(marker)];
            parameters.extend(values.iter().copied());
            Ok(sql::query(
                connection,
                &format!(
                    "SELECT t.thread_id, t.turn_id, t.status, t.rollout_ordinal, \
                     t.first_user_item_id IS NOT NULL AS has_first, \
                     EXISTS(SELECT 1 FROM thread_items i WHERE i.thread_id=t.thread_id \
                     AND i.item_id=t.first_user_item_id AND i.item_type='userMessage' \
                     AND instr(i.item_json,?)>0) AS first_is_ours \
                     FROM thread_turns t WHERE {condition}"
                ),
                &parameters,
            )?)
        })?;
        let mut placed: Vec<Map> = Vec::new();
        for row in &rows {
            let index = row
                .get("thread_id")
                .text()
                .and_then(|id| chain.iter().position(|each| each == id))
                .ok_or(Error::Python("ValueError"))?;
            placed.push(rollout::placed(&row.dict(), &Value::from(thread_id), index));
        }
        sort_by_ordinal(&mut placed)?;
        let (slots, order) = Self::orders(&chain);
        if slots != order {
            // Keep each part's sorted rows together in time order. The stored
            // ordinal still names its original slot. Missing ordinals stay last.
            let ranks: Vec<_> = slots
                .iter()
                .map(|id| order.iter().position(|part| part == id))
                .collect();
            let rank = |row: &car_machine::json::Map| {
                row.get("rollout_ordinal")
                    .and_then(whole)
                    .and_then(|n| usize::try_from(n.div_euclid(SPAN)).ok())
                    .and_then(|slot| ranks.get(slot).copied().flatten())
                    .unwrap_or(usize::MAX)
            };
            car_machine::pyval::sort_by(&mut placed, &mut |a, b| rank(a).cmp(&rank(b)));
        }
        placed.iter().map(|row| Ok(later_turn(row)?)).collect()
    }
}
