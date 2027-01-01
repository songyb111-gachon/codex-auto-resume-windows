use super::*;
use request::{ObservedHome, Previous, Refusal};

pub(super) const STATE: &str = r"config\state.sqlite";
pub(super) const CORE: &str = home::REQUIRED[0];

pub(super) fn file(root: &Folder, name: impl AsRef<Path>) -> Answer<bool> {
    Ok(matches!(
        Home::inspect(root, name.as_ref())?,
        Some(Kind::File(_))
    ))
}
pub(crate) fn edition(root: &Folder) -> Answer<Edition> {
    let src = Path::new(r"app\src");
    let mut found = false;
    if Home::inspect(root, src)? == Some(Kind::Directory) {
        Home::visit(root, Some(src), &mut |name| {
            found = name == ADVANCED_PACKAGE;
            !found
        })?;
    }
    Ok(
        if found && file(root, src.join(ADVANCED_PACKAGE).join("__init__.py"))? {
            Edition::Advanced
        } else {
            Edition::Standard
        },
    )
}
pub(crate) fn version(root: &Folder) -> Option<String> {
    manifest_version(root, records::MANIFEST)
}
/// The version of the program in `app`, or none where it does not say one.
pub fn app_version(app: &Path) -> Option<String> {
    manifest_version(&Folder::open(app).ok()?, r".codex-plugin\plugin.json")
}
pub(super) fn manifest_version(root: &Folder, name: &str) -> Option<String> {
    let (bytes, _) = root.read(name, 1024 * 1024).ok()??;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let mut fields = car_machine::json::from_slice_bounded(bytes, 100)
        .ok()?
        .into_object()
        .ok()?;
    let mut indexes = fields
        .keys()
        .enumerate()
        .filter_map(|(i, k)| k.as_str()?.eq_ignore_ascii_case("version").then_some(i));
    let i = indexes.next()?;
    if indexes.next().is_some() {
        return None;
    }
    let (_, field) = fields.shift_remove_index(i)?;
    Some(field.into_text().ok()?.as_str()?.trim().to_owned())
}

pub(super) fn leaf(path: &str) -> Name<'_> {
    Name(path.rsplit('\\').next().unwrap_or(path))
}

fn pending_line(root: &Folder) -> Result<Option<String>> {
    if !matches!(records::pending(root, "")?, State::Interrupted(..)) {
        return Ok(None);
    }
    let (bytes, _) = root
        .read(records::PENDING, 4096)?
        .ok_or(Unreadable::Changed)?;
    Ok(Some(
        String::from_utf8(bytes)
            .map_err(|_| Fault::Damaged)?
            .trim_start_matches('\u{feff}')
            .to_owned(),
    ))
}

fn previous<'a>(
    root: &Folder,
    state: &'a State,
    manifest: &'a str,
    sign_in: Option<bool>,
) -> Result<Option<Previous<'a>>> {
    if let State::Interrupted(p, _) = state {
        return Ok(Some(match p.origin {
            Origin::Existing(edition) => Previous::Existing {
                edition,
                version: p.version(),
            },
            _ => Previous::First {
                skip_startup: p.skip,
            },
        }));
    }
    if let Some((bytes, _)) = root.read(REMOVING, 64)? {
        return Ok(Some(
            if records::removal(&bytes)? == request::Removal::Purge && file(root, STATE)? {
                Previous::Existing {
                    edition: edition(root)?,
                    version: manifest,
                }
            } else {
                Previous::First {
                    skip_startup: sign_in == Some(false),
                }
            },
        ));
    }
    Ok(None)
}

pub(super) fn unclaimed(home: &Folder, names: &[String], out: &mut dyn Output) -> Stop {
    let path = home.path().to_string_lossy();
    failed(out, F::Unclaimed(Location(&path), names))
}

/// A program folder that is a link leads out of the installation. Name it before
/// anything is read below it, and change nothing.
pub(super) fn linked(home: &Folder, out: &mut dyn Output) -> Result<()> {
    let found = links(home)?;
    if found.is_empty() {
        return Ok(());
    }
    let stop = failed(out, F::Unresolved { removal: false });
    for path in found {
        say(out, M::Link(Location(&path.to_string_lossy())));
        say(out, M::MoveBack(Location(&home.path().to_string_lossy())));
    }
    Err(stop)
}

