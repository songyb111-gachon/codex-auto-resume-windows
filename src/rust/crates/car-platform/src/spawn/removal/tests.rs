use super::*;
use std::time::{Duration, Instant};

#[test]
fn interrupted_copy_is_removed_only_by_identity() {
    let temp = std::env::temp_dir();
    let notes = temp.join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&notes).unwrap();
    let roots = Roots::open(&temp, &notes).unwrap();
    let leaf = format!("{PREFIX}{}", crate::random::token_hex(16).unwrap());
    let path = temp.join(&leaf);
    let image = path.join(PROGRAM);
    fs::create_dir(&path).unwrap();
    fs::write(&image, b"old").unwrap();
    let pair = Pair {
        image: attributes(&image).unwrap(),
        folder: attributes(&path).unwrap(),
    };
    roots.save(&leaf, &pair).unwrap();
    drop(pair);
    let other = temp.join(crate::random::token_hex(16).unwrap());
    fs::rename(&image, &other).unwrap();
    fs::write(&image, b"other").unwrap();
    roots.recover();
    assert_eq!(fs::read(&image).unwrap(), b"other");
    fs::remove_file(&image).unwrap();
    fs::rename(&other, &image).unwrap();
    let moved = temp.join(crate::random::token_hex(16).unwrap());
    fs::rename(&path, &moved).unwrap();
    fs::create_dir(&path).unwrap();
    fs::rename(moved.join(PROGRAM), &image).unwrap();
    roots.recover();
    assert_eq!(fs::read(&image).unwrap(), b"old");
    fs::rename(&image, moved.join(PROGRAM)).unwrap();
    fs::remove_dir(&path).unwrap();
    fs::rename(moved, &path).unwrap();
    let sibling = path.join("other");
    fs::write(&sibling, b"other").unwrap();
    assert!(roots.retry(&leaf).is_err());
    assert_eq!(fs::read(&image).unwrap(), b"old");
    fs::remove_file(sibling).unwrap();
    roots.retry(&leaf).unwrap();
    assert!(!path.exists());
    drop(roots);
    fs::remove_dir(notes).unwrap();
}

#[test]
fn a_second_link_disqualifies_the_copy() {
    let path = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&path).unwrap();
    let image = path.join(PROGRAM);
    fs::write(&image, b"original").unwrap();
    let alias = path.join("alias");
    fs::hard_link(&image, &alias).unwrap();
    let read = attributes(&image).unwrap();
    assert!(stamp(&read, false).is_err());
    drop(read);
    fs::remove_file(alias).unwrap();
    fs::remove_file(image).unwrap();
    fs::remove_dir(path).unwrap();
}

#[test]
fn a_second_link_to_the_installed_program_is_no_refusal() {
    let temp = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&temp).unwrap();
    let installed = temp.join("installed.exe");
    fs::write(&installed, b"program").unwrap();
    fs::hard_link(&installed, temp.join("second.exe")).unwrap();
    let copy = Temporary::prepare(&installed, &temp, &temp).unwrap();
    let image = PathBuf::from(&copy.plan.argv()[0]);
    assert_eq!(fs::read(&image).unwrap(), b"program");
    let alias = temp.join("alias.exe");
    fs::hard_link(&image, &alias).unwrap();
    assert!(copy.pair.verify_transfer(&image, &copy.parent_id).is_err());
    fs::remove_file(alias).unwrap();
    copy.pair.verify_transfer(&image, &copy.parent_id).unwrap();
    drop(copy);
    assert!(!image.exists());
    assert_eq!(fs::read(&installed).unwrap(), b"program");
    fs::remove_dir_all(temp).unwrap();
}

