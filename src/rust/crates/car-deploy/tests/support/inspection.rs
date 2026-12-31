//! Observe the difference between a metadata probe and opening a record for data.
use super::*;
use crate::records::*;
use std::cell::RefCell;

struct Trace {
    folder: Folder,
    calls: RefCell<Vec<String>>,
}
type Check<T> = std::result::Result<T, Fault>;
impl Trace {
    fn trace(&self, name: &str) {
        let mut calls = self.calls.borrow_mut();
        assert!(calls.len() < 64);
        calls.push(name.into());
    }
}
impl Home for Trace {
    fn root(&self) -> &Path {
        self.folder.path()
    }
    fn inspect(&self, path: &Path) -> Answer<Option<Kind>> {
        self.trace(path.to_str().unwrap());
        Home::inspect(&self.folder, path)
    }
    fn header(&self, _: &Path) -> Answer<Vec<u8>> {
        unreachable!()
    }
    fn visit(&self, path: Option<&Path>, each: &mut dyn FnMut(&str) -> bool) -> Answer<()> {
        Home::visit(&self.folder, path, each)
    }
    fn consume(&self) -> Answer<Option<[u8; 32]>> {
        unreachable!()
    }
    fn protect(&self) -> Answer<()> {
        unreachable!()
    }
}
impl Records for Trace {
    fn read(&self, name: &str, limit: u32) -> Check<Option<(Vec<u8>, u64)>> {
        self.trace(&format!("read {name}"));
        self.folder.read(name, limit)
    }
    fn prefix(&self, _: &Path) -> Check<(Vec<u8>, u64)> {
        unreachable!()
    }
    fn directory_id(&self, _: &Path) -> Check<(String, u64)> {
        unreachable!()
    }
    fn remark(&self, _: &Path, _: &(String, u64)) -> Check<()> {
        unreachable!()
    }
    fn listed(&self, _: &Path) -> Check<bool> {
        unreachable!()
    }
    fn stamp(&self, _: &Path) -> Check<(u64, u64)> {
        unreachable!()
    }
    fn ensure_uninstall(&self) -> Check<()> {
        unreachable!()
    }
    fn backup_settings(&self) -> Check<()> {
        unreachable!()
    }
    fn discard_settings(&self) -> Check<()> {
        self.folder.discard_settings()
    }
    fn identity(&self) -> Check<String> {
        unreachable!()
    }
    fn discard(&self, name: &str) -> Check<()> {
        self.folder.discard(name)
    }
    fn retire(&self, _: &str) -> Check<()> {
        unreachable!()
    }
    fn write(&self, name: &str, _: &[u8], _: bool) -> Check<u64> {
        assert_eq!(name, TAG, "a retry must never split the saved pair");
        Err(Fault::Unreadable(Unreadable::Denied))
    }
}

#[test]
fn inspection_short_circuits_in_script_order() {
    const MANIFEST: &str = r"app\.codex-plugin\plugin.json";
    let tmp = Scratch::new();
    let trace = Trace {
        folder: tmp.folder(),
        calls: RefCell::default(),
    };
    assert_eq!(pending(&trace, ""), Ok(State::Clear));
    assert_eq!(trace.calls.take(), [PENDING]);
    tmp.put(PENDING, "standard running on 1");
    tmp.put(MANIFEST, "{}");
    assert_eq!(pending(&trace, ""), Ok(State::Clear));
    assert_eq!(trace.calls.take(), [PENDING, MANIFEST, TAG]);
    tmp.put(TAG, "");
    let line = format!("read {PENDING}");
    let side = format!("read {CHOICE}");
    for text in [
        "standard running on 1",
        "first stopped-set on 1",
        "first-advanced running-new off 1",
    ] {
        tmp.put(PENDING, text);
        assert!(matches!(pending(&trace, "1"), Ok(State::Interrupted(_, _))));
        let calls = trace.calls.take();
        assert!(!calls.contains(&side), "{calls:?}");
        assert_eq!(calls, [PENDING, MANIFEST, TAG, &line]);
    }
    tmp.put(PENDING, "first stopped on 1");
    assert!(matches!(
        pending(&trace, ""),
        Ok(State::Interrupted(_, None))
    ));
    assert_eq!(trace.calls.take(), [PENDING, MANIFEST, TAG, &line, CHOICE]);
    tmp.put(CHOICE, "keep 1");
    assert!(matches!(
        pending(&trace, ""),
        Ok(State::Interrupted(_, None))
    ));
    assert_eq!(
        trace.calls.take(),
        [PENDING, MANIFEST, TAG, &line, CHOICE, &side]
    );
}

#[test]
fn only_a_missing_tag_can_be_written_on_retry_and_failure_keeps_the_choice() {
    for choice in [Choice::New, Choice::Keep] {
        let tmp = Scratch::new();
        tmp.put(OWNER, "");
        let first = Pending::new(Origin::First, false, false, "1.2", None);
        tmp.put(PENDING, first.bytes());
        let trace = Trace {
            folder: tmp.folder(),
            calls: RefCell::default(),
        };
        let stamp = trace.folder.file_stamp(Path::new(PENDING)).unwrap();
        tmp.put(CHOICE, choice.bytes(stamp.0));
        let lock = tmp.lock();
        let locked = lock.enter(|_| Ok(())).unwrap();
        let proof = locked
            .verify(&trace, Authority::Core(tmp.0.to_str().unwrap()))
            .unwrap();
        let store = Store::new(&proof, &trace).unwrap();
        store.save(&first, choice).unwrap();
        fs::create_dir(tmp.path("app")).unwrap();
        assert_eq!(
            store.save(&first, choice),
            Err(Fault::Unreadable(Unreadable::Denied))
        );
        tmp.put(TAG, "");
        store.save(&first, choice).unwrap();
        assert_eq!(trace.folder.file_stamp(Path::new(PENDING)).unwrap(), stamp);
        assert_eq!(
            pending(&trace, ""),
            Ok(State::Interrupted(first, Some(choice)))
        );
    }
}
