use super::*;
use crate::outcome::{Stage, Start};
use crate::output::Name;
use car_machine::hash::{hex, sha256};

pub(super) fn file(home: &Folder, name: &str) -> Answer<bool> {
    match Home::inspect(home, Path::new(name))? {
        None => Ok(false),
        Some(Kind::File(_)) => {
            home.evidence(Path::new(name)).map_err(unreadable)?;
            Ok(true)
        }
        _ => Err(Unreadable::Invalid),
    }
}

pub(super) fn legacy(home: &Folder) -> Answer<bool> {
    Ok(file(home, home::REQUIRED[1])?
        && file(home, r"app\src\codex_auto_resume\__init__.py")?
        && file(home, home::REQUIRED[3])?)
}

pub(super) fn note(home: &Folder) -> Result<Option<Removal>> {
    if !file(home, REMOVING)? {
        return Ok(None);
    }
    let (bytes, _) = home.read(REMOVING, 128)?.ok_or(Fault::Damaged)?;
    Ok(Some(records::removal(&bytes)?))
}

pub(super) fn observe<'a>(
    home: &Folder,
    version: &'a str,
    confirmation: Option<&str>,
) -> Answer<ObservedHome<'a>> {
    let app = match Home::inspect(home, Path::new("app"))? {
        Some(Kind::Directory) => Some(home.child_folder(Path::new("app")).map_err(unreadable)?),
        None => None,
        _ => return Err(Unreadable::Changed),
    };
    let mut now = ObservedHome {
        created: home.directory_id().map_err(unreadable)?.1,
        manifest: version,
        ..Default::default()
    };
    if let Some(dir) = app {
        now.app_created = dir.directory_id().map_err(unreadable)?.1;
        now.edition = Some(forward::edition(home)?);
    }
    if let Some(answer) = confirmation {
        let id = addremove::installation_id(home.path()).ok_or(Unreadable::Changed)?;
        if answer.split_once('|').map(|p| p.0) != Some(id.as_str()) {
            return Err(Unreadable::Changed);
        }
        // The Dashboard's question covers only the current accounts folder.
        if Home::inspect(home, Path::new("accounts"))?.is_some() {
            let dir = home
                .child_folder(Path::new("accounts"))
                .map_err(unreadable)?;
            for name in data::children(&dir)? {
                let path = Path::new(&name);
                if path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("dat"))
                    && matches!(Home::inspect(&dir, path)?, Some(Kind::File(_)))
                {
                    now.saved_accounts = true;
                    break;
                }
            }
        }
    }
    Ok(now)
}

pub(super) fn confirm(
    home: &Folder,
    confirmation: Option<&str>,
    expected: &ObservedHome,
) -> Result<()> {
    if confirmation.is_some() {
        let version = forward::version(home).unwrap_or_default();
        if observe(home, &version, confirmation)? != *expected {
            return Err(Unreadable::Changed.into());
        }
    }
    Ok(())
}

#[derive(Default)]
struct Reply {
    lines: Vec<String>,
    invalid: bool,
}
impl Output for Reply {
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = event
            && line.stream == Stream::Out
        {
            if self.lines.len() == 2
                || line.text.len() > 131072
                || line.text.contains(['\r', '\n', '\0'])
            {
                self.invalid = true;
            } else {
                self.lines.push(
                    line.text
                        .strip_prefix("    ")
                        .unwrap_or(&line.text)
                        .to_owned(),
                );
            }
        }
        Ok(())
    }
}

pub(super) fn verify(
    home: &Folder,
    archive: bool,
    worker: &mut dyn Worker,
    out: &mut dyn Output,
) -> Result<String> {
    let location = home.path().to_string_lossy();
    if !archive
        && !file(home, OWNER)?
        && !file(home, r"config\.owned-by-codex-auto-resume")?
        && !file(home, "runtime.json")?
    {
        return Err(failed(out, F::Unverified(Location(&location))));
    }
    worker.counted_steps(false);
    let source = if archive {
        Source::Archive
    } else {
        Source::Verifier(home)
    };
    let mut reply = Reply::default();
    let name = Name("codex-auto-resume.exe");
    let result = worker.run(source, Role::Verify, &mut reply);
    match (result, reply.lines.as_slice()) {
        (Ok(0), [status, path]) if !reply.invalid && status == "owned" && !path.is_empty() => {
            Ok(path.clone())
        }
        (Ok(_), [status, _]) if status == "changed" => {
            Err(end(out, Outcome::Refused(Refusal::RemovalChanged)))
        }
        (Err(Unreadable::System(code)), _) => Err(failed(
            out,
            F::EngineStart(Start::Refused(name, code), Stage::Removal),
        )),
        (Ok(code), []) => Err(failed(
            out,
            F::EngineStart(Start::NoAnswer(name, code), Stage::Removal),
        )),
        _ => Err(failed(out, F::Unverified(Location(&location)))),
    }
}

