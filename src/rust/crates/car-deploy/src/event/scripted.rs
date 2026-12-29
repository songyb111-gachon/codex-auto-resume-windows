//! A finite script. Asking the wrong question, asking twice or skipping one fails the test.
use super::*;
use crate::output::{Message, Stream};
use std::cell::Cell;

#[derive(Debug)]
enum Reply {
    Home(Answer<bool>),
    Read(Record, Answer<Option<&'static [u8]>>),
    Payload(Answer<bool>),
    Publish(Record, &'static [u8], Answer<()>),
    Retire(Record, Answer<()>),
    Entry(Edition, Answer<bool>),
    SignIn(Answer<bool>),
    Forget(Edition, Answer<()>),
    List(Role, Answer<&'static [Identity]>),
    Running(Identity, Answer<bool>),
    Close(Identity, Answer<()>),
    Run(EngineRole, Answer<i32>),
    Trusted(Answer<bool>),
    Ask(PluginCommand, Answer<i32>),
    Elapsed(Answer<Duration>),
    Time(Answer<u64>),
    Output(Stream, &'static str, Answer<()>),
    Boundary(Phase, Checkpoint, Answer<()>),
}

struct Script<'a>(Cell<&'a [Reply]>);
impl Script<'_> {
    fn next(&self) -> &Reply {
        let (head, tail) = self.0.get().split_first().expect("script exhausted");
        self.0.set(tail);
        head
    }
}
macro_rules! expect {
    ($script:expr, $pattern:pat $(if $check:expr)? => $value:expr) => {
        match $script.next() {
            $pattern $(if $check)? => $value,
            other => panic!("expected {}, found {other:?}", stringify!($pattern)),
        }
    }
}
impl Files for Script<'_> {
    fn observed_home(&self) -> Answer<Option<ObservedHome<'_>>> {
        expect!(self, Reply::Home(r) => r.map(|yes|yes.then(ObservedHome::default)))
    }
    fn record(&self, record: Record) -> Answer<Option<&[u8]>> {
        expect!(self,Reply::Read(k,r) if *k==record => *r)
    }
    fn ordinary_payload(&self) -> Answer<bool> {
        expect!(self,Reply::Payload(r) => *r)
    }
    fn publish(&mut self, _: &VerifiedHome, record: Record, bytes: &[u8]) -> Answer<()> {
        expect!(self,Reply::Publish(k,b,r) if *k==record && *b==bytes => *r)
    }
    fn retire(&mut self, _: &VerifiedHome, record: Record) -> Answer<()> {
        expect!(self,Reply::Retire(k,r) if *k==record => *r)
    }
}
impl Registry for Script<'_> {
    fn owns_removal_entry(&self, _: &VerifiedHome, edition: Edition) -> Answer<bool> {
        expect!(self,Reply::Entry(e,r) if *e==edition => *r)
    }
    fn sign_in_enabled(&self, _: &VerifiedHome) -> Answer<bool> {
        expect!(self,Reply::SignIn(r) => *r)
    }
    fn forget_entry(&mut self, _: &VerifiedHome, edition: Edition) -> Answer<()> {
        expect!(self,Reply::Forget(e,r) if *e==edition => *r)
    }
}
impl Processes for Script<'_> {
    fn occupants(
        &self,
        _: &VerifiedHome,
        role: Role,
        visit: &mut dyn FnMut(Identity),
    ) -> Answer<()> {
        let list = expect!(self,Reply::List(k,r) if *k==role => *r)?;
        for &who in list {
            visit(who);
        }
        Ok(())
    }
    fn still_running(&self, who: Identity) -> Answer<bool> {
        expect!(self,Reply::Running(w,r) if *w==who => *r)
    }
    fn request_close(&mut self, _: &VerifiedHome, who: Identity) -> Answer<()> {
        expect!(self,Reply::Close(w,r) if *w==who => *r)
    }
}
impl Engine for Script<'_> {
    fn run(&mut self, _: EngineSource<'_>, role: EngineRole, _: &mut dyn Output) -> Answer<i32> {
        expect!(self,Reply::Run(k,r) if *k==role => *r)
    }
}
impl Codex for Script<'_> {
    fn trusted(&self) -> Answer<bool> {
        expect!(self,Reply::Trusted(r) => *r)
    }
    fn ask(&mut self, _: &VerifiedHome, command: PluginCommand, _: &mut dyn Output) -> Answer<i32> {
        expect!(self,Reply::Ask(k,r) if *k==command => *r)
    }
}
impl Clock for Script<'_> {
    fn elapsed(&self) -> Answer<Duration> {
        expect!(self,Reply::Elapsed(r) => *r)
    }
    fn timestamp(&self) -> Answer<u64> {
        expect!(self,Reply::Time(r) => *r)
    }
}
impl Output for Script<'_> {
    fn emit(&mut self, event: Event) -> Answer<()> {
        match event {
            Event::Line(l) => {
                expect!(self,Reply::Output(s,t,r) if *s==l.stream && *t==l.text => *r)
            }
            Event::Boundary(p, c) => expect!(self,Reply::Boundary(a,b,r) if *a==p && *b==c => *r),
        }
    }
}

