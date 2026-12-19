//! The repeat check over the Rust engine, advanced edition (v0.6.28 stages 3 and 4): the same events as the standard
//! edition's (rust/crates/car-harness/tests/repeat/events.rs), asked of an engine whose plug is this edition's, with
//! the installation's own options on the world's clock.

mod armed;
#[path = "../../../../../rust/crates/car-harness/tests/repeat/events.rs"]
mod events;
#[path = "../../../../../rust/crates/car-harness/tests/repeat/meter.rs"]
mod meter;
#[path = "../../../../../rust/crates/car-harness/tests/repeat/world.rs"]
mod world;

use std::path::Path;
use std::sync::Arc;

use car_adv::surfaces;
use car_machine::json::{self, Value};
use car_policy::plug::{Edition, Guarded};

#[global_allocator]
static RECORDING: meter::Recording = meter::Recording;

/// The advanced plug over the world's own home, on the world's clock.
fn plug(base: &Path, _codex: &Path, clock: world::Clock) -> Arc<Guarded> {
    let root = car_adv::product::project_root();
    let home = base.join("home").to_string_lossy().into_owned();
    let paths = car_adv::product::hook::paths_of(&home, &root).expect("paths");
    let made_for = paths.clone();
    let made = car_adv::plug::AdvancedPlug::new(
        paths,
        Box::new(move || {
            let ticking = clock.clone();
            let mut options = car_adv::product::options(&made_for, &root);
            options.clock = Arc::new(move || ticking.now());
            options
        }),
        Box::new(|| car_config::Os::here(false, Arc::new(car_control::host::Probe))),
    );
    armed::arm(armed::LOOKING, &|command, argument| {
        let argument = json::from_str(&argument.to_string()).expect("json");
        let reply = made
            .runtime()
            .enter(|runtime| surfaces::bridge(runtime, &Value::from(command), &argument))
            .expect("an answer")
            .expect("a command of this edition");
        let reply = json::to_string(&reply, &json::Options::wire()).expect("json");
        let reply: serde_json::Value = serde_json::from_str(&reply).expect("json");
        serde_json::json!({ "result": reply })
    });
    let guarded = Guarded::new(Box::new(made));
    assert_eq!(guarded.edition(), Edition::Advanced);
    Arc::new(guarded)
}

#[test]
fn every_event_gives_back_what_it_takes() {
    // The edition's own worlds read the registry and the Credential Manager: private hives and no secret store here.
    let hives = std::env::temp_dir().join(format!("car-repeat-hives-{}", std::process::id()));
    // SAFETY: this program has this one test, and nothing else reads the environment yet.
    unsafe {
        for guard in [
            "CAR_NO_REAL_ENGINE",
            "CAR_NO_REAL_LAUNCH",
            "CAR_NO_REAL_POWER",
            "CAR_NO_REAL_SECRETS",
            "CAR_NO_REAL_NETWORK",
            "CAR_NO_REAL_PROCESSES",
            "CAR_NO_REAL_TOAST",
            "CAR_NO_REAL_IPC",
        ] {
            std::env::set_var(guard, "1");
        }
        std::env::set_var("CAR_NO_REAL_REGISTRY", &hives);
    }
    assert_eq!(
        car_platform::registry::private_for_this_process(),
        Ok(true),
        "no registry of this PC is read or written"
    );
    let noted =
        "4096 lines written once, then it starts again (car-adv runtime/mod.rs NOTED_LIMIT)";
    let bounded: Vec<(&str, &str)> = events::BOUNDED
        .into_iter()
        .chain(
            ["Runtime::once", "Runtime::paired", "Runtime::noted_once"].map(|each| (each, noted)),
        )
        .collect();
    // A tick with the plug's capabilities on takes ten times the standard one in a test build: half the rounds.
    events::all("advanced", &plug, &bounded, events::ROUNDS / 2);
}