const DATA: [&str; 3] = ["config", "logs", "accounts"];
const MEMBERS: [&str; 11] = [
    "config",
    "logs",
    "accounts",
    "app",
    "runtime",
    "runtimes",
    "uninstall",
    addremove::WINDOW,
    addremove::ICON,
    KEPT,
    home::REQUIRED[0],
];

fn key(value: &str) -> String {
    hex(&sha256(value.as_bytes()))
}

fn member(home: &Folder, name: &str) -> Result<String> {
    let path = Path::new(name);
    if home.inspect(path)?.is_none() {
        return Ok("-".into());
    }
    Ok(key(&format!("{:?}", home.evidence(path)?)))
}

fn snapshot(home: &Folder, mode: Removal) -> Result<RemovalProof> {
    let mut proof = RemovalProof {
        root: key(&home::canonical(home.path())?),
        members: std::array::from_fn(|_| String::new()),
        marked: [false; 3],
    };
    for (name, item) in MEMBERS.iter().zip(&mut proof.members) {
        *item = member(home, name)?;
    }
    if mode == Removal::Purge {
        for (name, marked) in DATA.iter().zip(&mut proof.marked) {
            *marked = file(home, &format!(r"{name}\{OWNER}"))?;
        }
    }
    Ok(proof)
}

pub(super) fn begin(
    store: &Store,
    home: &Folder,
    input: &Input,
    now: &ObservedHome,
    request: String,
    mode: Removal,
) -> Result<Coordinator> {
    let mut record = Coordinator::begin(Intent {
        transaction: input.transaction,
        user: car_platform::kernel::user_sid().ok_or(Unreadable::Denied)?,
        created: now.created,
        request,
        home: home.identity()?,
        source: now.edition.map(|edition| Release {
            edition,
            version: now.manifest.to_owned(),
        }),
        target: None,
        operation: Operation::Remove(mode),
        desktop: Desktop::Preserve,
        skip_startup: false,
        answered: false,
        running: false,
        stamp: input.stamp,
        inventory: store.inventory()?,
    })?;
    record.progress.removal = Some(snapshot(home, mode)?);
    Ok(record)
}

pub(super) fn check(home: &Folder, record: &Coordinator) -> Result<()> {
    let proof = record.progress.removal.as_ref().ok_or(Fault::Damaged)?;
    let (id, born) = home.directory_id()?;
    if id != record.intent.home
        || born != record.intent.created
        || proof.root != key(&home::canonical(home.path())?)
        || car_platform::kernel::user_sid().as_ref() != Some(&record.intent.user)
    {
        return Err(Unreadable::Changed.into());
    }
    if record.intent.operation == Operation::Remove(Removal::Purge) {
        for (name, marked) in DATA.iter().zip(proof.marked) {
            // Only the markers seen before the engine ran can grant permission.
            if !marked && file(home, &format!(r"{name}\{OWNER}"))? {
                return Err(Unreadable::Changed.into());
            }
        }
    }
    for (name, old) in MEMBERS.iter().zip(&proof.members) {
        let current = member(home, name)?;
        // The core can empty data folders. Program names can disappear
        // only when the corresponding destructive phase is already durable.
        let phase = record.progress.phase;
        let may_be_gone = match *name {
            "config" | "logs" | "accounts" => true,
            "app" | "runtime" | "runtimes" | r"app\bin\codex-auto-resume.exe" => {
                matches!(phase, RemovePrograms | RemoveEntry | FinishRemoval)
            }
            _ => phase == FinishRemoval,
        };
        if (current != *old && !(current == "-" && may_be_gone))
            || (matches!(phase, RemoveEntry | FinishRemoval)
                && matches!(*name, "app" | "runtime" | "runtimes")
                && current != "-")
        {
            return Err(Unreadable::Changed.into());
        }
    }
    Ok(())
}

