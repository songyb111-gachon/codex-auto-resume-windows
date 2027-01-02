use super::*;
use car_adv_codex::codex::inuse;

#[test]
fn the_answer_waits_for_its_home_and_its_turn() {
    let case = keep_case(Made::Narrowed, Table::new(), Some(plan(&["in_progress"])));
    let drive = |name: &str| {
        case.shared.enter(|runtime| {
            let root = std::path::PathBuf::from(&runtime.paths.home);
            let folder = root.join(name);
            std::fs::create_dir_all(&folder).unwrap();
            let os = car_config::Os::here(false, Arc::new(NoLinks));
            inuse::tell(
                &runtime.paths.home,
                &root.join("no-codex.exe").to_string_lossy(),
                &folder.to_string_lossy(),
                &os,
            )
            .unwrap();
        })
    };
    drive("First");
    assert!(case.look());
    let mut copy = turn("copy", 5, true);
    copy.status = "interrupted".into();
    lock(&case.home.0).turns.insert(THREAD.into(), copy);
    drive("Second");
    assert_eq!(sent(&case), 0, "different home");
    drive("First");
    lock(&case.home.0)
        .turns
        .insert(THREAD.into(), turn("t1", 5, true));
    assert_eq!(sent(&case), 1);
    lock(&case.home.0)
        .turns
        .insert(THREAD.into(), turn("copy", 5, true));
    assert_eq!(sent(&case), 0, "same ordinal, different turn");
    lock(&case.home.0)
        .turns
        .insert(THREAD.into(), turn("t2", 6, true));
    assert_eq!(sent(&case), 1, "core ends the one a newer turn overtook");
    case.shared
        .enter(|runtime| inuse::forget(&runtime.paths.home));
}
