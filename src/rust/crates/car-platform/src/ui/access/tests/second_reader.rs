use super::*;

#[test]
fn a_short_first_read_is_checked_by_an_independent_client() {
    let _alone = alone();
    let mut reader = Reader::start(CLIENT);
    let stage = Stage::new(Kind::Plain);
    let window = &stage.window;
    stage.change(|p| p.nodes.truncate(1));
    let kept = reader.ask(window, json!({"keep": window.handle()}));
    assert_eq!(kept, 1);
    stage.change(|p| *p = page());
    check(&stage, &mut reader, kept, 0);
    assert_eq!(stage.access.living().count(), 16);
    stage.access.close();
    let after = reader.ask(window, json!({"gone": "drop"}));
    assert_eq!(after["all"], 16);
    assert_eq!(after["gone"], 16);
}

// Each Reader starts a separate process with its own MTA thread and CUIAutomation.
// Keep that client (and everything it found) through the disconnect checks.
pub(super) fn check(stage: &Stage, reader: &mut Reader, kept: serde_json::Value, round: usize) {
    if kept == 16 {
        return;
    }
    assert_eq!(kept, 1, "round {round}: unexpected partial tree");
    let window = &stage.window;
    let before = snapshot(stage);
    let mut fresh = Reader::start(CLIENT);
    let found = fresh.ask(window, json!({"keep": window.handle()}));
    let after = snapshot(stage);
    // Inspect the held elements only after both walks. Asking for properties
    // sooner could itself reach the root and change the next walk.
    let first_id = reader.ask(window, json!({"identity":true}));
    let second_id = fresh.ask(window, json!({"identity":true}));
    eprintln!(
        "round {round}: original kept {kept} {first_id} ({before}), independent client kept {found} {second_id} ({after})"
    );
    if found != 16 {
        let host = provider::host(HWND(window.handle() as *mut _));
        eprintln!(
            "host probe HRESULT={:#010x}, after identification: {}",
            host.err().map_or(0, |e| e.code().0),
            snapshot(stage)
        );
    }
    assert_eq!(
        found, 16,
        "round {round}: independent client also failed after original kept {kept}"
    );
    *reader = fresh;
}

fn snapshot(stage: &Stage) -> String {
    let model = stage.access.shared.model.borrow();
    format!(
        "{} root requests and nonzero replies {:?}, nodes {}, root children {}, living {}",
        stage.access.shared.trace.describe(),
        stage.replies.get(),
        model.kept.len(),
        model.kept.first().map_or(0, |root| root.children.len()),
        stage.access.living().count()
    )
}

pub(super) fn act(
    stage: &Stage,
    reader: &mut Reader,
    name: &str,
    verb: &str,
    with: serde_json::Value,
) -> String {
    let window = &stage.window;
    let said = reader.act(window, name, verb, with.clone());
    // Only a lookup miss proves the first client never tried the action.
    if said != "not found" {
        return said;
    }
    let before = snapshot(stage);
    let mut fresh = Reader::start(CLIENT);
    let kept = fresh.ask(window, json!({"keep": window.handle()}));
    eprintln!(
        "original could not find {name} ({before}), independent client kept {kept} ({})",
        snapshot(stage)
    );
    assert_eq!(
        kept,
        16,
        "original could not find {name}, independent client: {}",
        snapshot(stage)
    );
    *reader = fresh;
    let said = reader.act(window, name, verb, with);
    assert_ne!(
        said,
        "not found",
        "neither client found {name}: {}",
        snapshot(stage)
    );
    said
}

#[test]
fn an_empty_first_request_does_not_pin_an_empty_model() {
    let _alone = alone();
    let stage = Stage::new(Kind::Plain);
    let access = &stage.access;
    assert_eq!(
        access.get_object(0, UiaRootObjectId as isize, || ([], None)),
        None
    );
    assert!(access.is_asked());
    stage.change(|_| {});
    let mut reader = Reader::start(CLIENT);
    assert_eq!(reader.tree(&stage.window), TREE);
    access.close();
    assert_eq!(
        access.get_object(0, UiaRootObjectId as isize, || ([], None)),
        None
    );
    assert!(access.shared.model.borrow().kept.is_empty());
}