/// This removal, begun before; or else the record of an installation that was cut short, or of a later version, as it
/// is: a removal needs nothing of it.
pub(super) fn prior(
    home: &Folder,
    binding: &str,
    keep_binding: &str,
    mode: Removal,
) -> Result<(Option<Coordinator>, Option<Vec<u8>>)> {
    let Some((bytes, _)) = home.read(PHASE, 2 * 1024 * 1024)? else {
        return Ok((None, None));
    };
    let record = match Coordinator::read(&bytes) {
        Ok(record) if matches!(record.intent.operation, Operation::Remove(_)) => record,
        Ok(_) | Err(Fault::Damaged | Fault::Newer(_)) => return Ok((None, Some(bytes))),
        Err(fault) => return Err(fault.into()),
    };
    let same =
        record.intent.operation == Operation::Remove(mode) && record.intent.request == binding;
    let explicit = mode == Removal::Purge
        && record.intent.operation == Operation::Remove(Removal::Keep)
        && record.intent.request == keep_binding
        && record.progress.phase != FinishRemoval;
    if !(same || explicit) || record.progress.child.is_some() {
        return Err(Fault::Damaged.into());
    }
    check(home, &record)?;
    Ok((Some(record), None))
}

pub(super) fn discard_stage(home: &Folder, name: &str) -> Result<()> {
    let stage = format!("{name}.writing");
    if file(home, &stage)? {
        data::retire(home, Path::new(&stage))?;
    }
    Ok(())
}

impl Run<'_> {
    // Older cores can remove a data marker before discovering a held
    // member. Re-mark only a previously marked, still identical folder.
    pub(super) fn restore_markers(&self) -> Result<()> {
        let proof = self
            .record
            .progress
            .removal
            .as_ref()
            .ok_or(Fault::Damaged)?;
        for (i, name) in DATA.iter().enumerate() {
            let dir = Path::new(name);
            if proof.marked[i] && self.home.inspect(dir)?.is_some() {
                let id = Records::directory_id(self.home, dir)?;
                if member(self.home, name)? != proof.members[i] {
                    return Err(Unreadable::Changed.into());
                }
                if !file(self.home, &format!(r"{name}\{OWNER}"))? {
                    discard_stage(self.home, &format!(r"{name}\{OWNER}"))?;
                    self.home.remark(dir, &id)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn ask_engine(
        &self,
        source: Source,
        worker: &mut dyn Worker,
        out: &mut dyn Output,
    ) -> Result<()> {
        worker.counted_steps(false);
        let mut response = Uninstall {
            out,
            notes: vec![],
            answered: false,
            overflow: false,
            kept: false,
        };
        let result = worker.run(source, Role::Uninstall(self.mode), &mut response);
        if result != Ok(0) {
            if response.kept {
                if self.mode == Removal::Purge {
                    programs::report_data(self.home, response.out);
                }
                return Err(failed(response.out, F::Problems));
            }
            return Err(failed(response.out, F::StopFailed));
        }
        if !response.answered || response.kept {
            return Err(failed(response.out, F::StopUnconfirmed));
        }
        if self.mode == Removal::Keep && !response.overflow {
            self.store.note_sign_in(
                &response
                    .notes
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            );
        }
        Ok(())
    }
}

struct Uninstall<'a> {
    out: &'a mut dyn Output,
    notes: Vec<String>,
    overflow: bool,
    kept: bool,
    answered: bool,
}
impl Output for Uninstall<'_> {
    fn emit(&mut self, event: Event) -> Answer<()> {
        if let Event::Line(line) = &event
            && line.stream == Stream::Out
        {
            self.answered |= line
                .text
                .trim()
                .strip_prefix("removed: ")
                .is_some_and(|s| !s.trim().is_empty());
            self.kept |= line.text.trim() == M::RuntimeKept.line().text;
            if self.notes.len() < 64 && line.text.len() <= 8192 {
                self.notes.push(line.text.clone());
            } else {
                self.overflow = true;
            }
        }
        let _ = self.out.emit(event);
        Ok(())
    }
}

// PHASE is the receipt for just this tail. It is removed last, so an
// interrupted deletion of the note cannot strand the owner marker.
pub(super) fn finish(home: &Folder, record: &Coordinator, out: &mut dyn Output) -> Result<()> {
    check(home, record)?;
    let (bytes, _) = home.read(PHASE, 2 * 1024 * 1024)?.ok_or(Fault::Damaged)?;
    if Coordinator::read(&bytes)? != *record
        || record.progress.phase != FinishRemoval
        || record.progress.checkpoint != Completed
    {
        return Err(Fault::Damaged.into());
    }
    for name in [REMOVING, OWNER, PHASE] {
        if file(home, name)? && Records::retire(home, name).is_err() {
            return Err(failed(
                out,
                F::Leftover(Location(&home.path().join(name).to_string_lossy())),
            ));
        }
    }
    Ok(())
}
