//! Seat proxy4b3: a private helper of a reference module that a test replaced, asked of the test (as hooked.rs asks a
//! patched hook's raise). `patch.object(measure, "_lock_users", lambda ctx, thread: 1)` replaces what the reference's
//! probes call by name; the request names the helpers a test has replaced (advproxy `proxy4b3_helpers.replaced`), and
//! car-adv's `measure::World::patched` asks only those, with the reference's arguments (`ctx` as None) - every other
//! helper is car-adv's own, unchanged. The product's world answers None for every helper.

use car_adv::measure;
use car_machine::json::Value;

use crate::wire::{self, field, text};

/// The helpers a request names as replaced (`"replaced": [name, ...]`).
pub fn named(line: &Value) -> Vec<String> {
    match field(line, "replaced") {
        Value::Array(names) => names
            .iter()
            .filter_map(|name| wire::word(name).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// `helper(*arguments)` as the test's replacement answers it, None where the test replaced no such helper. A raise of
/// the replacement comes back as its class.
pub fn patched(
    asker: &Value,
    replaced: &[String],
    helper: &str,
    arguments: &[Value],
) -> Option<measure::Res<Value>> {
    if !replaced.iter().any(|name| name == helper) {
        return None;
    }
    let asked = wire::ask(
        "p4b2",
        vec![
            ("session", asker.clone()),
            ("name", text("helper")),
            ("helper", text(helper)),
            ("args", Value::Array(arguments.to_vec())),
        ],
    );
    Some(match asked {
        Err(raised) => Err(measure::Raised::Other(raised.class)),
        Ok(answer) => match field(&answer, "raised") {
            Value::Str(class) => Err(measure::Raised::Other(
                class.as_str().unwrap_or("Exception").to_owned(),
            )),
            _ => Ok(field(&answer, "value").clone()),
        },
    })
}

// ------------------------------------------------------------------ Runtime.run_measurement, car-adv's

use std::collections::BTreeMap;

use car_adv::runtime::measurement::{Live, Measuring, Stand};
use car_adv::vocabulary::Measurement;

use crate::ops_proxy4b2::{asked, fault_of, flag, seams, timing};

/// The live builders (`measure.live_*`) a runtime that was given none of a seam reaches: a test's replacement of one
/// is asked (`live_launcher`, `live_hands`); one the test did not replace is refused - the reference's own would open a
/// real session, start MW's WMI chain, or arm a real wake timer on this PC - and the probe meets no such seam.
struct AskedLive {
    asker: Value,
    replaced: Vec<String>,
    product: String,
    windows: Option<String>,
}

impl AskedLive {
    fn has(&self, name: &str) -> bool {
        self.replaced.iter().any(|each| each == name)
    }
}

/// A live session factory the advanced proxy never makes: every open is unavailable.
struct NoLiveSession;

impl measure::SessionFactory for NoLiveSession {
    fn open(
        &mut self,
        _measurement: Measurement,
        _home: Option<&std::path::Path>,
        _config: Option<Vec<(String, String)>>,
    ) -> measure::Res<Box<dyn measure::MeasureSession>> {
        Err(measure::Raised::Unavailable(
            "the advanced proxy opens no live session",
        ))
    }
    fn takes_home(&self) -> bool {
        false
    }
    fn takes_config(&self) -> bool {
        false
    }
}

fn refused_look() -> measure::Look {
    Box::new(|| Err(measure::Raised::Other("RuntimeError".into())))
}

impl Live for AskedLive {
    fn backend(&mut self, _paths: &car_config::Paths) -> Option<measure::BackendView> {
        None
    }
    fn session_factory(
        &mut self,
        _paths: &car_config::Paths,
        _backend: Option<&measure::BackendView>,
    ) -> Box<dyn measure::SessionFactory> {
        Box::new(NoLiveSession)
    }
    fn launcher(&mut self, _paths: &car_config::Paths) -> measure::Look {
        if !self.has("live_launcher")
            || asked(&self.asker, "live", vec![("kind", text("launcher"))]).is_err()
        {
            return refused_look();
        }
        let asker = self.asker.clone();
        Box::new(move || asked(&asker, "launcher", vec![]))
    }
    fn cli(
        &mut self,
        _backend: Option<&measure::BackendView>,
        _paths: &car_config::Paths,
    ) -> measure::Cli {
        Box::new(|_arguments: &[String]| Err(measure::Raised::Other("RuntimeError".into())))
    }
    fn ipc(&mut self) -> measure::Look {
        refused_look()
    }
    fn hands(
        &mut self,
        _backend: Option<&measure::BackendView>,
        _paths: &car_config::Paths,
    ) -> BTreeMap<String, measure::Hand> {
        let mut hands = BTreeMap::new();
        if !self.has("live_hands") {
            return hands;
        }
        let Ok(Value::Array(names)) = asked(&self.asker, "live", vec![("kind", text("hands"))])
        else {
            return hands;
        };
        for name in names {
            let Some(name) = wire::word(&name).map(str::to_owned) else {
                continue;
            };
            let asker = self.asker.clone();
            let label = name.clone();
            let hand: measure::Hand = Box::new(move |arguments: &[Value]| {
                asked(
                    &asker,
                    "hand",
                    vec![
                        ("hand", text(&label)),
                        ("args", Value::Array(arguments.to_vec())),
                    ],
                )
            });
            hands.insert(name, hand);
        }
        hands
    }
    fn product_version(&self) -> String {
        self.product.clone()
    }
    fn windows_build(&self) -> Option<String> {
        self.windows.clone()
    }
}

/// The test's stand-ins around `measure.run`: the readers of this PC the run would reach (the test's, asked, on a
/// scratch path only - ops_proxy4b2's), and a replaced `measure.run`, called on the test's side with what the runtime
/// handed it.
struct AskedStand {
    asker: Value,
    run_replaced: bool,
    readers: Option<measure::Seams>,
}

impl Stand for AskedStand {
    fn seams(&mut self, seams: &mut measure::Seams) {
        if let Some(mut readers) = self.readers.take() {
            seams.resource_users = readers.resource_users.take();
            seams.holder_kind = readers.holder_kind.take();
        }
    }
    fn run(
        &mut self,
        measurement: Measurement,
        request: &measure::Request<'_>,
    ) -> Option<measure::Res<car_machine::json::Map>> {
        if !self.run_replaced {
            return None;
        }
        let thread = request.thread.cloned().unwrap_or(Value::Null);
        Some(
            asked(
                &self.asker,
                "replaced_run",
                vec![
                    ("measurement", text(measurement.as_str())),
                    ("thread", thread),
                    ("thread_given", Value::Bool(request.thread.is_some())),
                    ("may_spend", Value::Bool(request.may_spend)),
                ],
            )
            .and_then(|found| match found {
                Value::Object(found) => Ok(found),
                _ => Err(measure::Raised::Other("TypeError".into())),
            }),
        )
    }
}

fn named_list(line: &Value, name: &str) -> Vec<String> {
    match field(line, name) {
        Value::Array(names) => names
            .iter()
            .filter_map(|each| wire::word(each).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// `runtime.run_measurement(measurement, thread=None, may_spend=False)` (advproxy `proxy4b3_measure`): car-adv's, over
/// the seams the runtime was given (each asked of the test) and the asked live builders.
fn run_measurement(line: &Value) -> Result<Value, crate::Fault> {
    let shared = match &crate::session(line)?.kind {
        crate::Kind::Runtime(shared) => shared.clone(),
        crate::Kind::State(_) => return Err(crate::Fault::class("TypeError")),
    };
    let asker = field(line, "asker").clone();
    let measurement = wire::word(field(line, "measurement"))
        .and_then(car_adv::vocabulary::parse::<Measurement>)
        .ok_or_else(|| crate::Fault::class("ValueError"))?;
    let mut given = seams(line, &asker)?;
    let mut readers = measure::Seams {
        resource_users: given.resource_users.take(),
        holder_kind: given.holder_kind.take(),
        ..measure::Seams::default()
    };
    let mut measuring = Measuring {
        session_factory: given.session_factory.take(),
        backend: given.backend.take(),
        launcher: given.launcher.take(),
        cli: given.cli.take(),
        ipc: given.ipc.take(),
        hands: flag(line, "hands_given").then(|| std::mem::take(&mut given.hands)),
        restart: None,
        evidence_dir: wire::word(field(line, "evidence_dir")).map(std::path::PathBuf::from),
        live: Some(Box::new(AskedLive {
            asker: asker.clone(),
            replaced: named_list(line, "live"),
            product: wire::word(field(line, "product_version"))
                .unwrap_or("0.0.0")
                .to_owned(),
            windows: wire::word(field(line, "windows_build")).map(str::to_owned),
        })),
        timing: timing(line),
        stand: None,
    };
    measuring.stand = Some(Box::new(AskedStand {
        asker,
        run_replaced: flag(line, "run_replaced"),
        readers: Some(std::mem::take(&mut readers)),
    }));
    let thread = field(line, "thread").clone();
    let thread = flag(line, "thread_given").then_some(&thread);
    let may_spend = flag(line, "may_spend");
    shared
        .enter(|runtime| runtime.run_measurement(&mut measuring, measurement, thread, may_spend))
        .map(Value::Object)
        .map_err(|raised| fault_of(&raised))
}

/// advserve's call `p4b3`, `method` the function's dotted name.
pub fn call(line: &Value) -> Result<Value, crate::Fault> {
    match wire::word(field(line, "method")).unwrap_or_default() {
        "runtime.run_measurement" => run_measurement(line),
        other => Err(crate::Fault::new("AttributeError", other)),
    }
}

// ------------------------------------------------------------------ follow's readers, as the test replaced them

/// car-adv's `follow::Replaced` here: the request's runtime is asked (worlds seam `p4b3_follow`, advproxy
/// `proxy4b3_worlds.py`) whether the test replaced `follow._records` or `follow.read_turns`, and what the replacement
/// answers; unreplaced, outside a request, or where it cannot be asked, car-adv's own reader runs.
struct FollowReaders;

fn follow_asked(kind: &str, args: Vec<Value>) -> Option<Value> {
    let session = crate::ops_proxy4b::current()?;
    let mut all = vec![text(kind)];
    all.extend(args);
    let answer = wire::ask(
        "world",
        vec![
            ("session", session),
            ("capability", text("prompt_queue")),
            ("seam", text("p4b3_follow")),
            ("args", Value::Array(all)),
        ],
    )
    .ok()?;
    matches!(field(&answer, "patched"), Value::Bool(true)).then_some(answer)
}

impl car_adv::control::follow::Replaced for FollowReaders {
    fn records(&self, thread: &Value) -> Option<Result<Vec<car_machine::json::Map>, ()>> {
        let answer = follow_asked("records", vec![thread.clone()])?;
        if !matches!(field(&answer, "raised"), Value::Null) {
            return Some(Err(()));
        }
        Some(match field(&answer, "rows") {
            Value::Array(rows) => rows
                .iter()
                .map(|row| match row {
                    Value::Object(row) => Ok(row.clone()),
                    _ => Err(()),
                })
                .collect(),
            _ => Err(()),
        })
    }

    fn read_turns(&self, thread: &Value, record: &Value) -> Option<Option<Vec<Value>>> {
        let answer = follow_asked("read_turns", vec![thread.clone(), record.clone()])?;
        Some(match field(&answer, "found") {
            Value::Array(found) => Some(found.clone()),
            _ => None,
        })
    }
}

// ------------------------------------------------------------------ images.place, as the test replaced it

/// car-adv's `images::replaced_place` here: the request's runtime is asked (worlds seam `p4b3_place`) whether the test
/// replaced `images.place`; a replacement is called on the test's side with the runtime's paths (it may tick the
/// watcher, nested, before it places the pictures), and its raise is the place's failure. Unreplaced, outside a
/// request, or where it cannot be asked: car-adv's own place.
fn place(prompt: &Value, images: &[String]) -> Option<Result<(), car_adv::images::ImageError>> {
    let session = crate::ops_proxy4b::current()?;
    let answer = wire::ask(
        "world",
        vec![
            ("session", session),
            ("capability", text("prompt_queue")),
            ("seam", text("p4b3_place")),
            (
                "args",
                Value::Array(vec![
                    prompt.clone(),
                    Value::Array(images.iter().map(|image| text(image)).collect()),
                ]),
            ),
        ],
    )
    .ok()?;
    if !matches!(field(&answer, "patched"), Value::Bool(true)) {
        return None;
    }
    Some(match field(&answer, "raised") {
        Value::Null => Ok(()),
        class => Err(car_adv::images::ImageError::Os(
            wire::word(class).unwrap_or("Exception").to_owned(),
        )),
    })
}

/// What advserve installs at its start (main).
pub fn install() {
    car_adv::control::follow::install_replaced(Box::new(FollowReaders));
    car_adv::images::install_replaced_place(Box::new(place));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_the_test_did_not_replace_is_never_asked() {
        // no request is being answered here: an ask would fail, so None proves nothing was asked
        let replaced = vec!["_look".to_owned()];
        assert!(patched(&Value::Null, &replaced, "_lock_users", &[]).is_none());
        assert!(patched(&Value::Null, &[], "_look", &[]).is_none());
    }

    /// A session whose every call is the test's SessionRefused, as `said` reads the test's answer.
    struct Refusing;

    impl measure::MeasureSession for Refusing {
        fn enter(&mut self) -> measure::Res<()> {
            Ok(())
        }
        fn call(&mut self, _method: &str, _params: Option<Value>) -> measure::Res<Value> {
            let mut answer = car_machine::json::Map::new();
            answer.insert(
                car_machine::json::Str::new("raised"),
                text("SessionRefused"),
            );
            crate::ops_proxy4b2::said(&Value::Object(answer))
        }
        fn drain_events(&mut self) -> Vec<Value> {
            Vec::new()
        }
        fn declined_count(&mut self) -> Value {
            Value::Null
        }
        fn exit(&mut self) {}
    }

    struct Factory;

    impl measure::SessionFactory for Factory {
        fn open(
            &mut self,
            _measurement: car_adv::vocabulary::Measurement,
            _home: Option<&std::path::Path>,
            _config: Option<Vec<(String, String)>>,
        ) -> measure::Res<Box<dyn measure::MeasureSession>> {
            Ok(Box::new(Refusing))
        }
        fn takes_home(&self) -> bool {
            false
        }
        fn takes_config(&self) -> bool {
            false
        }
    }

    /// `time` and `clock` apart, as a test's patched `time` beside its own `clock=`.
    struct TwoClocks;

    impl measure::World for TwoClocks {
        fn time(&mut self) -> f64 {
            0.0
        }
        fn monotonic(&mut self) -> f64 {
            0.0
        }
        fn sleep(&mut self, _seconds: f64) {}
        fn uuid4(&mut self) -> String {
            "00000000-0000-4000-8000-000000000000".into()
        }
        fn clock(&mut self) -> f64 {
            1_800_000_000.0
        }
    }

    #[test]
    fn a_refused_session_is_not_reached_and_the_record_is_stamped_by_the_run_s_clock() {
        let directory =
            std::env::temp_dir().join(format!("car-advserve-p4b3-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("scratch");
        let mut seams = measure::Seams {
            session_factory: Some(Box::new(Factory)),
            ..measure::Seams::default()
        };
        let mut versions = car_machine::json::Map::new();
        versions.insert(
            car_machine::json::Str::new("codex_version"),
            text("0.170.0"),
        );
        let thread = text("00000000-0000-7000-8000-0000000000aa");
        let request = measure::Request {
            versions: Some(versions),
            product_version: "0.6.27",
            windows_build: Some("10.0.26200"),
            thread: Some(&thread),
            may_spend: false,
            directory: Some(&directory),
            timing: measure::Timing::default(),
        };
        let found = measure::run(
            car_adv::vocabulary::Measurement::M4b,
            &mut seams,
            request,
            &mut TwoClocks,
        );
        let found = found.expect("a refusal is a blocked record, not a raise");
        let recorded = match found.get(&car_machine::json::Str::new("recorded")) {
            Some(Value::Str(path)) => std::path::PathBuf::from(path.as_str().expect("path")),
            other => panic!("no record: {other:?}"),
        };
        let written = std::fs::read_to_string(&recorded).expect("record");
        let _ = std::fs::remove_dir_all(&directory);
        assert!(written.contains("\"verdict\": \"blocked\""), "{written}");
        assert!(written.contains("not reached: SessionRefused"), "{written}");
        assert!(written.contains("2027-01-15T08:00Z"), "{written}");
    }

    #[test]
    fn the_product_world_replaces_nothing() {
        let world = measure::SystemWorld;
        assert!(measure::World::patched(&world, "_look", &[Value::Null]).is_none());
    }
}
