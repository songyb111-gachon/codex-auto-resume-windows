//! What a failure at each call of a push, a pairing and a feed read is outside: its class, its word, and whether the
//! row is dropped. No service, account or credential of this PC is asked.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use car_adv_courier::courier::channels::{self, Raised, Seams, Words, smtp};
use car_adv_courier::courier::http::{self, Answer, Cause, Failure, Fault, Opener, Request};
use car_adv_courier::courier::main::Runtime;
use car_adv_courier::courier::{address, feed, outbox};
use car_adv_machine::vocabulary::OffReason;
use car_adv_platform::credentials::Secrets;
use car_adv_policy::arming::States;
use car_adv_policy::registry::{self, Registry};
use car_adv_policy::statement::Catalogs;
use car_adv_store::state::AdvancedState;
use car_adv_store::state::sql::Row;
use car_machine::json::{Str, Value};
use car_machine::lax::{FaultContext, FaultKind};
use car_machine::localclock::{LocalClock, Tm};
use car_platform::credman::{Backend, CredError};

const NOW: f64 = 1_800_000_000.0;
const PLACE: &str = "https://first.example/planted-secret";

#[test]
fn every_cause_keeps_its_class_and_whether_the_value_was_at_fault() {
    for (failure, class, value) in [
        (FaultKind::InvalidValue.into(), "ValueError", true),
        (FaultKind::Decoding.into(), "UnicodeDecodeError", true),
        (FaultKind::Encoding.into(), "UnicodeEncodeError", true),
        (FaultKind::InvalidJson.into(), "JSONDecodeError", true),
        (FaultKind::NumberOverflow.into(), "OverflowError", false),
        (FaultKind::NestingLimit.into(), "RecursionError", false),
        (FaultKind::MissingField.into(), "KeyError", false),
        (FaultKind::WrongKind.into(), "TypeError", false),
        (Cause::Secret.into(), "SecretError", false),
        (Cause::Mail.into(), "Error", false),
        (Failure::raised("Odd"), "Odd", false),
        (Failure::raised("OSError"), "OSError", false),
    ] {
        let failure: Failure = failure;
        assert_eq!(failure.class(), class);
        assert_eq!(failure.to_string(), class);
        assert_eq!(failure.word(), None);
        assert_eq!(failure.is_value_error(), value, "{class}");
        assert_eq!(Failure::raised(class), failure, "{class}");
    }
    for (failure, said, value) in [
        (Failure::failed("4xx", Some(404)), "Failed: 4xx", false),
        (Failure::NotSaved, "NotSaved", false),
        (Failure::Refused("scheme"), "AddressRefused: scheme", true),
    ] {
        assert_eq!(failure.to_string(), said);
        assert_eq!(failure.is_value_error(), value, "{said}");
    }
}

/// A service that answers every request the same way.
struct Service(Result<Answer, Fault>);
impl Opener for Service {
    fn open(&self, _: &Request, _: usize) -> Result<Answer, Fault> {
        self.0.clone()
    }
}

fn answer(status: Option<i64>, body: Result<Vec<u8>, Fault>, expired: bool) -> Service {
    Service(Ok(Answer {
        status,
        body,
        expired,
    }))
}

fn said(body: &str) -> Service {
    answer(Some(200), Ok(body.as_bytes().to_vec()), false)
}

