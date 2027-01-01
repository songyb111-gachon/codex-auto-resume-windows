use super::*;
fn engine_line(out: &mut dyn Output, text: &str) -> Answer<()> {
    out.emit(Event::Line(M::Engine(Detail(text)).line()))
}
impl Engine for Case {
    fn run(&mut self, source: EngineSource<'_>, role: Role, out: &mut dyn Output) -> Answer<i32> {
        self.calls.push(role);
        if role == Role::PrepareChange {
            let itself = self.itself();
            match source {
                EngineSource::Aside(_, at) => {
                    assert!(itself, "{:?}", self.problem);
                    let aside = format!(r"home\app.old-{}\bin", at.digits());
                    assert!(self.root.join(aside).is_dir());
                }
                EngineSource::Archive => assert!(!itself, "{:?}", self.problem),
                _ => panic!("{:?}", self.problem),
            }
            crate::points::at("settle", "waiting")?;
        }
        match role {
            Role::Doctor if self.problem == "program gone" => Err(Unreadable::System(2)),
            Role::Doctor => {
                if self.doctor != 0 {
                    engine_line(out, "health check     : problem - before")?;
                    engine_line(out, "health check     : problem - final")?;
                } else {
                    engine_line(out, "health check     : ok")?;
                }
                crate::points::at("doctor", "")?;
                Ok(self.doctor)
            }
            Role::WatcherRunning if self.root.join(WATCHING).exists() => Ok(0),
            // An older core says the same of one that is off and of one it cannot tell of.
            Role::WatcherRunning
                if self.problem == "older core"
                    && self.running == 1
                    && matches!(source, EngineSource::Installed(_)) =>
            {
                Ok(2)
            }
            Role::WatcherRunning => Ok(self.running),
            Role::Convert { schema } => {
                crate::points::at("convert", &schema.to_string())?;
                if self.problem == "database" {
                    let config = self.root.join(r"home\config");
                    car_store::downgrade::downgrade_after(
                        &config,
                        i64::from(schema),
                        10.0,
                        &Plain,
                        true,
                        || true,
                    )
                    .unwrap();
                }
                engine_line(out, "downgrade: converted 1 2 3 4 0")?;
                if self.problem == "duplicate" {
                    engine_line(out, "downgrade: nothing")?;
                }
                Ok(0)
            }
            Role::Setup {
                skip_startup,
                stopped,
                ..
            } if self.recover => {
                self.register(skip_startup, stopped);
                Ok(self.setup)
            }
            Role::PrepareChange => {
                if matches!(self.problem, "unprepared" | "refuses itself") {
                    return Ok(1);
                }
                if self.itself() {
                    // The real one takes back what waits, and its words are gone.
                    let _ = fs::remove_file(self.root.join(WAITING));
                    crate::points::at("taken back", "waiting")?;
                }
                Ok(0)
            }
            Role::Stop if self.recover || self.interactive => {
                let _ = fs::remove_file(self.root.join(WATCHING));
                if self.problem != "held" {
                    self.running = 1;
                }
                Ok(0)
            }
            Role::Setup { .. } | Role::Stop | Role::Enter(_) | Role::Shortcut { .. } => Ok(0),
            _ => panic!("{role:?}"),
        }
    }
}
impl Worker for Case {
    fn readable(&self, path: &Path, form: u8) -> bool {
        // Independently exercise the ordinary opener and the actual migrations
        // on a disposable copy. Never open the pinned candidate for writing.
        let scratch = Scratch::new();
        let copy = scratch.path("state.sqlite");
        if fs::copy(path, &copy).is_err() {
            return false;
        }
        let Ok(db) = car_store::session::connect(&copy) else {
            return false;
        };
        if db.pragma_query_value(None, "user_version", |row| row.get::<_, u8>(0)) != Ok(form) {
            return false;
        }
        drop(db);
        let mut options = car_store::session::Options::new(std::sync::Arc::new(Plain));
        options.migrate = true;
        car_store::Store::open_with(&scratch.0, options).is_ok()
    }
    fn counted_steps(&mut self, enabled: bool) {
        self.counted = enabled;
    }
    fn first_start(&mut self, home: &Folder) -> Answer<Option<Unstarted>> {
        // Its place, with the version it replaces still beside it.
        assert!(home.path().join(REQUIRED[0]).is_file());
        crate::points::at("first start", "core")?;
        if self.problem == "never answers" {
            return Err(Unreadable::TimedOut);
        }
        Ok(self.unstarted)
    }
    fn claim(&mut self, home: &Folder) -> Answer<ClaimReply> {
        if let Some(claim) = self.claim.take() {
            return Ok(claim);
        }
        if !home.path().join(OWNER).exists() {
            // This fake core alone owns the marker in the disposable home.
            // A killed child may have left its first publication unfinished.
            home.discard(OWNER).unwrap();
            home.write(OWNER, records::owner::MARK, false).unwrap();
        }
        Ok(ClaimReply::Owned(home.path().display().to_string()))
    }
    fn start_setup(&mut self, _: &VerifiedHome, role: Role) -> Answer<Launch> {
        if let Some(code) = self.refused {
            return Ok(Launch::Refused(code));
        }
        // The new version's setup never runs over what the edition before it has not taken back.
        assert!(!self.itself() || !self.root.join(WAITING).exists());
        self.calls.push(role);
        crate::points::at("launch", "setup")?;
        Ok(Launch::Started(Identity {
            pid: 17,
            created: 123,
        }))
    }
    fn forget_entry(&mut self, proof: &VerifiedHome, out: &mut dyn Output) {
        // Told for ours by the script it names, so that one has to be there still.
        assert!(self.root.join("home").join(records::KEPT).is_file());
        crate::removal::unregister(proof, &self.registry, out).unwrap();
        crate::points::at("forgotten", "entry").unwrap();
    }
    fn wait_setup(&mut self, child: Identity, out: &mut dyn Output) -> Answer<i32> {
        assert_eq!(
            child,
            Identity {
                pid: 17,
                created: 123
            }
        );
        if let Some(Role::Setup {
            skip_startup,
            stopped,
            ..
        }) = self.calls.last().copied()
        {
            self.register(skip_startup, stopped);
            if self.problem == "icon" {
                // The real one copies the icon of its own program folder, with whatever times that file has.
                let bytes =
                    fs::read(self.root.join(r"home\app\assets\codex-auto-resume.ico")).unwrap();
                fs::write(self.root.join(r"home\codex-auto-resume.ico"), bytes).unwrap();
            }
        }
        for action in ["state", "registration", "watcher"] {
            crate::points::at(action, "setup")?;
        }
        engine_line(out, "watcher: running")?;
        engine_line(out, "state: <home>")?;
        crate::points::at("setup", "")?;
        Ok(self.setup)
    }
}

/// What the advanced edition still has to send.
pub(super) const WAITING: &str = r"home\config\waiting";

pub(super) struct Plain;
impl car_store::session::Links for Plain {
    fn is_symlink(&self, path: &Path) -> bool {
        path.is_symlink()
    }
}
impl Case {
    fn itself(&self) -> bool {
        matches!(self.problem, "asks itself" | "refuses itself")
    }
    fn register(&mut self, skip: bool, stopped: bool) {
        if matches!(self.setup, 0 | 2 | 4 | 5) {
            let dir = self.root.join("home");
            let manifest = fs::read(dir.join(MANIFEST)).unwrap_or_default();
            fs::write(self.root.join("registration"), manifest).unwrap();
            fs::write(self.root.join("disabled"), [u8::from(skip)]).unwrap();
            if self.recover && self.setup == 0 && !stopped {
                self.running = 0;
            }
        }
    }
}

/// What the way in had read of the home before this run: that version of the standard edition.
pub(super) fn told(version: &str) -> crate::request::ExpectedHome<'_> {
    crate::request::ExpectedHome {
        edition: Some(crate::request::Edition::Standard),
        version,
        manifest: Some(version),
        pending: None,
    }
}
