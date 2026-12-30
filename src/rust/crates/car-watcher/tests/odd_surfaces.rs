//! What the watcher's surfaces and its notices read, over cells nobody writes: the edition's notices, the power file,
//! this PC's presence answers and the settings in force. Written down before the cells got types
//! (data/odd_surfaces.txt, data/odd_settings.txt).
//!
//! The presence probes and the toast are the test's: nothing is shown and nothing is started.
use car_machine::json::{self, Map, Value};
use car_policy::plug::{Answer, Guarded};
use car_watcher::app::{App, EngineMaker};
use car_watcher::fail::{Fault, Res};
use car_watcher::join::{Announce, Bound};
use car_watcher::notices::{Route, StandIn, stand_in};
use car_watcher::plugnotices::PlugNotices;
use car_watcher::watchloop::{TickEngine, World};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[path = "support/odd_cells.rs"]
mod cells;
#[path = "r7_tick/isolated.rs"]
mod isolated;
#[path = "support/written.rs"]
mod written;

fn compact(value: &Value) -> String {
    json::to_string(value, &json::Options::new().separators(",", ":")).unwrap()
}

fn object(value: &Value) -> Map {
    value.clone().into_object().unwrap_or_default()
}

const ADDED: &str = r#"{"notice":{"open_codex":true,"chat":true},
"meter":{"notices":[{"key":"m1","at":5.0,"window_minutes":300,"used_percent":95,"reset_at":9.0,"kind":"codex"}]},
"update":{"notices":[{"key":"u1","version":"9.9.9","prerelease":true}]},
"account":{"notices":[{"key":"a1","count":2}]},
"autoswitch":{"notices":[{"key":"s1","why":"used up"}]}}"#;

fn noticed(added: &Value) -> String {
    let mut notices = PlugNotices::new();
    let mut said = Vec::new();
    let answer = Answer::Is(added.clone());
    for _ in 0..2 {
        let ended = notices.edition_notices(&answer, &mut |event, detail| {
            said.push(format!("{event}{}", compact(&Value::Object(detail))));
            Ok(())
        });
        said.push(format!("{}", ended.is_ok()));
    }
    let keys: Vec<String> = [
        "_near_limit_shown",
        "_update_shown",
        "_account_shown",
        "_autoswitch_shown",
    ]
    .iter()
    .map(|name| notices.keys(name).len().to_string())
    .collect();
    format!(
        "{} {} {} | {}",
        notices.open_codex,
        notices.chat,
        said.join(" "),
        keys.join("")
    )
}

struct Toast(Mutex<usize>);
impl car_surface::seam::ToastSink for Toast {
    fn show(&self, _: &str, _: &str, _: bool, _: Duration) -> bool {
        *self.0.lock().unwrap() += 1;
        true
    }
}

fn standing(presence: Value) -> Arc<Toast> {
    let sink = Arc::new(Toast(Mutex::new(0)));
    stand_in(Some(StandIn {
        presence: Arc::new(move || match &presence {
            Value::Str(_) => Err(car_surface::seam::Raised::new("OSError")),
            found => Ok(found.clone()),
        }),
        sink: sink.clone(),
        clock: None,
    }));
    sink
}

const PRESENCE: &str = r#"{"whole":{"notification_state":5,"notification_mode":0,"app_notifications":0,"screen_reader":false,"remote_session":false,"session_locked":false}}"#;

struct Keeps(Rc<RefCell<Option<Announce>>>);
impl EngineMaker for Keeps {
    fn bind(&mut self, bound: Bound) {
        *self.0.borrow_mut() = Some(bound.announce);
    }
    fn refresh_codex_exe(&mut self, named: Option<String>) {
        println!("named {named:?}");
    }
    fn engine(
        &mut self,
        _: &Rc<car_store::Store>,
        _: &Map,
        _: &car_policy::settings::managed::Managed,
        _: Arc<Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        Err(Fault::named("EngineNotJoined", ""))
    }
}