#[test]
fn every_failure_of_a_request_keeps_its_word_and_status() {
    let failed = |word, status| Some(Failure::failed(word, status));
    let odd = || Failure::raised("Odd");
    let read = || Some(odd());
    for (service, got, posted) in [
        (said("x"), None, None),
        (
            Service(Err(Fault::Status(Some(404)))),
            failed("4xx", Some(404)),
            failed("4xx", Some(404)),
        ),
        (
            Service(Err(Fault::Status(Some(503)))),
            failed("5xx", Some(503)),
            failed("5xx", Some(503)),
        ),
        (
            Service(Err(Fault::Status(None))),
            failed("4xx", Some(0)),
            failed("4xx", Some(0)),
        ),
        (
            Service(Err(Fault::Tls)),
            failed("tls", None),
            failed("tls", None),
        ),
        (
            Service(Err(Fault::Timeout)),
            failed("timeout", None),
            failed("timeout", None),
        ),
        (Service(Err(Fault::Raised("Odd".into()))), read(), read()),
        // a message a service took is taken, whatever became of the rest of its answer
        (
            answer(Some(200), Err(Fault::Raised("Odd".into())), false),
            read(),
            None,
        ),
        (
            answer(Some(200), Err(Fault::Tls), false),
            failed("timeout", None),
            None,
        ),
        (
            answer(Some(200), Ok(Vec::new()), true),
            failed("timeout", None),
            None,
        ),
        (
            answer(None, Ok(Vec::new()), false),
            failed("timeout", None),
            failed("timeout", None),
        ),
        (
            answer(Some(302), Ok(Vec::new()), false),
            failed("4xx", Some(302)),
            failed("4xx", Some(302)),
        ),
    ] {
        let case = format!("{:?}", service.0);
        assert_eq!(http::get(PLACE, 1.0, &service, 9).err(), got, "{case}");
        let post = http::post(PLACE, b"x", &[], 1.0, &service);
        assert_eq!(post.err(), posted, "{case}");
    }
    let long = vec![b'x'; http::MAX_BODY + 1];
    assert_eq!(
        http::post(PLACE, &long, &[], 1.0, &said("")),
        Err(FaultKind::InvalidValue.into())
    );
    // the address is looked at before the size of the body
    let refused = address::checked_url_text("http://first.example/").unwrap_err();
    assert_eq!(
        http::post("http://first.example/", &long, &[], 1.0, &said("")),
        Err(refused.into())
    );
}

/// Credential Manager's stand-in: every read answers from `kept`, or none does.
struct Vault {
    kept: Vec<(&'static str, &'static str)>,
    fails: bool,
}
impl Backend for Vault {
    fn read(&self, target: &str) -> Result<Option<String>, CredError> {
        if self.fails {
            return Err(CredError("planted-secret"));
        }
        Ok(self
            .kept
            .iter()
            .find(|(name, _)| target.ends_with(&format!("/{name}")))
            .map(|(_, kept)| (*kept).to_owned()))
    }
    fn write(&self, _: &str, _: &str) -> Result<(), CredError> {
        unreachable!()
    }
    fn delete(&self, _: &str) -> Result<bool, CredError> {
        unreachable!()
    }
}

struct Clock(Result<(), &'static str>);
impl LocalClock for Clock {
    fn localtime(&self, _: f64) -> Result<Tm, &'static str> {
        self.0?;
        car_platform::localclock::Crt.localtime(0.0)
    }
    fn mktime(&self, _: i64, _: i64, _: i64, _: i64, _: i64, _: i64) -> Result<f64, &'static str> {
        unreachable!()
    }
}

struct Push {
    registry: Registry,
    catalogs: Catalogs,
    clock: Clock,
}

impl Push {
    fn new(clock: Clock) -> Self {
        let home = std::env::temp_dir().join("car-no-such-courier-home");
        Self {
            registry: registry::shipped(false).unwrap(),
            catalogs: Catalogs::new(&home, Box::new(|| "en".into())),
            clock,
        }
    }

    fn seams<'a>(&'a self, opener: &'a dyn Opener) -> Seams<'a> {
        Seams {
            opener,
            smtp: &|| unreachable!("a mail server"),
            words: Words {
                catalogs: &self.catalogs,
                locale: Some("en"),
                local: &self.clock,
            },
        }
    }

    fn send(&self, channel: &str, row: &Row, vault: Vault) -> Result<&'static str, Failure> {
        let secrets = Secrets::new(&self.registry, Arc::new(vault));
        channels::send(channel, row, &secrets, &self.seams(&said("")))
    }
}

fn row(at: Value) -> Row {
    let mut row = Row::new();
    row.insert(Str::from("event"), "test".into());
    row.insert(Str::from("at"), at);
    row
}

fn kept(name: &'static str, value: &'static str) -> Vault {
    Vault {
        kept: vec![(name, value)],
        fails: false,
    }
}