#[test]
fn handoff() {
    if std::env::var_os(PAIR).is_some() {
        let cleanup = Cleanup::receive().unwrap();
        assert!(cleanup.recorded());
        cleanup.finish().unwrap();
        return;
    }
    let temp = std::env::temp_dir();
    let copy = Temporary::prepare(&std::env::current_exe().unwrap(), &temp, &temp).unwrap();
    let image = PathBuf::from(&copy.plan.argv()[0]);
    let path = image.parent().unwrap();
    let plan = Spawn::new([
        image.to_str().unwrap(),
        "--exact",
        "spawn::removal::tests::handoff",
    ])
    .with_cwd(path)
    .with_program_quoted();
    let roots = Roots::open(&temp, &temp).unwrap();
    let leaf = copy.leaf.clone();
    roots.save(&leaf, &copy.pair).unwrap();
    assert!(roots.retry(&leaf).is_err());
    if std::env::var_os(crate::realworld::NO_REAL_LAUNCH).is_some_and(|guard| !guard.is_empty()) {
        for mode in ["saved", "held"] {
            let transfer = format!(
                "{} {} {} {mode}",
                copy.pair.image.as_raw_handle() as usize,
                copy.pair.folder.as_raw_handle() as usize,
                copy.parent_id
            );
            let cleanup = Cleanup::checked(image.clone(), &transfer).unwrap();
            assert_eq!(cleanup.recorded(), mode == "saved");
            assert_eq!(cleanup.root(), temp);
            assert!(
                cleanup
                    .finish()
                    .unwrap_err()
                    .to_string()
                    .contains(crate::realworld::LAUNCH_REFUSED)
            );
        }
        drop(copy);
        roots.retry(&leaf).unwrap();
        assert!(!path.exists());
        return;
    }
    let mut child = copy
        .pair
        .start(plan, Some((&copy.parent_id, true)))
        .unwrap();
    drop(copy);
    assert!(
        child
            .wait_timeout(Duration::from_secs(60))
            .unwrap()
            .unwrap()
            .success()
    );
    let start = Instant::now();
    while path.exists() && start.elapsed() < Duration::from_secs(12) {
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!(
        "after exit {:?}, image remains {}, folder remains {}",
        start.elapsed(),
        image.exists(),
        path.exists()
    );
    assert!(!path.exists(), "{}", path.display());
    roots.retry(&leaf).unwrap();
}

#[test]
fn unavailable_records_do_not_block_the_copy() {
    let temp = std::env::temp_dir();
    let exe = std::env::current_exe().unwrap();
    let copy = Temporary::prepare(&exe, &temp, &temp).unwrap();
    let notes = temp.join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&notes).unwrap();
    let conflict = notes.join(format!("{}.pending", copy.leaf));
    fs::write(&conflict, b"other").unwrap();
    for notes in [
        Err(ErrorKind::NotFound.into()),
        Ok(exe.clone()),
        Ok(notes.clone()),
    ] {
        let started = copy.launch_with(notes, |saved| {
            assert!(!saved);
            Ok(42)
        });
        assert_eq!(started.unwrap(), 42);
    }
    assert_eq!(fs::read(&conflict).unwrap(), b"other");
    fs::remove_file(conflict).unwrap();
    fs::remove_dir(notes).unwrap();
    let image = Path::new(&copy.plan.argv()[0]);
    let swapped = format!(
        "{} {} {} held",
        copy.pair.folder.as_raw_handle() as usize,
        copy.pair.image.as_raw_handle() as usize,
        copy.parent_id
    );
    assert!(Cleanup::checked(image.to_owned(), &swapped).is_err());
    assert!(copy.pair.verify_transfer(image, "changed").is_err());
    copy.pair.verify_transfer(image, &copy.parent_id).unwrap();
}

#[test]
fn prefer_a_verified_local_root_to_a_share_or_redirection() {
    let local = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
    fs::create_dir(&local).unwrap();
    let network = Path::new(r"\\server\share\temporary");
    assert_eq!(choose_root(network, || Some(local.clone())), local);
    assert_eq!(choose_root(network, || None), network);
    let unknown = local.join(crate::random::token_hex(16).unwrap());
    assert_eq!(choose_root(&unknown, || Some(local.clone())), local);
    assert_eq!(choose_root(&local, || panic!()), local);
    fs::remove_dir(local).unwrap();
}

#[test]
fn the_last_resort_copy_keeps_both_identities_without_a_record() {
    let temp = std::env::temp_dir();
    let path = temp.join(format!("{PREFIX}{}", crate::random::token_hex(16).unwrap()));
    let source = temp.join(crate::random::token_hex(16).unwrap());
    fs::write(&source, b"test image").unwrap();
    let pair = location::compatible(&path, &mut File::open(&source).unwrap()).unwrap();
    let image = path.join(PROGRAM);
    pair.verify_transfer(&image, &parent_stamp(&temp).unwrap())
        .unwrap();
    assert_eq!(fs::read(&image).unwrap(), b"test image");
    drop(pair);
    fs::remove_file(source).unwrap();
    assert!(!image.exists());
    fs::remove_dir(path).unwrap();
}
