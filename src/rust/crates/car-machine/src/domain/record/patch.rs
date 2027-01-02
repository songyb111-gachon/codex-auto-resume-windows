use super::{Null, Object, Record, RecordKind, RecordState, Str, Text};
use crate::domain::{ids, newtypes::UnixSeconds};
use crate::lax::Decode;

/// Delivery proof derived from the recovery's interruption id.
#[derive(Debug)]
pub struct RecoveryClientId(Str);

/// Delivery proof derived from the outgoing message's record id.
#[derive(Debug)]
pub struct OutgoingClientId(Str);

/// An edit to a recovery. Only recovery states and recovery proof fit here.
///
/// ```compile_fail
/// use car_machine::domain::record::RecordPatch;
/// let edit = RecordPatch::State("queued");
/// ```
/// ```compile_fail
/// use car_machine::domain::record::{RecordPatch, OutgoingClientId};
/// fn wrong(client: OutgoingClientId) { RecordPatch::ClientId(Some(client)); }
/// ```
#[derive(Debug)]
pub enum RecordPatch {
    State(RecordState),
    QueueId(Option<Str>),
    ClientId(Option<RecoveryClientId>),
}

/// An edit to an outgoing message, including its in-flight state.
///
/// ```compile_fail
/// use car_machine::domain::record::{OutgoingPatch, RecoveryClientId};
/// fn wrong(client: RecoveryClientId) { OutgoingPatch::ClientId(Some(client)); }
/// ```
#[derive(Debug)]
pub enum OutgoingPatch {
    QueueId(Option<Str>),
    ClientId(Option<OutgoingClientId>),
    InFlight,
    ClearWords,
    SentAt(UnixSeconds),
    Withdraw(bool),
}

/// A recovery selected by its key shape, without copying its contents.
///
/// ```compile_fail
/// use car_machine::domain::record::{OutgoingPatch, RecoveryMut};
/// fn wrong(mut row: RecoveryMut<'_>) { row.apply_patch([OutgoingPatch::InFlight]); }
/// ```
pub struct RecoveryMut<'a>(&'a mut Record);

/// An outgoing message selected by its key shape, even before a phase exists.
///
/// ```compile_fail
/// use car_machine::domain::{record::{RecordPatch, OutgoingMut}, states::RecordState};
/// fn wrong(mut row: OutgoingMut<'_>) { row.apply_patch([RecordPatch::State(RecordState::Queued)]); }
/// ```
pub struct OutgoingMut<'a>(&'a mut Record);

impl Record {
    pub fn recovery_mut(&mut self) -> Option<RecoveryMut<'_>> {
        (self.as_ref().kind() == RecordKind::Recovery).then_some(RecoveryMut(self))
    }

    pub fn outgoing_mut(&mut self) -> Option<OutgoingMut<'_>> {
        (self.as_ref().kind() == RecordKind::Outgoing).then_some(OutgoingMut(self))
    }
}

impl RecoveryMut<'_> {
    pub fn client_id(&self) -> Option<RecoveryClientId> {
        let key = self.0.as_ref().id().required().ok()?;
        Some(RecoveryClientId(Str::from(ids::continuation_client_id(
            key.as_text().as_str()?,
        ))))
    }

    /// Repeated keys keep their first slot and last value.
    pub fn apply_patch<const N: usize>(&mut self, edits: [RecordPatch; N]) {
        let Object(row) = &mut self.0.object else {
            unreachable!("Record holds an object")
        };
        for edit in edits {
            let (name, value) = match edit {
                RecordPatch::State(state) => ("state", state.encode()),
                RecordPatch::QueueId(queue) => ("queue_id", queue.into()),
                RecordPatch::ClientId(client) => ("recovery_client_id", client.map(|v| v.0).into()),
            };
            row.insert(Str::lit(name), value);
        }
    }
}

impl OutgoingMut<'_> {
    pub fn client_id(&self) -> Option<OutgoingClientId> {
        let key = self.0.as_ref().record_id().required().ok()?;
        Some(OutgoingClientId(Str::from(ids::continuation_client_id(
            key.as_str()?,
        ))))
    }

    pub fn apply_patch<const N: usize>(&mut self, edits: [OutgoingPatch; N]) {
        let Object(row) = &mut self.0.object else {
            unreachable!("Record holds an object")
        };
        for edit in edits {
            let (name, value) = match edit {
                OutgoingPatch::QueueId(queue) => ("queue_id", queue.into()),
                OutgoingPatch::ClientId(client) => ("client_id", client.map(|v| v.0).into()),
                OutgoingPatch::InFlight => ("state", Text(Str::lit("in_flight"))),
                OutgoingPatch::ClearWords => ("words", Null),
                OutgoingPatch::SentAt(at) => ("sent_at", at.to_value()),
                OutgoingPatch::Withdraw(on) => ("withdraw", on.into()),
            };
            row.insert(Str::lit(name), value);
        }
    }
}
