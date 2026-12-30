use super::*;
use std::time::{Duration, Instant};

/// A folder of the test's own, gone with it.
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(crate::random::token_hex(16).unwrap());
        fs::create_dir(&path).unwrap();
        Self(crate::setup::long_path(&path).unwrap())
    }
    fn left(&self) -> Vec<String> {
        fs::read_dir(&self.0)
            .unwrap()
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
    // The copy, as Windows starts it. A listed start is what the holder gets
    // past the launch guard, which keeps the product's own programs from tests.
    if std::env::var_os(PAIR).is_some() {
        let cleanup = Cleanup::receive().unwrap();
        assert!(cleanup.recorded());
        assert!(cleanup.finish().is_err() || !guarded());
        return cleanup
            .hand_over(|pair, plan| pair.hand(plan, None))
            .unwrap();
    }
    let scratch = Scratch::new();
    let temp = &scratch.0;
    let copy = Temporary::prepare(&std::env::current_exe().unwrap(), temp, temp).unwrap();
    let image = PathBuf::from(&copy.plan.argv()[0]);
    let path = image.parent().unwrap();
    let plan = Spawn::new([
        image.to_str().unwrap(),
        "--exact",
        "spawn::removal::tests::handoff",
    ])
    .with_cwd(path)
    .with_program_quoted();
    let roots = Roots::open(temp, temp).unwrap();
    let leaf = copy.leaf.clone();
    roots.save(&leaf, &copy.pair).unwrap();
    assert!(roots.retry(&leaf).is_err());
    let mut child = copy.pair.hand(plan, Some((&copy.parent_id, true))).unwrap();
    drop(copy);
    assert!(
        child
            .wait_timeout(Duration::from_secs(60))
            .unwrap()
            .unwrap()
            .success()
    );
    assert!(image.exists());
    let start = Instant::now();
    while path.exists() && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!path.exists(), "{}", path.display());
    roots.retry(&leaf).unwrap();
}

fn guarded() -> bool {
    std::env::var_os(crate::realworld::NO_REAL_LAUNCH).is_some_and(|guard| !guard.is_empty())
}

#[test]
fn copies_of_the_handles_rise_whatever_values_are_free() {
    let scratch = Scratch::new();
    let files: [File; 3] =
        std::array::from_fn(|n| File::create_new(scratch.0.join(n.to_string())).unwrap());
    let mut held: Vec<_> = (0..64)
        .map(|_| inheritable_copy(HANDLE(files[0].as_raw_handle())).unwrap())
        .collect();
    // Free them from the highest down, and from the lowest up.
    for turn in 0..2 {
        while let Some(copy) = held.pop() {
            drop(copy);
        }
        let copies = rising(files.each_ref()).unwrap();
        let values: Vec<_> = copies.iter().map(|h| h.as_raw_handle() as usize).collect();
        assert!(values.is_sorted() && copies.len() == 3, "{values:?}");
        for (copy, file) in copies.into_iter().zip(&files) {
            let copy = File::from(copy);
            assert_eq!(stamp(&copy, false).unwrap(), stamp(file, false).unwrap());
        }
        if turn == 0 {
            held = (0..64)
                .map(|_| inheritable_copy(HANDLE(files[0].as_raw_handle())).unwrap())
                .collect();
            held.reverse();
        }
    }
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
fn a_profile_folder_of_windows_or_an_administrator_is_still_the_persons() {
    let user = "S-1-5-21-1-2-3-1001";
    for owner in [user, "S-1-5-18", "S-1-5-32-544"] {
        assert!(location::trusted(owner, user));
    }
    assert!(!location::trusted("S-1-5-21-1-2-3-1002", user));
}

#[test]
fn the_last_resort_copy_keeps_both_identities_and_leaves_nothing() {
    let scratch = Scratch::new();
    let temp = &scratch.0;
    let path = temp.join(format!("{PREFIX}{}", crate::random::token_hex(16).unwrap()));
    let source = temp.join("source");
    fs::write(&source, b"test image").unwrap();
    // A program that cannot be read to its end leaves no part of its copy.
    let mut unread = attributes(&source).unwrap();
    assert!(location::compatible(&path, &mut unread).is_err());
    assert_eq!(scratch.left(), ["source"]);
    let pair = location::compatible(&path, &mut File::open(&source).unwrap()).unwrap();
    let image = path.join(PROGRAM);
    pair.verify_transfer(&image, &parent_stamp(temp).unwrap())
        .unwrap();
    assert_eq!(fs::read(&image).unwrap(), b"test image");
    assert!(fs::rename(&path, temp.join("other")).is_err());
    drop(pair);
    assert_eq!(scratch.left(), ["source"]);
}