pub(super) fn links(home: &Folder) -> Answer<Vec<std::path::PathBuf>> {
    let mut found = Vec::new();
    for tree in ["app", "runtime"] {
        if Home::inspect(home, Path::new(tree))? == Some(Kind::Link) {
            found.push(home.path().join(tree));
        }
    }
    Ok(found)
}

pub(super) fn title(out: &mut dyn Output) {
    lines(out, [M::Blank, M::Title, M::Blank].map(M::line));
}

/// The Python layout, whose interpreter is gone from every later one.
pub(super) fn legacy(home: &Folder) -> Answer<bool> {
    Ok(!file(home, CORE)? && file(home, r"app\src\codex_auto_resume\__init__.py")?)
}

/// What stands in this home before anything of it is settled or replaced, as the bootstrap sees it too.
pub(super) struct Seen {
    pub(super) app: bool,
    edition: Option<Edition>,
    pub(super) manifest: String,
    runs: bool,
    pending: Option<String>,
}
impl Seen {
    pub(super) fn of(home: &Folder, retry: bool) -> Result<Self> {
        let app = Home::inspect(home, Path::new("app"))?.is_some();
        Ok(Self {
            app,
            edition: if app { Some(edition(home)?) } else { None },
            manifest: version(home).unwrap_or_default(),
            runs: file(home, home::REQUIRED[1])? || file(home, CORE)?,
            pending: if retry { pending_line(home)? } else { None },
        })
    }
    pub(super) fn observed(&self) -> ObservedHome<'_> {
        ObservedHome {
            edition: self.edition,
            manifest: &self.manifest,
            version: if self.runs { &self.manifest } else { "" },
            pending: self.pending.as_deref(),
            resume: None,
            sign_in_left: None,
            created: 0,
            app_created: 0,
            saved_accounts: false,
        }
    }
}

