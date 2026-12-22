use car_machine::compat::loads;
use car_machine::json::Value;
use car_policy::settings::{self, os::Os};
use std::path::Path;

#[derive(Default)]
struct Writer {
    interleave: bool,
    second: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Os for Writer {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
    fn is_junction(&self, _: &Path) -> bool {
        false
    }
    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn abspath(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn resolve(&self, text: &[u16]) -> Result<Vec<u16>, &'static str> {
        Ok(text.to_vec())
    }

    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        if self.interleave {
            // The second save, another program's, comes after the first has read and before its atomic replace. It
            // completes there or, as the file is held, waits for this one: half a second is given to it here.
            let (to, (told, done)) = (to.to_path_buf(), std::sync::mpsc::channel());
            *self.second.lock().unwrap() = Some(std::thread::spawn(move || {
                let changes = loads(r#"{"observe_only":true}"#).unwrap();
                settings::update(&Writer::default(), &to, &changes).unwrap();
                let _ = told.send(());
            }));
            let _ = done.recv_timeout(std::time::Duration::from_millis(500));
        }
        car_machine::pyfile::replace(from, to)
    }
}

#[test]
fn changing_notifications_preserves_a_concurrent_observe_only_save() {
    let dir = std::env::temp_dir().join(format!(
        "car-v0629-hunt-plat-settings-{}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}").unwrap();
    let writer = Writer {
        interleave: true,
        ..Writer::default()
    };
    settings::update(
        &writer,
        &path,
        &loads(r#"{"notifications":false}"#).unwrap(),
    )
    .unwrap();
    let second = writer.second.lock().unwrap().take().unwrap();
    second.join().unwrap();
    let saved = settings::read(&writer, &path).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved.get("notifications"), Some(&Value::Bool(false)));
    assert_eq!(saved.get("observe_only"), Some(&Value::Bool(true)));
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("car-v0629-fixlim-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    dir
}

/// Eight programs' worth of saves at once, each of a setting of its own, the first of them making the folder: every one
/// is in the file, and nothing is left beside it.
#[test]
fn saves_at_once_all_stay() {
    let dir = folder("many");
    let path = dir.join("config").join("settings.json");
    let edits = [
        r#"{"notifications":false}"#,
        r#"{"observe_only":true}"#,
        r#"{"quiet_hours_start":"22:00"}"#,
        r#"{"quiet_hours_end":"07:00"}"#,
        r#"{"detection_lookback_hours":7}"#,
    ];
    let writers: Vec<_> = edits
        .into_iter()
        .map(|edit| {
            let path = path.clone();
            std::thread::spawn(move || {
                for _ in 0..10 {
                    settings::update(&Writer::default(), &path, &loads(edit).unwrap()).unwrap();
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }
    let saved = settings::read(&Writer::default(), &path).unwrap();
    let left: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|each| each.unwrap().file_name())
        .collect();
    std::fs::remove_dir_all(dir).unwrap();
    for edit in edits {
        let Value::Object(edit) = loads(edit).unwrap() else {
            unreachable!()
        };
        for (name, value) in edit {
            let kept = saved.get(&name).unwrap();
            assert!(car_machine::pyval::eq(kept, &value), "{name:?}");
        }
    }
    assert_eq!(left, ["settings.json"]);
}

/// A wait that ends is a refusal: the settings are as they were, in the words of a save that cannot be written, and the
/// same edit goes through once the file is let go. An edit inside a hold of its own thread never waits.
#[test]
fn a_save_that_waited_too_long_changes_nothing_and_says_so() {
    let dir = folder("wait");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}").unwrap();
    let edit = loads(r#"{"notifications":false}"#).unwrap();
    let (held, letting) = std::sync::mpsc::channel();
    let (done, over) = std::sync::mpsc::channel::<()>();
    let other = {
        let path = path.clone();
        std::thread::spawn(move || {
            let whole = settings::hold(&path).unwrap();
            let again = settings::hold(&path).unwrap();
            drop(again);
            held.send(()).unwrap();
            let _ = over.recv();
            drop(whole);
        })
    };
    letting.recv().unwrap();
    let since = std::time::Instant::now();
    let refused = settings::update(&Writer::default(), &path, &edit).unwrap_err();
    let waited = since.elapsed().as_secs();
    let kept = std::fs::read(&path).unwrap();
    done.send(()).unwrap();
    other.join().unwrap();
    settings::update(&Writer::default(), &path, &edit).unwrap();
    let saved = settings::read(&Writer::default(), &path).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(refused.is_settings_error());
    assert_eq!(refused.message().as_str(), Some("cannot save settings"));
    assert!((4..10).contains(&waited), "waited {waited} s");
    assert_eq!(kept, b"{}");
    assert_eq!(saved.get("notifications"), Some(&Value::Bool(false)));
}