#[test]
fn every_failure_of_a_push_keeps_its_class_and_says_no_secret() {
    let push = Push::new(Clock(Ok(())));
    let at = || row(Value::Float(NOW));
    let none = || kept("none", "");
    let deep: &'static str = Box::leak("[".repeat(200_000).into_boxed_str());
    for (channel, row, vault, expected) in [
        ("ntfy", Row::new(), none(), FaultKind::MissingField.into()),
        (
            "ntfy",
            row(Value::Float(f64::NAN)),
            none(),
            FaultKind::InvalidValue.into(),
        ),
        (
            "ntfy",
            row(Value::Float(f64::INFINITY)),
            none(),
            FaultKind::NumberOverflow.into(),
        ),
        ("other", at(), none(), FaultKind::InvalidValue.into()),
        ("ntfy", at(), none(), Failure::NotSaved),
        ("webhook", at(), none(), Failure::NotSaved),
        ("telegram", at(), none(), Failure::NotSaved),
        ("email", at(), none(), Failure::NotSaved),
        (
            "email",
            at(),
            kept("smtp", "planted-secret"),
            Failure::Refused("smtp"),
        ),
        ("email", at(), kept("smtp", "{}"), Failure::Refused("smtp")),
        (
            "email",
            at(),
            kept("smtp", deep),
            FaultKind::NestingLimit.into(),
        ),
    ] {
        assert_eq!(push.send(channel, &row, vault), Err(expected), "{channel}");
    }
    for channel in ["ntfy", "webhook", "telegram", "email"] {
        let vault = Vault {
            kept: Vec::new(),
            fails: true,
        };
        let failure = push.send(channel, &at(), vault).unwrap_err();
        assert_eq!(failure, Cause::Secret.into(), "{channel}");
        assert!(!format!("{failure:?} {failure}").contains("planted"));
    }
    let refused = push
        .send("ntfy", &at(), kept("ntfy_url", "http://planted-secret/"))
        .unwrap_err();
    assert_eq!(refused.class(), "AddressRefused");
    assert!(!format!("{refused:?} {refused}").contains("planted"));
    // the clock's own class goes out as it came
    for class in ["OSError", "OverflowError", "ValueError"] {
        let push = Push::new(Clock(Err(class)));
        let failure = push.send("ntfy", &at(), none()).unwrap_err();
        assert_eq!(failure.class(), class);
        assert_eq!(failure.is_value_error(), class == "ValueError");
    }
}

#[test]
fn a_time_no_whole_number_can_hold_keeps_its_class() {
    let body = |at| channels::webhook_body("test", &Value::Null, &Value::Null, &Value::Float(at));
    assert_eq!(body(f64::NAN), Err(FaultKind::InvalidValue.into()));
    assert_eq!(body(f64::INFINITY), Err(FaultKind::NumberOverflow.into()));
    assert!(body(1e300).is_ok());
}

/// A mail server that ends every session one way.
struct Ends(smtp::Error);
impl smtp::Factory for Ends {
    fn open<'a>(
        &'a self,
        _: &str,
        _: u16,
        _: i64,
        _: bool,
    ) -> Result<Box<dyn smtp::Client + 'a>, smtp::Error> {
        Err(self.0.clone())
    }
}
struct NoWire;
impl smtp::Wire for NoWire {
    fn connect(&self, _: &str, _: u16, _: i64) -> std::io::Result<Box<dyn smtp::Stream>> {
        unreachable!()
    }
    fn secure(
        &self,
        _: Box<dyn smtp::Stream>,
        _: &str,
    ) -> Result<Box<dyn smtp::Stream>, smtp::Handshake> {
        unreachable!()
    }
    fn local_hostname(&self) -> String {
        unreachable!()
    }
}

#[test]
fn every_end_of_a_mail_session_keeps_its_word_and_status() {
    use smtp::Error;
    for (end, expected) in [
        (Error::NotSupported, Failure::failed("tls", None)),
        (
            Error::Authentication(501),
            Failure::failed("4xx", Some(535)),
        ),
        (Error::Response(554), Failure::failed("4xx", Some(554))),
        (Error::Response(421), Failure::failed("5xx", Some(421))),
        (Error::Recipients, Failure::failed("4xx", None)),
        (Error::Tls, Failure::failed("tls", None)),
        (Error::Smtp, Failure::failed("timeout", None)),
        (Error::Os, Failure::failed("timeout", None)),
        (Error::Value, Cause::Mail.into()),
    ] {
        let case = format!("{end:?}");
        let answer = smtp::replaced(std::rc::Rc::new(Ends(end)), || {
            channels::mail(&Value::Null, "test", "words", &NoWire)
        });
        assert_eq!(answer, Err(expected), "{case}");
    }
}

#[derive(Debug)]
struct Links;
impl car_config::Links for Links {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}
impl car_adv_store::state::seam::Tokens for Links {
    fn hex(&self, count: usize) -> String {
        "ab".repeat(count)
    }
}

