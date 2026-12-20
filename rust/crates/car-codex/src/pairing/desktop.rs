//! The desktop may run app-server and exec-server from the same file or from different builds.
//! Parentage establishes which engines belong to the app. Only a database holder distinguishes
//! their roles. Never infer that role from the first pid, a direct parent, or a command line.

use std::cmp::Ordering;

use super::{
    Born, Error, Map, Result, Str, System, Value, app_main, born, database_holders, engine_row,
    field, held, index, lower, path_text, pyval, under_app,
};

fn descendants<'a>(system: &dyn System, rows: &'a [Value], main: &Value) -> Result<Vec<&'a Value>> {
    let pid = index(main, "pid")?;
    let mut engines = Vec::new();
    for row in rows {
        if engine_row(system, row) && under_app(system, rows, row, pid)? {
            engines.push(row);
        }
    }
    Ok(engines)
}

fn checked_identity(system: &dyn System, row: &Value) -> Result<Value> {
    let pid = index(row, "pid")?;
    let live = system.process_identity(pid)?;
    let same_path = match index(&live, "path")? {
        Value::Str(text) => text
            .code_points()
            .eq(lower(&path_text(row).unwrap_or_default())),
        _ => false,
    };
    if !same_path || !pyval::eq(pid, index(&live, "pid")?) {
        return Err(Error::Adapter("process_identity_changed"));
    }
    Ok(live)
}

fn checked_pair(
    system: &dyn System,
    main: &Value,
    engine: &Value,
    holder: Option<&Value>,
) -> Result<Value> {
    let app = checked_identity(system, main)?;
    let server = checked_identity(system, engine)?;
    let server_created = index(&server, "created")?;
    if let Some(holder) = holder
        && !pyval::eq(field(holder, "created"), server_created)
    {
        return Err(Error::Adapter("process_identity_changed"));
    }
    if pyval::order(server_created, index(&app, "created")?).map_err(Error::Python)?
        == Some(Ordering::Less)
    {
        return Err(Error::Adapter("process_parent_identity_invalid"));
    }
    let Value::Object(mut paired) = app else {
        return Err(Error::Adapter("process_identity_changed"));
    };
    paired.insert(Str::from("server"), server);
    Ok(Value::Object(paired))
}

/// The lineage query accepts a caller-supplied root PID even outside the inventory. Before
/// using a live pair, both endpoints must instead have a unique row and the same start time.
/// A PID can be reused even for the same executable during the inventory's three seconds.
fn confirm_snapshot(rows: &[Value], pair: &Value) -> Result<()> {
    for live in [pair, index(pair, "server")?] {
        let pid = index(live, "pid")?;
        let mut matches = rows.iter().filter(|row| pyval::eq(field(row, "pid"), pid));
        let (Some(row), None) = (matches.next(), matches.next()) else {
            return Err(Error::Adapter("desktop_server_missing_or_ambiguous"));
        };
        match born(row) {
            Born::At(at) if pyval::eq(at, index(live, "created")?) => {}
            Born::Untimed => {} // Older inventory rows with no creation-time field.
            _ => return Err(Error::Adapter("process_identity_changed")),
        }
    }
    Ok(())
}

/// For discovery and rediscovery only. Narrow different builds to one only on positive proof.
/// With no proof leave the original ambiguity intact. The selected file must still pass all
/// normal engine checks and bind_desktop must independently bind the live server before use.
pub(crate) fn paths_for_home(
    system: &dyn System,
    rows: &[Value],
    home: Option<&str>,
) -> Result<Vec<String>> {
    let main = app_main(system, rows)?;
    let engines = descendants(system, rows, main)?;
    let mut paths: Vec<_> = engines.iter().filter_map(|row| path_text(row)).collect();
    paths.sort();
    paths.dedup();
    if home.is_some() && paths.len() > 1 {
        let mut seen = std::collections::BTreeSet::new();
        paths.retain(|path| seen.insert(lower(path)));
        if paths.len() > 1
            && let Ok(holders) = database_holders(system, home)
            && let [(engine, holder)] = held(&engines, &holders).as_slice()
            && let Ok(pair) = checked_pair(system, main, engine, Some(holder))
            && confirm_snapshot(rows, &pair).is_ok()
            && let Some(path) = path_text(engine)
        {
            return Ok(vec![path]);
        }
    }
    Ok(paths)
}

/// The reference's identity query. A single engine at the configured path that nobody proves is reported with
/// server_holds=false. A running backend always uses bind_desktop.
pub fn desktop_pair(
    system: &dyn System,
    rows: &[Value],
    codex_exe: &str,
    codex_home: Option<&str>,
    require_holder: bool,
    seen: Option<&mut Map>,
) -> Result<Value> {
    let ambiguous = || Error::Adapter("desktop_server_missing_or_ambiguous");
    let main = app_main(system, rows)?;
    let engines = descendants(system, rows, main)?;
    let wanted = lower(codex_exe);
    let ours = |row: &&Value| lower(&path_text(row).unwrap_or_default()) == wanted;
    let configured: Vec<_> = engines.iter().copied().filter(ours).collect();
    if configured.is_empty() {
        return Err(ambiguous());
    }
    let holders = if codex_home.is_some() {
        database_holders(system, codex_home)?
    } else {
        Vec::new()
    };
    // Test all desktop builds together. A holder on a different path is a conflict, never
    // permission to rebind an explicit path.
    let mut owners = held(&engines, &holders);
    if !require_holder && configured.len() == 1 {
        // A per-file inventory can report the same process for BOTH state and queue.
        // Only identical evidence for the same row coalesces. Retain the reference's
        // strict uniqueness requirement for multiple candidates and require_holder.
        owners.dedup_by(|(a, x), (b, y)| {
            std::ptr::eq(*a, *b) && pyval::eq(field(x, "created"), field(y, "created"))
        });
    }
    let (engine, holder) = match owners.as_slice() {
        [(engine, holder)] if ours(engine) => (*engine, Some(*holder)),
        [] if !require_holder && configured.len() == 1 => {
            // One engine of ours and nobody seen holding the databases: paired as v0.6.26 pairs it, in the package or out of
            // it, with server_holds=false. Refusing it would end every recovery of an app that runs its engine from its own
            // package (#58) the day Codex keeps its databases elsewhere or Windows names no holder. If it is the exec-server
            // a restart left, nothing is sent: Backend::loaded asks that this process hold the conversation's own lock.
            for row in rows.iter().filter(|row| engine_row(system, row)) {
                let pid = field(row, "pid");
                pyval::hashable(pid).map_err(Error::Python)?;
                if holders
                    .iter()
                    .any(|each| pyval::eq(field(each, "pid"), pid))
                {
                    return Err(ambiguous());
                }
            }
            (configured[0], None)
        }
        _ => return Err(ambiguous()),
    };
    let paired = checked_pair(system, main, engine, holder)?;
    if let Some(seen) = seen {
        seen.insert(Str::from("server_holds"), Value::Bool(holder.is_some()));
    }
    Ok(paired)
}

/// Bind a backend to this home only. Never publish server_holds for a stale or ambiguous
/// process. The caller still checks the identity of the thread's exclusive writer.
pub fn bind_desktop(
    system: &dyn System,
    rows: &[Value],
    codex_exe: &str,
    home: &str,
    require_holder: bool,
    seen: &mut Map,
) -> Result<Value> {
    let mut facts = Map::new();
    let pair = desktop_pair(
        system,
        rows,
        codex_exe,
        Some(home),
        require_holder,
        Some(&mut facts),
    )?;
    confirm_snapshot(rows, &pair)?;
    *seen = facts;
    Ok(pair)
}
