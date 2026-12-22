use car_machine::compat::loads;
use car_machine::json::Value;
use car_policy::settings::{self, os::Os};
use std::path::Path;

struct Writer {
    interleave: bool,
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
            // The second save completes after the first has read and before its atomic replace.
            let changes = loads(r#"{"observe_only":true}"#).unwrap();
            settings::update(&Writer { interleave: false }, to, &changes).unwrap();
            let current = settings::read(self, to).unwrap();
            assert_eq!(current.get("observe_only"), Some(&Value::Bool(true)));
        }
        car_machine::pyfile::replace(from, to)
    }
}

#[test]
#[ignore = "bug hunt: PLAT-5"]
fn changing_notifications_preserves_a_concurrent_observe_only_save() {
    let dir = std::env::temp_dir().join(format!(
        "car-v0629-hunt-plat-settings-{}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}").unwrap();
    let writer = Writer { interleave: true };
    settings::update(
        &writer,
        &path,
        &loads(r#"{"notifications":false}"#).unwrap(),
    )
    .unwrap();
    let saved = settings::read(&writer, &path).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved.get("notifications"), Some(&Value::Bool(false)));
    assert_eq!(saved.get("observe_only"), Some(&Value::Bool(true)));
}
