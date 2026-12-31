//! `Runtime.claim` (P11) and `Runtime.partition` (P12) (`runtime.py`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use car_machine::domain::record::RecordRef;
use car_machine::json::{Map, Value};
use car_policy::plug::{
    Alternative, Answer as HookAnswer, ClaimDecision as LedgerDecision, ClaimQuestion, Ledger,
    Point,
};
use car_policy::plug::{PartitionQuestion, WorkerCount};
use rusqlite::Connection;

use super::{ANSWER_WORDS, HookResult, Py, Raise, Runtime, key_of, object, vouched_by};
use crate::ledger::Answer;
use crate::vocabulary::{ArmingState, JournalCode};

type Claim = HookResult<HookAnswer<LedgerDecision>>;

/// Ignore the reported loan status. The first callback decides, even for a foreign handle.
fn first_loan(
    ledger: &mut dyn Ledger,
    mut claim: impl FnMut(Option<&Connection>) -> Claim,
) -> Claim {
    let mut answer = None;
    ledger.lend(&mut |lent| {
        if answer.is_none() {
            answer = Some(claim(lent.downcast_ref::<Connection>()));
        }
    });
    answer.unwrap_or_else(|| claim(None))
}

/// One entry of `_acted` as words: (point, capability, word).
pub type ActedEntry = (String, String, Option<String>);

/// `self.ledger.claim(connection, record, now, acted, verified=..., unvouched=...)` where a test replaced the
/// runtime's ledger's `claim` (`runtime.ledger.claim = holding_once`, test_advanced_subagent_told_at_send; a
/// `patch.object(runtime.ledger, "claim", side_effect=...)`): the advanced proxy's test seam (seat proxy5j). The
/// product installs none, and `claim` asks its own ledger.
pub type ReplacedClaim =
    dyn Fn(&Connection, &Value, f64, &Value, &Value, bool) -> crate::state::Result<Answer>;

thread_local! {
    static REPLACED_CLAIM: RefCell<Option<Rc<ReplacedClaim>>> = const { RefCell::new(None) };
}

/// `body` with the ledger's `claim` answered by `replaced` (the test seam above).
pub fn with_replaced_claim<R>(replaced: Rc<ReplacedClaim>, body: impl FnOnce() -> R) -> R {
    struct Restore(Option<Rc<ReplacedClaim>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            REPLACED_CLAIM.with(|held| *held.borrow_mut() = before);
        }
    }
    let before = REPLACED_CLAIM.with(|held| held.borrow_mut().replace(replaced));
    let _restore = Restore(before);
    body()
}

