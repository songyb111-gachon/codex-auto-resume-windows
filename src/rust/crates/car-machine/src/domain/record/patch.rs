use super::{Null, Object, Record, RecordState, Str, Text};
use crate::domain::newtypes::UnixSeconds;
use crate::lax::Decode;

/// One typed edit to a stored record or an outgoing message in memory.
///
/// ```compile_fail
/// use car_machine::domain::record::RecordPatch;
/// let edit = RecordPatch::State("queued");
/// ```
#[derive(Debug)]
pub enum RecordPatch {
    State(RecordState),
    QueueId(Option<Str>),
    ClientId(Option<Str>),
    InFlight,
    ClearWords,
    SentAt(UnixSeconds),
    Withdraw(bool),
}

impl Record {
    /// Apply edits in order. Repeated keys keep their first slot and last value.
    pub fn apply_patch<const N: usize>(&mut self, edits: [RecordPatch; N]) {
        let Object(row) = &mut self.object else {
            unreachable!("Record holds an object")
        };
        for edit in edits {
            let (name, value) = match edit {
                RecordPatch::State(state) => ("state", state.encode()),
                RecordPatch::QueueId(queue) => ("queue_id", queue.into()),
                RecordPatch::ClientId(client) => ("client_id", client.into()),
                RecordPatch::InFlight => ("state", Text(Str::lit("in_flight"))),
                RecordPatch::ClearWords => ("words", Null),
                RecordPatch::SentAt(at) => ("sent_at", at.to_value()),
                RecordPatch::Withdraw(on) => ("withdraw", on.into()),
            };
            row.insert(Str::lit(name), value);
        }
    }
}