impl Locked<'_> {
    pub fn forward(
        &self,
        input: Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        let result = self.start(input, io);
        if let Err(stop) = &result
            && stop.fault.is_some()
            && stop.recovery.is_none()
        {
            say(io.out, M::RetrySetup);
        }
        result
    }

    fn start(
        &self,
        input: Input<'_>,
        io: &mut Services<'_, impl Environment, impl Transport>,
    ) -> Result<Success> {
        let Input {
            home,
            payload,
            profile,
            excluded,
            switches,
            origin,
            mut answers,
            reply,
            transaction,
            stamp,
            written,
            uninstaller,
            reopen,
            goes_on: _,
            unstarted: _,
            said: _,
            followed,
        } = input;
        let mut flags =
            Request::switches(&origin, switches).map_err(|e| end(io.out, Outcome::Refused(e)))?;
        if followed.is_none() {
            title(io.out);
        }
        let root = home::canonical(home.path())?;
        let archive = home::canonical(payload.path())?;
        if home::inside(&root, &archive)
            || home::inside(&archive, &root)
            || !home::location(home.path(), Some(home), excluded)?
        {
            return Err(failed(io.out, F::InvalidLocation));
        }
        let target = Release {
            edition: edition(payload)?,
            version: version(payload).unwrap_or_default(),
        };
        let request = flags.binding(&origin);
        let Followed {
            core,
            compared,
            before,
            owed: _,
        } = followed.unwrap_or_default();
        let found = recover::another::look(home, payload, &origin, &flags, io.out)?;
        let origin = match origin {
            request::Origin::Script { confirmation, .. } if compared => request::Origin::Script {
                expected: None,
                updating: false,
                confirmation,
            },
            request::Origin::Setup { .. } if compared => request::Origin::Setup { expected: None },
            told => told,
        };
        let moved = found.is == recover::another::Is::Moved;
        if moved && !found.whole(home) {
            return Err(defer(io.out, Recovery::Reconcile));
        }
        let prior = found.record;
        let saved = prior
            .as_ref()
            .filter(|c| !moved && c.progress.phase == Phase::Verified)
            .map(|c| &c.intent);
        let own = answers.sign_in_answered;
        if let Some(saved) = saved
            .or(before.as_ref())
            .filter(|saved| !own || saved.source.is_some())
        {
            answers.sign_in_answered |= flags.carry_startup(saved);
        }
        say(io.out, M::Target(target.edition));
        linked(home, io.out)?;
        let retry = match &origin {
            request::Origin::Script { expected, .. } | request::Origin::Setup { expected } => {
                expected.as_ref().is_some_and(|e| e.pending.is_some())
            }
        };
        let seen = Seen::of(home, retry)?;
        let (app, manifest) = (seen.app, seen.manifest.as_str());
        let now = seen.observed();
        let answered = answers.sign_in_answered;
        let bound = Request::gate(
            origin,
            flags,
            Archive {
                edition: target.edition,
                version: &target.version,
            },
            &now,
            answers,
        )
        .map_err(|e| end(io.out, Outcome::Refused(e)))?;
        if !bound.forward_only() {
            return Err(end(io.out, Outcome::Refused(Refusal::Usage)));
        }

        let consumed = reply
            .map(|line| self.answer(home, payload, line))
            .transpose()?
            .flatten();
        #[cfg(test)]
        crate::points::at("consumed", "claim")?;
        let check = if consumed.is_some() {
            Check::Claimed
        } else {
            Check::Now(Core::Archive)
        };
        let support = Discovery::find(io.environment, check).support(io.transport, io.out)?;
        if let Support::Refused(f) = support {
            return Err(failed(io.out, f));
        }
        let stage = if app { Stage::Existing } else { Stage::First };
        if !file(payload, CORE)? {
            return Err(failed(io.out, F::MissingCore(stage)));
        }
        if let Some(path) = home::missing_watcher(payload)? {
            return Err(failed(
                io.out,
                F::MissingWatcher(Location(path), leaf(path), stage),
            ));
        }
        let proof = if let Some(token) = consumed {
            self.verify(home, Authority::Answer(token))
        } else {
            match core
                .map(ClaimReply::Owned)
                .map_or_else(|| io.worker.claim(home), Ok)?
            {
                ClaimReply::Owned(path) => self.verify(home, Authority::Core(&path)),
                ClaimReply::Second(path) => return Err(failed(io.out, F::Second(Location(&path)))),
                ClaimReply::Foreign(names) => return Err(unclaimed(home, &names, io.out)),
                ClaimReply::Refused(code) => {
                    return Err(failed(
                        io.out,
                        F::EngineStart(crate::outcome::Start::Refused(leaf(CORE), code), stage),
                    ));
                }
                ClaimReply::NoAnswer(code) => {
                    return Err(failed(
                        io.out,
                        F::EngineStart(crate::outcome::Start::NoAnswer(leaf(CORE), code), stage),
                    ));
                }
            }
        }
        .map_err(|_| unclaimed(home, &home::not_ours(home).unwrap_or_default(), io.out))?;
        let first_here = !home::installed(home)?;
        match proof.protect_moved(home, profile) {
            Ok(true) => say(io.out, M::Private),
            Err(e) if moved => return Err(e.into()),
            Err(e) => lines(
                io.out,
                [
                    M::CannotProtect(Detail(&crate::entry::reason(Fault::Unreadable(e)))),
                    M::SharedFolder,
                    M::RestrictAccess,
                ]
                .map(M::line),
            ),
            _ => {}
        }
        if moved {
            recover::moved::detach(home, prior.as_ref().ok_or(Fault::Damaged)?, &proof)?;
        }
        reconcile(home, &Store::inspect_only(&proof, home)?, io.out)?;
        let store = Store::new(&proof, home)?;
        replace::due_accounts(home, io.out);
        retained(home, io.out);
        let state = records::pending(home, manifest).map_err(|_| {
            failed(
                io.out,
                F::InvalidRecord(crate::outcome::RecordFault::Pending),
            )
        })?;
        let sign_in = store.previous_sign_in();
        let now = ObservedHome {
            resume: previous(home, &state, manifest, sign_in)?,
            sign_in_left: sign_in,
            ..now
        };
        let explicit_skip = bound.explicit_skip();
        let asked = bound
            .verified(&now)
            .after_checks(|_| Ok(()))
            .map_err(|outcome| end(io.out, outcome))?;
        let Asked::Transaction(req) = asked else {
            return Err(Fault::Damaged.into());
        };
        io.worker.counted_steps(req.display().progress);
        let upgrade = !matches!(req.operation(), Operation::Install(_));
        let (old, running, saved) = match &state {
            State::Interrupted(p, c) => (p.version(), Some(p.running), *c),
            _ => (manifest, None, None),
        };
        let from = match now.resume {
            Some(Previous::Existing { edition, .. }) => edition,
            _ => now.edition.unwrap_or(Edition::Standard),
        };
        if !upgrade && !answered && running.is_none() && sign_in == Some(false) && !explicit_skip {
            say(io.out, M::SignInOff);
        }
        if upgrade && from != target.edition {
            lines(
                io.out,
                [
                    M::Blank,
                    target.edition.statement(),
                    M::Replacing(from, target.edition),
                ]
                .map(M::line),
            );
        }
        let site = Installation {
            proof: &proof,
            catalog: io.environment,
            search: io.search,
            clock: io.environment,
        };
        let watch = site.watch(
            upgrade,
            running,
            state == State::OwedStart,
            false,
            io.worker,
            io.out,
        )?;
        let inv = store.inventory()?;
        let stamp = store.unused_stamp(&inv, stamp)?;
        let returning = matches!(&state, State::Interrupted(p, _) if p.origin == Origin::Returning)
            || store.previous_edition() == Some(Edition::Advanced);
        let origin = if upgrade {
            Origin::Existing(from)
        } else if target.edition == Edition::Advanced && inv.settings && returning {
            Origin::Returning
        } else {
            Origin::First
        };
        let choice = if !upgrade && (saved == Some(Choice::New) || !file(home, STATE)?) {
            Choice::New
        } else if !upgrade
            && !answered
            && (saved == Some(Choice::Keep) || (saved.is_none() && sign_in.is_none()))
        {
            Choice::Keep
        } else {
            Choice::Set
        };
        let record = Coordinator::begin(Intent {
            transaction,
            home: home.identity()?,
            user: car_platform::kernel::user_sid().ok_or(Unreadable::Denied)?,
            created: home.directory_id()?.1,
            request,
            source: upgrade.then(|| Release {
                edition: from,
                version: old.into(),
            }),
            target: Some(target.clone()),
            operation: req.operation(),
            desktop: req.desktop(),
            skip_startup: req.skip_startup(),
            answered,
            running: watch.was_running(),
            stamp,
            inventory: inv,
        })?;
        let legacy = upgrade && legacy(home)?;
        let mut run = Run {
            originals: Default::default(),
            home,
            archive: payload,
            site: &site,
            store,
            record,
            request: req,
            target,
            choice,
            origin,
            legacy,
            first_here,
            written,
            uninstaller,
            reopen,
            goes_on: false,
            unstarted: None,
            said: false,
            other_startup: None,
            other: false,
        };
        let committed =
            matches!(&state, State::Interrupted(p, _) if p.choice(None) == Some(Choice::New));
        run.install(watch, committed, support, io)
            .map_err(|mut stop| {
                stop.recovery.get_or_insert_with(|| run.recovery());
                if let Some(fault) = stop.fault {
                    run.report_fault(fault, io.out);
                }
                stop
            })
    }
}