struct Home(AdvancedState, PathBuf);
impl Home {
    fn new(case: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("car-courier-fails-{case}-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let root = folder.to_str().unwrap();
        let system = car_config::Os::here(false, Arc::new(Links));
        let paths = car_config::Paths::new(Some(root), root, &|_| None, system).unwrap();
        let registry = Arc::new(registry::shipped(false).unwrap());
        let state = AdvancedState::new(paths, registry, Box::new(|| NOW), Arc::new(Links));
        Self(state, folder)
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        self.0.close();
        std::fs::remove_dir_all(&self.1).unwrap();
    }
}
impl Runtime for Home {
    fn state(&self) -> &AdvancedState {
        &self.0
    }
    fn registry(&self) -> &Registry {
        &self.0.registry
    }
    fn paths(&self) -> &car_config::Paths {
        &self.0.paths
    }
    fn clock(&self) -> f64 {
        NOW
    }
    fn states(&self) -> Result<States, ()> {
        let armed = car_adv_machine::vocabulary::ArmingState::Armed;
        Ok(States(vec![("push_notices".into(), armed)]))
    }
    fn unreadable(&self) -> bool {
        false
    }
    fn trip(&self, _: &str, _: OffReason) -> Result<bool, ()> {
        unreachable!()
    }
}

/// The one row's state and tries.
fn waiting(home: &Home) -> (String, i64) {
    home.0
        .read(|db| {
            Ok(db
                .unwrap()
                .query_row("SELECT state, tries FROM outbox", [], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .unwrap())
        })
        .unwrap()
}

#[test]
fn only_a_credential_store_that_did_not_answer_gives_the_try_back() {
    let vault = || kept("ntfy_url", PLACE);
    let shut = Vault {
        kept: Vec::new(),
        fails: true,
    };
    let odd = Service(Err(Fault::Raised("Odd".into())));
    let bad = Service(Err(Fault::Raised("ValueError".into())));
    for (case, vault, service, ends, left) in [
        (
            "secret",
            shut,
            said(""),
            Some("SecretError"),
            ("waiting", 0),
        ),
        ("odd", vault(), odd, Some("Odd"), ("waiting", 1)),
        ("value", vault(), bad, None, ("dropped", 0)),
        (
            "cut",
            vault(),
            Service(Err(Fault::Timeout)),
            None,
            ("waiting", 1),
        ),
        ("sent", vault(), said(""), None, ("sent", 1)),
    ] {
        let home = Home::new(case);
        let generation = home.0.meta().unwrap().get("generation").unwrap().clone();
        let option = home.0.set_option(
            &"push_notices".into(),
            &"ntfy".into(),
            &1_i64.into(),
            &generation,
            &"dashboard".into(),
            &Value::Null,
        );
        option.unwrap();
        let null = Value::Null;
        let put = outbox::enqueue(
            &home.0,
            &["ntfy".into()],
            &"recovered".into(),
            &null,
            &null,
            NOW,
        );
        assert_eq!(put.unwrap(), 1);
        let push = Push::new(Clock(Ok(())));
        let secrets = Secrets::new(&push.registry, Arc::new(vault));
        let done = channels::drain(&home, &secrets, &push.seams(&service), Some(NOW));
        let ended = match done {
            Ok(_) => None,
            Err(Raised::Send(failure)) => Some(failure.class()),
            Err(Raised::State(error)) => panic!("{case}: {error:?}"),
        };
        assert_eq!(ended.as_deref(), ends, "{case}");
        assert_eq!(waiting(&home), (left.0.to_owned(), left.1), "{case}");
    }
}

#[test]
fn a_feed_read_keeps_what_ended_it() {
    let home = Home::new("feed");
    let read = |service: Service| feed::refresh(&home, &service, Some(NOW));
    assert_eq!(read(Service(Err(Fault::Tls))).unwrap(), None);
    assert_eq!(read(said("{")).unwrap(), Some(feed::UNKNOWN));
    let deep = "[".repeat(60_000);
    assert!(matches!(read(said(&deep)), Err(feed::Raised::Recursion)));
    assert_eq!(feed::parse(deep.as_bytes()), Err(()));
    assert_eq!(
        feed::loads_bytes(deep.as_bytes()),
        Err(FaultKind::NestingLimit)
    );
    assert_eq!(channels::readable(deep.as_bytes()), Err(()));
    match read(Service(Err(Fault::Raised("Odd".into())))) {
        Err(feed::Raised::Http(failure)) => {
            let odd = Cause::Fault(FaultContext::from_external("Odd", ""));
            assert_eq!(failure, odd.into());
        }
        other => panic!("{other:?}"),
    }
}
