//! Every conversation that finished a turn in a stretch of time, with the tokens Codex counted for it and its project.

use std::collections::BTreeSet;

use car_codex::source::LocalSource;
use car_codex::sql::{self, Cell, Param};
use car_machine::domain::ids;
use car_policy::classify::{guards, projects};
use car_policy::settings::os::Os;

use super::turns::{Read, connect, unavailable};

const FINISHED: &str = "SELECT thread_id FROM thread_turns WHERE status='completed' AND completed_at >= ? \
                        GROUP BY thread_id ORDER BY max(completed_at) DESC";

pub struct Finished {
    pub thread: String,
    pub tokens: i64,
    /// The first 16 digits of its project's key.
    pub project: Option<String>,
}

/// The conversations of `home` with a turn completed at `since` or later, the latest first, however many there are: each
/// database is opened once for all of them. One without a count is left out.
pub fn finished(os: &dyn Os, home: &str, core: &LocalSource, since: i64) -> Read<Vec<Finished>> {
    let failed = |_| unavailable("the conversations cannot be read");
    let turns = connect(
        os,
        home,
        "history",
        &[("thread_turns", &["thread_id", "status", "completed_at"])],
    )?;
    let rows = sql::query(&turns, FINISHED, &[Param::Int(since)]).map_err(failed)?;
    drop(turns);
    let threads = connect(os, home, "state", &[("threads", &["id", "tokens_used"])])?;
    let columns = sql::columns(&threads, "threads").map_err(failed)?;
    let or_none = |name| match columns.iter().any(|each| each == name) {
        true => name,
        false => "NULL",
    };
    let one = format!(
        "SELECT tokens_used, {}, {} FROM threads WHERE id=?",
        or_none("project_id"),
        or_none("cwd")
    );
    let read = |id: &str| sql::first(&threads, &one, &[Param::Text(id)]).map_err(failed);
    let (mut found, mut seen) = (Vec::new(), BTreeSet::new());
    for row in rows {
        let Cell::Text(id) = row.at(0) else {
            continue;
        };
        if !ids::is_uuid(&row.at(0).value()) {
            continue;
        }
        let mut thread = id.clone();
        let mut known = read(&thread)?;
        if known.is_none() {
            // Codex keeps the turns of a conversation it split under an id of their own.
            let Ok(Some(owner)) = core.owner_of(&thread) else {
                continue;
            };
            known = read(&owner)?;
            thread = owner;
        }
        let Some(known) = known else {
            continue;
        };
        if let Some(tokens) = guards::tokens(&known.at(0).value())
            && seen.insert(thread.clone())
        {
            let project = projects::key_for(&known.at(1).value(), &known.at(2).value());
            found.push(Finished {
                thread,
                tokens,
                project: project
                    .filter(|key| key.chars().count() >= 16)
                    .map(|key| key.chars().take(16).collect()),
            });
        }
    }
    Ok(found)
}