#[test]
fn absent_unreadable_and_present_are_distinct() {
    use Reply::*;
    use Unreadable::*;
    let home = VerifiedHome {
        root: String::new(),
        home: None,
    };
    const WHO: Identity = Identity { pid: 7, created: 9 };
    let edition = Edition::Standard;
    let replies = [
        Home(Ok(false)),
        Home(Err(Denied)),
        Home(Ok(true)),
        Payload(Ok(true)),
        Read(Record::Claim, Ok(None)),
        Read(Record::Claim, Err(Invalid)),
        Read(Record::Claim, Ok(Some(b"token"))),
        Retire(Record::Claim, Ok(())),
        Entry(edition, Ok(false)),
        SignIn(Err(Denied)),
        List(Role::Dashboard, Ok(&[WHO])),
        Running(WHO, Ok(true)),
        Close(WHO, Err(Changed)),
        Time(Ok(42)),
        Elapsed(Ok(Duration::ZERO)),
        Trusted(Ok(true)),
        Ask(PluginCommand::Support, Err(TimedOut)),
        Run(EngineRole::Verify, Ok(1)),
        Publish(Record::Phase, b"intent", Err(Denied)),
        Forget(edition, Err(Denied)),
    ];
    let mut s = Script(Cell::new(&replies));
    let output = [
        Boundary(Phase::Verified, Checkpoint::Intent, Ok(())),
        Output(Stream::Out, "Codex Auto Resume", Err(Denied)),
    ];
    let mut out = Script(Cell::new(&output));
    assert_eq!(s.observed_home(), Ok(None));
    assert_eq!(s.observed_home(), Err(Denied));
    assert!(s.observed_home().unwrap().is_some());
    assert_eq!(s.ordinary_payload(), Ok(true));
    assert_eq!(s.record(Record::Claim), Ok(None));
    assert_eq!(s.record(Record::Claim), Err(Invalid));
    assert_eq!(s.record(Record::Claim), Ok(Some(b"token".as_slice())));
    s.retire(&home, Record::Claim).unwrap();
    assert_eq!(s.owns_removal_entry(&home, edition), Ok(false));
    assert_eq!(s.sign_in_enabled(&home), Err(Denied));
    let mut found = None;
    s.occupants(&home, Role::Dashboard, &mut |id| found = Some(id))
        .unwrap();
    assert_eq!(found, Some(WHO));
    assert_eq!(s.still_running(WHO), Ok(true));
    assert_eq!(s.request_close(&home, WHO), Err(Changed));
    assert_eq!(s.timestamp(), Ok(42));
    assert_eq!(s.elapsed(), Ok(Duration::ZERO));
    assert_eq!(s.trusted(), Ok(true));
    assert_eq!(
        s.ask(&home, PluginCommand::Support, &mut out),
        Err(TimedOut)
    );
    assert_eq!(
        s.run(EngineSource::Archive, EngineRole::Verify, &mut out),
        Ok(1)
    );
    out.emit(Event::Boundary(Phase::Verified, Checkpoint::Intent))
        .unwrap();
    assert_eq!(s.publish(&home, Record::Phase, b"intent"), Err(Denied));
    assert_eq!(s.forget_entry(&home, edition), Err(Denied));
    assert_eq!(out.emit(Event::Line(Message::Title.line())), Err(Denied));
    assert!(s.0.get().is_empty() && out.0.get().is_empty());
}