impl Runtime {
    /// `claim(connection, record, now, carried)`: P11 - the ledger, told which capabilities' answers this claim
    /// carries. A ledger that breaks costs its answer on a claim of core's own and holds a claim that carries one of
    /// the plug's.
    pub fn claim(
        &self,
        ledger: &mut dyn Ledger,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> HookResult<Option<Alternative>> {
        let answer = match RecordRef::from_value(record) {
            Some(row) => self.claim_question(ClaimQuestion::new(ledger, row, now, carried)),
            None => first_loan(ledger, |db| self.ordinary_claim(db, record, now, carried)),
        }?;
        Ok(match answer {
            HookAnswer::Is(choice) => Some(choice.into()),
            HookAnswer::Defer => None,
        })
    }

    pub(crate) fn claim_question(&self, q: ClaimQuestion<'_>) -> Claim {
        first_loan(q.connection, |db| {
            self.claim_on(db, q.record, q.now, q.carried)
        })
    }

    fn claim_on(
        &self,
        connection: Option<&Connection>,
        record: RecordRef<'_>,
        now: f64,
        carried: &[Point],
    ) -> Claim {
        if record.owns_claim() {
            let answered = match connection {
                Some(connection) => self
                    .ledger()
                    .record_in(connection, record.to_row(), now, || {
                        crate::codex::home::codex_home(&self.paths).ok()
                    })
                    .ok(),
                None => None,
            };
            return Ok(match answered {
                Some(Answer::Defer) => HookAnswer::Defer,
                _ => HookAnswer::Is(LedgerDecision::Hold), // a record that cannot be paid for is not sent
            });
        }
        self.ordinary_claim(connection, record.as_value(), now, carried)
    }

    fn ordinary_claim(
        &self,
        connection: Option<&Connection>,
        record: &Value,
        now: f64,
        carried: &[Point],
    ) -> Claim {
        let key = key_of(record);
        let entries: Vec<super::Acted> = self
            .acted
            .borrow_mut()
            .remove(&key)
            .map(|entries| entries.into_iter().collect())
            .unwrap_or_default();
        if carried.contains(&Point::Concurrency)
            && !entries.iter().any(|entry| entry.0 == Point::Concurrency)
        {
            return Ok(HookAnswer::Is(LedgerDecision::Hold)); // pooled, and nothing left to pay for it: one poll
        }
        let verified_word = Alternative::VerifiedReset.as_str();
        let vouched: Vec<&String> = entries
            .iter()
            .filter(|entry| {
                entry.0 == Point::Gates
                    && carried.contains(&entry.0)
                    && entry.2.as_deref() == Some(verified_word)
            })
            .map(|entry| &entry.1)
            .collect();
        let carrying: Vec<&String> = entries
            .iter()
            .filter(|entry| vouched_by(entry.0) && carried.contains(&entry.0))
            .map(|entry| &entry.1)
            .collect();
        let mut acted: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for (point, capability, word) in &entries {
            if carried.contains(point)
                && !(word.as_deref() == Some(verified_word) && !carrying.contains(&capability))
            {
                if !acted.contains_key(capability) {
                    order.push(capability.clone());
                }
                let words = acted.entry(capability.clone()).or_default();
                if let Some(word) = word.as_deref().filter(|word| ANSWER_WORDS.contains(word)) {
                    let word = Value::Str(word.into());
                    if !words.contains(&word) {
                        words.push(word);
                    }
                }
            }
        }
        let mut acted_value = Map::new();
        for capability in &order {
            let mut words = acted.remove(capability).unwrap_or_default();
            words.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
            acted_value.insert(capability.as_str().into(), Value::Array(words));
        }
        let verified: Vec<Value> = {
            let mut both: Vec<&String> = vouched
                .iter()
                .copied()
                .filter(|each| carrying.contains(each))
                .collect();
            both.sort();
            both.dedup();
            both.into_iter()
                .map(|each| Value::Str(each.as_str().into()))
                .collect()
        };
        let unvouched = vouched.iter().any(|each| !carrying.contains(each));
        let has_actions = !acted_value.is_empty();
        let acted = Value::Object(acted_value);
        let verified = Value::Array(verified);
        let replaced = REPLACED_CLAIM.with(|held| held.borrow().clone());
        let answered = match connection {
            Some(connection) => match replaced {
                Some(replaced) => replaced(connection, record, now, &acted, &verified, unvouched),
                None => self
                    .ledger()
                    .claim(connection, record, now, &acted, &verified, unvouched),
            }
            .map_err(|error| Raise(error.class())),
            None => Err(Raise("ProgrammingError")),
        };
        match answered {
            Ok(Answer::Defer) => {}
            Err(error) if !has_actions => return Err(error),
            Ok(Answer::Hold) | Err(_) => return Ok(HookAnswer::Is(LedgerDecision::Hold)),
        }
        if carried.contains(&Point::Text) {
            let texted: Vec<String> = entries
                .iter()
                .filter(|entry| entry.0 == Point::Text)
                .map(|entry| entry.1.clone())
                .collect();
            self.texted.borrow_mut().insert(key.clone(), texted);
        }
        if carried.contains(&Point::Concurrency) {
            // Journalled once the claim committed (`moved`): this runs inside its transaction.
            let pooled: Vec<String> = entries
                .iter()
                .filter(|entry| entry.0 == Point::Concurrency)
                .map(|entry| entry.1.clone())
                .collect();
            self.pooled.borrow_mut().insert(key, pooled);
        }
        Ok(HookAnswer::Defer)
    }

    /// `_acted` as the reference keeps it - {record key: (point, capability, word) of each answer acted on} - for the
    /// advanced proxy, which hands it to a test that reads it (seat proxy3's test seam; nothing in the product reads it
    /// this way).
    pub fn acted_entries(&self) -> Vec<(String, Vec<ActedEntry>)> {
        self.acted
            .borrow()
            .iter()
            .map(|(key, entries)| {
                (
                    key.clone(),
                    entries
                        .iter()
                        .map(|(point, capability, word)| {
                            (point.as_str().to_owned(), capability.clone(), word.clone())
                        })
                        .collect(),
                )
            })
            .collect()
    }

    /// `partition(records)`: P12 - how many sends may wait for their receipts at once: an armed capability's whole
    /// number, or DEFER (None). Each due record its ceilings leave a unit for is remembered as acted at CONCURRENCY.
    pub fn partition(&self, records: &Value) -> Py<Option<Value>> {
        Ok(self.worker_count(records)?.map(Into::into))
    }

    pub(crate) fn partition_question(
        &self,
        q: PartitionQuestion<'_>,
    ) -> super::HookResult<Option<WorkerCount>> {
        self.worker_count(&Value::Array(q.into_values()))
    }

    fn worker_count(&self, records: &Value) -> super::HookResult<Option<WorkerCount>> {
        let definitions = self.registry.at(Point::Concurrency);
        let Value::Array(items) = records else {
            return Ok(None);
        };
        if definitions.is_empty() {
            return Ok(None);
        }
        let states = self.states(false, &[]);
        for definition in definitions {
            let state = states.state_of(&definition.id);
            if state == ArmingState::Off {
                continue;
            }
            let answer = match self.call(definition, |code| code.partition(records)) {
                Ok(answer) => answer,
                Err(raised) => {
                    self.tripped(definition, None, &raised);
                    continue;
                }
            };
            let Some(workers) = answer.as_value().and_then(WorkerCount::checked) else {
                continue;
            };
            let word = Point::Concurrency.as_str();
            if state == ArmingState::Shadow {
                self.once(
                    JournalCode::WouldHave,
                    definition,
                    Point::Concurrency,
                    word,
                    None,
                )?;
                continue;
            }
            let mut paid = Vec::new();
            for record in items {
                if object(record).is_none() || self.is_skipped(&definition.id, &key_of(record)) {
                    continue;
                }
                if !self.ceiling(definition, record, false)? {
                    paid.push(key_of(record));
                }
            }
            if paid.is_empty() {
                self.once(
                    JournalCode::Ceiling,
                    definition,
                    Point::Concurrency,
                    word,
                    None,
                )?;
                continue;
            }
            for key in paid {
                self.acted.borrow_mut().entry(key).or_default().insert((
                    Point::Concurrency,
                    definition.id.clone(),
                    None,
                ));
            }
            return Ok(Some(workers));
        }
        Ok(None)
    }
}