#[test]
fn every_odd_cell_of_a_surface_is_read_as_it_was() {
    let kept = Rc::new(RefCell::new(None));
    let Some(start) = isolated::start(
        "every_odd_cell_of_a_surface_is_read_as_it_was",
        Box::new(Keeps(kept.clone())),
    ) else {
        return;
    };
    let mut said = vec![format!("added => {}", noticed(&cells::json(ADDED)))];
    for path in [
        "notice",
        "notice/open_codex",
        "notice/chat",
        "meter",
        "meter/notices",
        "meter/notices/0",
        "meter/notices/0/key",
        "meter/notices/0/at",
        "meter/notices/0/window_minutes",
        "meter/notices/0/used_percent",
        "update/notices/0/key",
        "update/notices/0/version",
        "update/notices/0/prerelease",
        "account/notices/0/count",
        "autoswitch/notices/0/why",
    ] {
        said.extend(cells::each(ADDED, path, noticed));
    }
    for other in ["null", "[]", "3", "\"text\""] {
        said.push(format!("added {other} => {}", noticed(&cells::json(other))));
    }

    let route = Route {
        settings: Arc::new(Mutex::new(Map::new())),
        plug: Arc::new(Guarded::null()),
        state_dir: String::new(),
        events: start.events.clone(),
    };
    let grace = object(&cells::json(
        r#"{"action":"sleep","until":1800000000.0,"nonce":"aaaaaaaaaaaaaaaa"}"#,
    ));
    let warned = |given: &Value| {
        let whole = object(given).get("whole").cloned();
        let sink = standing(whole.unwrap_or(Value::Null));
        let shown = route.watcher_notice("power_grace", &grace, false);
        format!("{shown:?} toasts {}", sink.0.lock().unwrap())
    };
    for path in [
        "whole",
        "whole/notification_state",
        "whole/notification_mode",
        "whole/app_notifications",
        "whole/session_locked",
        "whole/screen_reader",
    ] {
        said.extend(cells::each(PRESENCE, path, warned));
    }

    // The power file and the failures the icon asks its control layer about.
    let control = car_control::Control::new(
        start.paths.clone(),
        start.host.clone(),
        Arc::new(Guarded::null()),
    );
    let file = start
        .paths
        .path(car_config::Which::PowerActionFile)
        .to_owned();
    let icon = |snapshot: &str| {
        let mut snapshot = object(&cells::json(snapshot));
        car_watcher::surface::icon_answers(&control, &mut snapshot);
        compact(&Value::Object(snapshot))
    };
    let before = r#"{"power_countdown":true,"power_nonce":"kept","power_armed":"sleep"}"#;
    said.push(format!("power missing => {}", icon(before)));
    for text in ["", "{", "[]", "{}", "null", r#"{"format":1}"#, "\u{feff}{}"] {
        std::fs::write(&file, text).unwrap();
        said.push(format!("power {text:?} => {}", icon(before)));
    }
    let big = "x".repeat(2_000_000);
    std::fs::write(&file, big).unwrap();
    said.push(format!("power huge => {}", icon(before)));
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    said.push(format!("power refused => {}", icon(before)));
    std::fs::remove_dir(&file).unwrap();
    // One armed and counting, with each cell the icon shows or judges by made odd.
    const ARMED: &str = r#"{"format":"codex-auto-resume/power-action/1","armed":{"nonce":"aaaaaaaaaaaaaaaa","action":"sleep","after":"any_end","repeat":"once","grace_seconds":300,"armed_at":1798000000.0,"since":1798000000.0,"carried":[],"stop_at":null},"shown":{"nonce":"aaaaaaaaaaaaaaaa","phase":"grace","waiting_for":null,"grace_until":1798000300.0},"last":null}"#;
    let powered = |given: &Value| {
        std::fs::write(&file, compact(given)).unwrap();
        icon(before)
    };
    said.push(format!("armed => {}", powered(&cells::json(ARMED))));
    for path in [
        "armed",
        "armed/nonce",
        "armed/action",
        "armed/grace_seconds",
        "armed/armed_at",
        "shown",
        "shown/phase",
        "shown/grace_until",
    ] {
        said.extend(cells::each(ARMED, path, powered));
    }
    for (action, phase, until) in [
        ("shut_down", "grace", "1798000300.0"),
        ("hibernate", "waiting", "null"),
        ("lock", "waiting", "null"),
    ] {
        let text = ARMED
            .replace("\"sleep\"", &format!("\"{action}\""))
            .replace("\"grace\"", &format!("\"{phase}\""))
            .replace("1798000300.0", until);
        said.push(format!(
            "armed {action} {phase} => {}",
            powered(&cells::json(&text))
        ));
    }
    std::fs::remove_file(&file).unwrap();
    // A person looked at 5.5: what failed before that is seen, what failed after is not.
    std::fs::write(&start.paths.failure_seen_file, r#"{"seen_at":5.5}"#).unwrap();
    const FAILURES: &str = r#"{"failures":{"failed_at":7.0,"unconfirmed_at":6.0}}"#;
    for path in ["failures", "failures/failed_at", "failures/unconfirmed_at"] {
        said.extend(cells::each(FAILURES, path, |given| icon(&compact(given))));
    }
    stand_in(None);
    written::hold("odd-surfaces", &said, include_str!("data/odd_surfaces.txt"));
}

/// The settings in force with one cell of each kind, asked by everything of the App that reads them.
#[test]
fn every_odd_setting_is_read_as_it_was() {
    let kept = Rc::new(RefCell::new(None));
    let Some(start) = isolated::start(
        "every_odd_setting_is_read_as_it_was",
        Box::new(Keeps(kept.clone())),
    ) else {
        return;
    };
    let file = start.paths.settings_file.clone();
    let log = start.paths.log_file.clone();
    let mut app = App::new(start);
    let announce = kept.borrow_mut().take().unwrap();
    let mut said = Vec::new();
    let detail = object(&cells::json(
        r#"{"thread_id":"0a1b2c3d-0001-7000-8000-000000000001","state":"resumed","reason":"auth"}"#,
    ));
    let defaults = compact(&Value::Object(car_policy::settings::defaults()));
    let app = RefCell::new(&mut app);
    let asked = |given: &Value| {
        let sink = standing(object(&cells::json(PRESENCE)).get("whole").unwrap().clone());
        let mut app = app.borrow_mut();
        app.harness_assign_settings(Some(object(given)), Some(object(given)));
        let told: Vec<String> = ["result", "needs_you", "unheard_of"]
            .iter()
            .map(|event| match announce(event, &detail, &|| Value::Null) {
                Ok(shown) => format!("{shown}"),
                Err(failed) => failed.to_string(),
            })
            .collect();
        let toasts = *sink.0.lock().unwrap();
        format!("{} toasts {toasts}", told.join(" "))
    };
    for path in [
        "notifications",
        "notify_result",
        "notify_needs_you",
        "needs_you_sound",
        "notification_card",
        "notice_click",
        "notices_stay",
    ] {
        said.extend(cells::each(&defaults, path, asked));
    }
    said.push(format!("nothing => {}", asked(&Value::Object(Map::new()))));

    // With the icon off nothing starts; else the host is asked for the surfaces, in the language in force. An App
    // asks once, so each cell has its own.
    let fresh = || {
        isolated::start(
            "every_odd_setting_is_read_as_it_was",
            Box::new(Keeps(Rc::new(RefCell::new(None)))),
        )
        .unwrap()
    };
    let drawn = |given: &Value| {
        let start = fresh();
        let events = start.events.clone();
        let mut app = App::new(start);
        app.harness_assign_settings(Some(object(given)), Some(object(given)));
        app.start_tray();
        let mut locale = "-".to_owned();
        while let Some(event) = events.next(Duration::ZERO) {
            if let Some(found) = object(&event).get("locale") {
                locale = compact(found);
            }
        }
        // The host answers and its surfaces are gone: nothing waits for it.
        events.tray_started(true);
        events.closed();
        app.stop_tray();
        format!("locale {locale}")
    };
    for path in ["show_tray", "interface_language"] {
        said.extend(cells::each(&defaults, path, drawn));
    }
    for language in ["ko", "KO", "en", "xx", "system"] {
        let mut given = car_policy::settings::defaults();
        given.insert("interface_language".into(), language.into());
        let ended = drawn(&Value::Object(given));
        said.push(format!("interface_language {language} => {ended}"));
    }

    // A file that cannot be read when the watcher starts: no engine on the defaults.
    for text in ["", "{", "[]", r#"{"config_version":2}"#] {
        std::fs::write(&file, text).unwrap();
        let mut app = App::new(fresh());
        let (store, _) = app.open_store().unwrap();
        let unheld = app.engine(&store).err().map(|failed| failed.to_string());
        assert!(app.enter_home_lock().is_ok());
        let held = app.engine(&store).err().map(|failed| failed.to_string());
        app.exit_home_lock();
        said.push(format!("started on {text} => {unheld:?} then {held:?}"));
    }
    std::fs::remove_file(&file).unwrap();
    assert!(app.borrow_mut().enter_home_lock().is_ok());

    // The stored file as damaged as it comes: what is adopted, what is said, and whether an engine may be built.
    let (store, _) = app.borrow_mut().open_store().unwrap();
    let mut read = |name: &str, bytes: Option<&[u8]>| {
        let mut app = app.borrow_mut();
        let from = std::fs::metadata(&log).map_or(0, |found| found.len()) as usize;
        match bytes {
            Some(bytes) => std::fs::write(&file, bytes).unwrap(),
            None => {
                let _ = std::fs::remove_file(&file);
            }
        }
        app.refresh_settings(None);
        let built = app.engine(&store).err().map(|failed| failed.to_string());
        let (settings, stored) = app.harness_settings();
        let cell = |map: &Map, key: &str| map.get(key).map_or("missing".to_owned(), compact);
        let kept: Vec<String> = [
            "observe_only",
            "codex_exe",
            "show_tray",
            "interface_language",
        ]
        .iter()
        .map(|key| format!("{key}={}/{}", cell(settings, key), cell(stored, key)))
        .collect();
        let observing = store.settings_facts().unwrap().observe_only;
        let lines = std::fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = lines[from..]
            .lines()
            .map(|line| line.split_once("] ").map_or(line, |(_, said)| said))
            .map(|line| {
                line.get(20..)
                    .filter(|_| line.starts_with("20"))
                    .unwrap_or(line)
                    .trim()
            })
            .collect();
        said.push(format!(
            "file {name} => {built:?} observing {observing} {} said {}",
            kept.join(" "),
            lines.join(" ; ")
        ));
    };
    read("missing", None);
    for text in [
        "",
        "{",
        "[]",
        "null",
        "{}",
        r#"{"config_version":2,"observe_only":true}"#,
        r#"{"config_version":2,"observe_only":1}"#,
        r#"{"config_version":2,"observe_only":null,"codex_exe":""}"#,
        r#"{"config_version":2,"codex_exe":"D:\\nowhere\\codex.exe","show_tray":"no"}"#,
        r#"{"config_version":2,"codex_exe":7,"interface_language":"ko"}"#,
        r#"{"config_version":2,"interface_language":["ko"]}"#,
        r#"{"config_version":99999999999999999999}"#,
    ] {
        read(text, Some(text.as_bytes()));
    }
    read("not text", Some(b"\xff\xfe\x00"));
    let huge = format!(
        "{{\"config_version\":2,\"theme\":\"{}\"}}",
        "x".repeat(3_000_000)
    );
    read("huge", Some(huge.as_bytes()));
    read(
        "good again",
        Some(br#"{"config_version":2,"observe_only":true}"#),
    );
    read("missing again", None);
    stand_in(None);
    written::hold("odd-settings", &said, include_str!("data/odd_settings.txt"));
}
