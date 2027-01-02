//! Core's own records, as a tick's view reads them.

use car_machine::domain::record::Record;
use car_machine::domain::states::RecordState;
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;
use car_policy::plug::{Read, View};

/// Core's records in these groups of states: a view that cannot read them says so.
pub(in crate::engine) fn core_records(
    view: &dyn View,
    groups: &[fn(RecordState) -> bool],
) -> Read<Vec<Record>> {
    let of = |group: &fn(RecordState) -> bool| {
        let group = *group;
        RecordState::ALL
            .iter()
            .copied()
            .filter(move |state| group(*state))
    };
    view.read_records(&groups.iter().flat_map(of).collect::<Vec<_>>())
}

/// Core's records that wait.
pub(in crate::engine) fn core_waiting(view: &dyn View) -> Read<Vec<Record>> {
    core_records(view, &[RecordState::is_waiting])
}

/// Whether a record of core's is of a usage limit.
pub(in crate::engine) fn waits_for_usage(row: &Record) -> bool {
    row.as_ref().category().present() == Some(FailureCategory::UsageLimit)
}