// Only an untouched verified root and an already settled transaction need
// no rollback decision. A missing private record never supersedes v1.
fn reconcile(home: &Folder, store: &Store, out: &mut dyn Output) -> Result<()> {
    use Phase::*;
    let prior = store.coordinator()?;
    if let Some(record) = prior {
        let p = &record.progress;
        let complete = p.checkpoint == Checkpoint::Completed;
        match p.phase {
            Verified if store.journal()?.is_none() && !p.pending && p.child.is_none() => {
                // The next verified intent replaces this one atomically.
                // It must remain the owner of the sign-in answer until then.
            }
            Complete if complete && !p.tagged && store.journal()?.is_none() => {
                let target = record.intent.target.as_ref().ok_or(Fault::Damaged)?;
                if version(home).as_ref() != Some(&target.version)
                    || edition(home)? != target.edition
                    || !home::payload(home)?
                    || file(home, records::TAG)?
                {
                    return Err(defer(out, Recovery::FinishCommit));
                }
                store.finish()?;
            }
            _ => return Err(defer(out, recovery(p))),
        }
    }
    if store.journal()?.is_none() && home::payload(home)? {
        replace::leftovers(home);
    }
    if store.journal()?.is_some() || store.migration()? != Default::default() {
        return Err(defer(out, Recovery::Reconcile));
    }
    if store.pick()?.is_some() {
        return Err(defer(out, Recovery::RestorePick));
    }
    Ok(())
}
